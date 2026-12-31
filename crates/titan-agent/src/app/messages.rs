//! What the daemon says to the window: the answer of each request, by what
//! was asked ([`Pending`]), and its events.

use gpui::{App, Context, Entity};
use titan_agent::conversation::settle;
use titan_agent_core::monitor::directors;
use titan_agent_core::protocol::{
    AttachResult, ClaudeHookResult, Event, LaunchResult, ServerMessage, UpdateState, decode_bytes,
};

use crate::terminal::TerminalView;

use super::composer::Composer;
use super::images::Attached;
use super::{MainView, ProjectBody, Selection};

/// What a request asked for, until its answer comes.
pub(super) enum Pending {
    Attach(String),
    Stop,
    Open,
    Launch,
    /// `chat_open` of this session.
    ChatOpen(String),
    /// `chat_menu` of this session.
    ChatMenu(String),
    /// `chat_files` of this session.
    ChatFiles(String),
    /// Other `chat_*` requests: only an error is shown.
    Chat,
    /// `chat_answer` from the inbox of the narrow window: it goes to
    /// «respondidas» when the daemon takes it.
    InboxAnswer(String, titan_agent::narrow::Answered),
    /// `chat_send` to this session, with its text and images: they go back
    /// if it fails.
    ChatSend(String, String, Vec<Attached>),
    /// `image_add` of this attached image of this field.
    ImageAdd(u64, Entity<Composer>),
    /// `image_get` of this image of the conversation.
    Picture(String),
    /// An `update_*` request answered with the updater's status.
    Update,
    /// `update_apply`: on success the window reopens through the launcher.
    UpdateApply,
    /// `project_add`, `project_remove` or `project_move`: the new list comes in `sessions`.
    Projects,
    /// `session_rename` of this session.
    Rename(String),
    /// `session_archive` and `session_restore` of this session.
    Archive(String),
    Restore(String),
    /// `session_history`, and `session_resume` of this session (ADR-0025).
    History,
    Resume(String),
    /// An order from a context menu of the tree: an error is shown there.
    TreeOpen,
    /// `claude_hook`: the state of the hook in the user's settings.
    ClaudeHook,
}

impl MainView {
    pub(super) fn message(&mut self, message: ServerMessage, cx: &mut Context<Self>) {
        match message {
            // The connection's own `hello` (id 1): the daemon's version.
            ServerMessage::Result { id: 1, result } => {
                if let Ok(hello) =
                    serde_json::from_value::<titan_agent_core::protocol::HelloResult>(result)
                {
                    self.claude_settings = hello.claude_settings;
                    self.update_hello(hello.daemon, cx);
                    self.claude_hook_send(None);
                }
            }
            ServerMessage::Result { id, result } => match self.pending.remove(&id) {
                Some(Pending::Update) => self.update_answer(result),
                Some(Pending::UpdateApply) => self.update_applied(cx),
                Some(Pending::Attach(session)) => {
                    if let (Ok(answer), Some(view)) = (
                        serde_json::from_value::<AttachResult>(result),
                        self.terminals.get(&session),
                    ) {
                        view.update(cx, |view, cx| {
                            view.attached(answer.terminal, answer.created, cx)
                        });
                    }
                }
                Some(Pending::Stop) => {
                    self.notice = Some(("orden de detener enviada al CLI".into(), false));
                }
                Some(Pending::Launch) => {
                    self.new.launching = false;
                    match serde_json::from_value::<LaunchResult>(result) {
                        Ok(launched) => self.launched(launched, cx),
                        Err(error) => self.new.error = Some(error.to_string()),
                    }
                }
                Some(Pending::ChatOpen(key)) => self.chat_opened(&key, Ok(result)),
                Some(Pending::ChatMenu(key)) => self.chat_menu_answer(&key, Ok(result)),
                Some(Pending::ChatFiles(key)) => self.chat_files_answer(&key, Ok(result)),
                Some(Pending::Chat) => {}
                Some(Pending::InboxAnswer(request, answered)) => {
                    self.inbox_answered(&request, answered, None);
                }
                Some(Pending::ChatSend(key, text, images)) => {
                    self.chat_sent(&key, &text, images, None, cx);
                }
                Some(Pending::ImageAdd(image, field)) => {
                    self.image_added(image, &field, Ok(result), cx);
                }
                Some(Pending::Picture(name)) => self.picture_arrived(name, result, cx),
                Some(Pending::Projects) => self.tree_refused = None,
                Some(Pending::Rename(key)) => self.renamed(&key, None),
                Some(Pending::Archive(key)) => self.archived(&key, None),
                Some(Pending::Restore(key)) => self.restored(&key, None),
                Some(Pending::History) => self.history_answer(Ok(result)),
                Some(Pending::Resume(key)) => self.resumed(&key, None),
                Some(Pending::TreeOpen) => self.tree_refused = None,
                Some(Pending::ClaudeHook) => {
                    self.claude_hook = Some(
                        serde_json::from_value::<ClaudeHookResult>(result)
                            .map(|answer| answer.state)
                            .map_err(|e| e.to_string()),
                    );
                }
                Some(Pending::Open) | None => {}
            },
            ServerMessage::Error { id, error } => {
                match id.and_then(|id| self.pending.remove(&id)) {
                    Some(Pending::Attach(session)) => {
                        if let Some(view) = self.terminals.get(&session) {
                            let text = error.message.clone();
                            view.update(cx, |view, cx| {
                                view.ended = Some(text);
                                cx.notify();
                            });
                        }
                        self.notice = Some((error.message, true));
                    }
                    Some(Pending::Launch) => {
                        self.new.launching = false;
                        self.new.sent = None;
                        self.new.error = Some(error.message);
                    }
                    Some(Pending::ChatOpen(key)) => self.chat_opened(&key, Err(error)),
                    Some(Pending::ChatMenu(key)) => self.chat_menu_answer(&key, Err(error)),
                    Some(Pending::ChatFiles(key)) => self.chat_files_answer(&key, Err(error)),
                    Some(Pending::Chat) => self.chat_failed(error),
                    Some(Pending::InboxAnswer(request, answered)) => {
                        self.inbox_answered(&request, answered, Some(error.message));
                    }
                    Some(Pending::ChatSend(key, text, images)) => {
                        self.chat_sent(&key, &text, images, Some(error), cx);
                    }
                    Some(Pending::ImageAdd(image, field)) => {
                        self.image_added(image, &field, Err(error), cx);
                    }
                    Some(Pending::Picture(_)) => {}
                    Some(Pending::Projects) => self.tree_refused = Some(error.message),
                    Some(Pending::Rename(key)) => self.renamed(&key, Some(error.message)),
                    Some(Pending::Archive(key)) => self.archived(&key, Some(error.message)),
                    Some(Pending::Restore(key)) => self.restored(&key, Some(error.message)),
                    Some(Pending::History) => self.history_answer(Err(error.message)),
                    Some(Pending::Resume(key)) => self.resumed(&key, Some(error.message)),
                    Some(Pending::TreeOpen) => self.tree_refused = Some(error.message),
                    Some(Pending::ClaudeHook) => self.claude_hook = Some(Err(error.message)),
                    // Sessions started working since the status: ask.
                    Some(Pending::UpdateApply) if error.code == "confirm_needed" => {
                        self.update.confirm = true;
                        // The fresh list of sessions it would close.
                        let id = self
                            .client
                            .request(titan_agent_core::protocol::Request::UpdateStatus);
                        self.pending.insert(id, Pending::Update);
                    }
                    _ => self.notice = Some((error.message, true)),
                }
            }
            ServerMessage::Event(Event::Sessions {
                sessions,
                sources,
                launches,
                teams,
                quotas,
                terminals,
                projects,
                projects_error,
                archived,
            }) => {
                self.archived = archived;
                self.projects = projects;
                self.projects_error = projects_error;
                self.daemon_terminals = terminals;
                self.sessions = sessions;
                self.sources = sources;
                self.teams = teams;
                self.quotas = quotas;
                self.directors = directors(&self.teams, &self.sessions);
                if let Selection::Session(key) = &self.selection {
                    self.body = settle(&self.body, self.director_tasks(key));
                }
                self.follow_launches(&launches, cx);
                self.follow_restored(cx);
                self.history_snapshot();
                if let Some(fragment) = self.preselect.clone()
                    && let Some(key) = self
                        .sessions
                        .iter()
                        .find(|s| s.name.contains(&fragment))
                        .map(|s| s.key.clone())
                {
                    self.preselect = None;
                    // Screenshots: the picker asked for by the scene.
                    let picker = self.task_menu;
                    self.select_session(key.clone(), None, cx);
                    if std::mem::take(&mut self.demo_body) {
                        self.toggle_monitor(&key, cx);
                        self.task_menu = picker;
                    }
                }
                if let Ok(name) = std::env::var("TITAN_AGENT_PROJECT")
                    && self.selection == Selection::None
                    && let Some(root) = self
                        .projects
                        .iter()
                        .flatten()
                        .find(|p| p.name == name)
                        .map(|p| p.root.clone())
                        .or_else(|| {
                            self.sessions
                                .iter()
                                .find(|s| s.project == name)
                                .map(|s| s.project_root.clone())
                        })
                {
                    self.select_project(root.clone());
                    // Screenshots: the monitor of its newest team, here.
                    if std::mem::take(&mut self.demo_body)
                        && let Some(line) = titan_agent_core::monitor::project_teams(
                            &root,
                            &self.teams,
                            &self.sessions,
                            self.now_ms,
                        )
                        .into_iter()
                        .next()
                    {
                        self.project_body = ProjectBody::Monitor(line.id);
                    }
                }
                if let ProjectBody::Monitor(task) = &self.project_body
                    && !self.teams.iter().any(|t| task.matches(t))
                {
                    self.project_body = ProjectBody::Summary;
                }
                self.preselect_role_chat(cx);
            }
            ServerMessage::Event(Event::Output { terminal, data }) => {
                if let (Some(view), Some(bytes)) =
                    (self.view_for_terminal(&terminal, cx), decode_bytes(&data))
                {
                    view.update(cx, |view, cx| view.feed(&bytes, cx));
                }
            }
            ServerMessage::Event(
                event @ (Event::ChatItem { .. } | Event::ChatState(_) | Event::ChatRequest { .. }),
            ) => self.chat_event(&event),
            ServerMessage::Event(Event::Requests { requests }) => self.requests = requests,
            ServerMessage::Event(Event::Update(status)) => {
                if !matches!(status.state, UpdateState::Ready | UpdateState::Waiting) {
                    self.update.confirm = false;
                }
                self.update.status = Some(status);
            }
            ServerMessage::Event(Event::TerminalClosed {
                terminal,
                exit_code,
                ..
            }) => {
                if let Some(view) = self.view_for_terminal(&terminal, cx) {
                    view.update(cx, |view, cx| view.closed(exit_code, cx));
                }
            }
        }
    }

    fn view_for_terminal(&self, terminal: &str, cx: &App) -> Option<Entity<TerminalView>> {
        self.terminals
            .values()
            .find(|view| view.read(cx).terminal.as_deref() == Some(terminal))
            .cloned()
    }
}
