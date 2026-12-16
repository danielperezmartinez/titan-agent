//! The conversation view in its session state, for a session with a chat
//! (docs/Decisiones visuales/Conversación de sesión y campo de texto
//! común.md): the conversation as blocks, the requests that wait for the
//! user, the queue, the status line and the common text field with its `/`
//! and `@` menu. What is shown and how the keys act live in the pure models
//! `titan_agent::chat` and `titan_agent::composer_menu`; this paints them
//! and talks to the daemon (`chat_*`). It replaces the read-only thread view
//! of 0.5.0.

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, ClickEvent, Context, Div, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ScrollHandle, SharedString, Window, div, prelude::*, px,
};
use serde_json::json;
use titan_agent::chat::{ChatView, agent_field_hint, agent_status_line, can_send};
use titan_agent::composer_menu::{self, Accept, Selection as MenuSelection, Trigger, TriggerKind};
use titan_agent::conversation::crumb_name;
use titan_agent_core::chat::{ChatAnswer, ChatStatus, MenuAction, MenuEntry};
use titan_agent_core::discovery::codex_session;
use titan_agent_core::protocol::{
    ChatFilesResult, ChatMenuResult, ChatSnapshot, ErrorBody, Event, Request,
};
use titan_agent_core::session::{AgentCli, Session};

use crate::theme::{self, color, hairline};

use super::chat_blocks::{LINE, item_block, link, working_line};
use super::chat_requests::{menu_overlay, request_block};
use super::chat_select::Selecting;
use super::composer::MenuKey;
use super::{MainView, Pending};

/// Rows of the menu shown at most.
const MENU_ROWS: usize = 9;

/// A role of the monitor whose thread can be opened as a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ThreadRef {
    /// `cx:<thread>`.
    pub key: String,
    pub title: String,
    pub role: String,
    pub model: String,
    pub task: String,
    /// Project the monitor was opened from (for the tree).
    pub root: Option<String>,
}

/// The `/` or `@` menu while it is open.
pub(super) struct MenuUi {
    pub(super) trigger: Trigger,
    pub(super) entries: Vec<MenuEntry>,
    pub(super) shown: Vec<usize>,
    pub(super) selection: MenuSelection,
}

/// The chat the window has open (one at a time).
pub(super) struct ChatUi {
    pub key: String,
    /// `None` while `chat_open` has not answered.
    pub(super) view: Option<ChatView>,
    error: Option<String>,
    /// Items (and turn diffs) unfolded with `[v]`.
    pub(super) expanded: HashSet<String>,
    pub(super) scroll: ScrollHandle,
    /// The next painting goes to the end.
    stick: bool,
    pub(super) select: Selecting,
    /// Messages on their way to the session.
    sending: Vec<String>,
    pub menu: Option<MenuUi>,
    /// Chosen option of each question: (request, question) → text.
    pub(super) choices: HashMap<(String, String), String>,
    /// Events that came before the answer of `chat_open`, applied on it.
    early: Vec<Event>,
}

impl MainView {
    /// The chat of `key` is shown: opens it in the daemon if it is not the
    /// one open (and closes the previous one).
    pub(super) fn ensure_chat(&mut self, key: &str) {
        if self.chat.as_ref().is_some_and(|c| c.key == key) {
            return;
        }
        self.close_chat();
        let id = self.client.request(Request::ChatOpen {
            session: key.to_string(),
        });
        self.pending.insert(id, Pending::ChatOpen(key.to_string()));
        self.chat = Some(ChatUi {
            key: key.to_string(),
            view: None,
            error: None,
            expanded: HashSet::new(),
            scroll: ScrollHandle::new(),
            stick: true,
            select: Selecting::default(),
            sending: Vec::new(),
            menu: None,
            choices: HashMap::new(),
            early: Vec::new(),
        });
    }

    /// Leaves the chat shown (another session, the terminal…).
    pub(super) fn close_chat(&mut self) {
        if let Some(chat) = self.chat.take() {
            self.client.notify(Request::ChatClose { session: chat.key });
        }
    }

    /// The daemon came back: the chat is opened again when it is shown.
    pub(super) fn chat_connection(&mut self) {
        self.chat = None;
        self.menu_cache.clear();
    }

    pub(super) fn chat_opened(&mut self, key: &str, answer: Result<serde_json::Value, ErrorBody>) {
        let Some(chat) = self.chat.as_mut().filter(|c| c.key == key) else {
            return;
        };
        match answer.map(serde_json::from_value::<ChatSnapshot>) {
            Ok(Ok(snapshot)) => {
                let mut view = ChatView::from_snapshot(snapshot);
                // Newer than the snapshot: applying them again is harmless
                // (an item replaces its own id, a state the previous one).
                for event in chat.early.drain(..) {
                    view.apply(&event);
                }
                // Screenshots only: every reasoning and diff unfolded.
                if std::env::var("TITAN_AGENT_DEMO_EXPAND").as_deref() == Ok("1") {
                    chat.expanded = view.items.iter().map(|i| i.id.clone()).collect();
                }
                chat.view = Some(view);
                chat.stick = true;
            }
            Ok(Err(error)) => chat.error = Some(error.to_string()),
            Err(error) => chat.error = Some(error.message),
        }
    }

    /// A `chat_*` event.
    pub(super) fn chat_event(&mut self, event: &Event) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        match chat.view.as_mut() {
            None => chat.early.push(event.clone()),
            Some(view) => {
                // It follows what arrives only from the end: whoever reads
                // or selects above stays there.
                let below = chat.scroll.max_offset().y + chat.scroll.offset().y;
                if view.apply(event) && below < px(LINE * 2.) {
                    chat.stick = true;
                }
            }
        }
    }

    pub(super) fn chat_failed(&mut self, error: ErrorBody) {
        self.notice = Some((error.message, true));
    }

    /// Opens a role's thread from the monitor as a chat, listed by the
    /// daemon or not.
    pub(super) fn open_role_chat(
        &mut self,
        r: ThreadRef,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if self.session(&r.key).is_none()
            && let Some(thread) = r.key.strip_prefix("cx:")
        {
            self.role_session = codex_session(
                &json!({
                    "id": thread,
                    "cwd": "",
                    "name": format!("{} · {}", r.role, r.task),
                    "model": r.model,
                    "source": "exec",
                    "status": {"type": "notLoaded"},
                }),
                false,
            )
            .map(|mut s| {
                s.project_root = r.root.clone().unwrap_or_default();
                s.model = Some(r.model.clone());
                s
            });
        }
        self.select_session(r.key, window, cx);
    }

    /// `[t]` on a session without a terminal view yet (a role's thread the
    /// daemon does not list): the daemon resolves and attaches it.
    pub(super) fn ensure_terminal(&mut self, cx: &mut Context<Self>) {
        let super::Selection::Session(key) = self.selection.clone() else {
            return;
        };
        if self.terminals.contains_key(&key) || !key.starts_with("cx:") {
            return;
        }
        let client = self.client.clone();
        let session = key.clone();
        let view = cx.new(|cx| crate::terminal::TerminalView::new(session, client, cx));
        self.terminals.insert(key.clone(), view);
        self.attach(&key, cx);
    }

    /// Screenshots only: the chat of a role of the shown monitor
    /// (`TITAN_AGENT_THREAD=<role>`), once.
    pub(super) fn preselect_role_chat(&mut self, cx: &mut Context<Self>) {
        let Ok(role) = std::env::var("TITAN_AGENT_THREAD") else {
            return;
        };
        let Some((board, root)) = self.shown_board() else {
            return;
        };
        let target = board
            .agent(&role)
            .and_then(|agent| super::monitor::target(&board, agent));
        if let Some(super::monitor::Target::Thread(mut r)) = target
            && self.selection != super::Selection::Session(r.key.clone())
        {
            r.root = Some(root);
            self.open_role_chat(r, None, cx);
        }
    }

    /// The session behind a key: listed, or the role opened from the
    /// monitor.
    pub(super) fn shown_session(&self, key: &str) -> Option<Session> {
        self.session(key)
            .cloned()
            .or_else(|| self.role_session.clone().filter(|s| s.key == key))
    }

    fn send_chat(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.chat.as_ref().map(|c| c.key.clone()) else {
            return;
        };
        let text = self.chat_composer.read(cx).text().to_string();
        if text.trim().is_empty() {
            return;
        }
        // What cannot be sent now stays in the field.
        let agent = self.shown_session(&key).map(|s| s.agent);
        let state = self
            .chat
            .as_ref()
            .and_then(|c| c.view.as_ref())
            .map(|v| &v.state);
        if let (Some(agent), Some(state)) = (agent, state)
            && !can_send(state, agent)
        {
            return;
        }
        let id = self.client.request(Request::ChatSend {
            session: key.clone(),
            text: text.clone(),
        });
        self.pending
            .insert(id, Pending::ChatSend(key.clone(), text.clone()));
        if let Some(chat) = self.chat.as_mut() {
            chat.sending.push(text.clone());
            chat.stick = true;
            chat.select.clear();
        }
        self.drafts.record_sent(&key, &text);
        self.drafts.save(&key, "");
        self.chat_composer.update(cx, |composer, cx| {
            composer.last_sent = Some(text);
            composer.clear(cx);
        });
    }

    /// The answer to a `chat_send`. A message that did not arrive goes back
    /// to the field, unless the user is already writing another.
    pub(super) fn chat_sent(
        &mut self,
        key: &str,
        text: &str,
        error: Option<ErrorBody>,
        cx: &mut Context<Self>,
    ) {
        let shown = self.chat.as_mut().filter(|c| c.key == key);
        let here = shown.is_some();
        if let Some(chat) = shown
            && let Some(at) = chat.sending.iter().position(|t| t == text)
        {
            chat.sending.remove(at);
        }
        let Some(error) = error else {
            return;
        };
        self.chat_failed(error);
        if !here {
            if self.drafts.draft(key).is_empty() {
                self.drafts.save(key, text);
            }
        } else if self.chat_composer.read(cx).text().is_empty() {
            self.chat_composer.update(cx, |composer, cx| {
                composer.content.replace(None, text);
                cx.emit(super::composer::ComposerEvent::Changed);
                cx.notify();
            });
        }
    }

    pub(super) fn chat_simple(&mut self, request: Request) {
        let id = self.client.request(request);
        self.pending.insert(id, Pending::Chat);
    }

    pub(super) fn answer_request(&mut self, request: &str, answer: ChatAnswer) {
        let Some(key) = self.chat.as_ref().map(|c| c.key.clone()) else {
            return;
        };
        self.chat_simple(Request::ChatAnswer {
            session: key,
            request: request.to_string(),
            answer,
        });
    }

    pub(super) fn chat_submit(&mut self, cx: &mut Context<Self>) {
        self.send_chat(cx);
        cx.notify();
    }

    /// The field changed: opens, filters or closes the menu.
    pub(super) fn chat_input_changed(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.chat_composer.read(cx);
            (composer.text().to_string(), composer.content.cursor())
        };
        let Some(key) = self.chat.as_ref().map(|c| c.key.clone()) else {
            return;
        };
        self.drafts.save(&key, &text);
        let trigger = composer_menu::trigger(&text, cursor);
        match &trigger {
            Some(t) if t.kind == TriggerKind::Slash && !self.menu_cache.contains_key(&key) => {
                let id = self.client.request(Request::ChatMenu {
                    session: key.clone(),
                });
                self.pending.insert(id, Pending::ChatMenu(key.clone()));
            }
            Some(t) if t.kind == TriggerKind::At => {
                let id = self.client.request(Request::ChatFiles {
                    session: key.clone(),
                    query: t.query.clone(),
                });
                self.pending.insert(id, Pending::ChatFiles(key.clone()));
            }
            _ => {}
        }
        self.refresh_menu(trigger, None);
        let open = self.chat.as_ref().is_some_and(|c| c.menu.is_some());
        self.chat_composer
            .update(cx, |composer, _| composer.menu = open);
    }

    /// Rebuilds the open menu for `trigger`; `files` are the latest
    /// answer of `chat_files` (for `@`).
    fn refresh_menu(&mut self, trigger: Option<Trigger>, files: Option<Vec<String>>) {
        let key = self
            .chat
            .as_ref()
            .map(|c| c.key.clone())
            .unwrap_or_default();
        let cached = self.menu_cache.get(&key).cloned();
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let Some(trigger) = trigger else {
            chat.menu = None;
            return;
        };
        let entries = match trigger.kind {
            TriggerKind::Slash => cached.unwrap_or_default(),
            TriggerKind::At => match files {
                Some(files) => files
                    .into_iter()
                    .map(|path| MenuEntry {
                        label: format!("@{path}"),
                        description: String::new(),
                        group: "ficheros".into(),
                        action: MenuAction::Insert {
                            text: format!("@{path} "),
                        },
                    })
                    .collect(),
                None => chat
                    .menu
                    .as_ref()
                    .filter(|m| m.trigger.kind == TriggerKind::At)
                    .map(|m| m.entries.clone())
                    .unwrap_or_default(),
            },
        };
        let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
        let shown = match trigger.kind {
            TriggerKind::Slash => composer_menu::filter(&labels, &trigger.query),
            // The daemon already searched the files.
            TriggerKind::At => (0..entries.len()).collect(),
        };
        let index = chat
            .menu
            .as_ref()
            .map_or(0, |m| m.selection.index)
            .min(shown.len().saturating_sub(1));
        chat.menu = Some(MenuUi {
            selection: MenuSelection {
                index,
                len: shown.len(),
            },
            trigger,
            entries,
            shown,
        });
    }

    pub(super) fn chat_menu_answer(
        &mut self,
        key: &str,
        answer: Result<serde_json::Value, ErrorBody>,
    ) {
        let entries = answer
            .ok()
            .and_then(|v| serde_json::from_value::<ChatMenuResult>(v).ok())
            .map(|r| r.entries)
            .unwrap_or_default();
        self.menu_cache.insert(key.to_string(), entries);
        let trigger = self
            .chat
            .as_ref()
            .and_then(|c| c.menu.as_ref())
            .map(|m| m.trigger.clone());
        if trigger.is_some() {
            self.refresh_menu(trigger, None);
        }
    }

    pub(super) fn chat_files_answer(
        &mut self,
        key: &str,
        answer: Result<serde_json::Value, ErrorBody>,
    ) {
        if self.chat.as_ref().is_none_or(|c| c.key != key) {
            return;
        }
        let files = answer
            .ok()
            .and_then(|v| serde_json::from_value::<ChatFilesResult>(v).ok())
            .map(|r| r.files)
            .unwrap_or_default();
        let trigger = self
            .chat
            .as_ref()
            .and_then(|c| c.menu.as_ref())
            .map(|m| m.trigger.clone())
            .filter(|t| t.kind == TriggerKind::At);
        if trigger.is_some() {
            self.refresh_menu(trigger, Some(files));
        }
    }

    /// ↑, ↓, Tab/Enter or Esc with the menu open.
    pub(super) fn chat_menu_key(&mut self, key: MenuKey, cx: &mut Context<Self>) {
        let Some(menu) = self.chat.as_mut().and_then(|c| c.menu.as_mut()) else {
            return;
        };
        match key {
            MenuKey::Up => menu.selection.up(),
            MenuKey::Down => menu.selection.down(),
            MenuKey::Close => {
                if let Some(chat) = self.chat.as_mut() {
                    chat.menu = None;
                }
                self.chat_composer.update(cx, |c, _| c.menu = false);
            }
            MenuKey::Accept => {
                let index = menu.shown.get(menu.selection.index).copied();
                if let Some(index) = index {
                    self.accept_entry(index, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn accept_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let Some(menu) = chat.menu.take() else {
            return;
        };
        let Some(entry) = menu.entries.get(index) else {
            return;
        };
        let key = chat.key.clone();
        let (text, cursor) = {
            let composer = self.chat_composer.read(cx);
            (composer.text().to_string(), composer.content.cursor())
        };
        // The cursor may have left the trigger without a change of text.
        if !composer_menu::still_open(&menu.trigger, &text, cursor) {
            self.chat_composer.update(cx, |c, _| c.menu = false);
            return;
        }
        let accepted = composer_menu::accept(&menu.trigger, cursor, &entry.action);
        let (range, text) = match accepted {
            Accept::Replace { range, text } => (range, text),
            Accept::Command {
                command,
                args,
                range,
            } => {
                self.chat_simple(Request::ChatCommand {
                    session: key,
                    command,
                    args,
                });
                (range, String::new())
            }
            Accept::Terminal { text, range } => {
                // Claude Code's own commands: typed in its terminal, and
                // the user presses Enter there.
                if let super::Selection::Session(key) = self.selection.clone()
                    && let Some(view) = self.terminals.get(&key)
                {
                    view.update(cx, |view, _| view.type_later(&text));
                    self.body = titan_agent::conversation::SessionBody::Terminal;
                }
                (range, String::new())
            }
        };
        self.chat_composer.update(cx, |composer, cx| {
            composer.menu = false;
            composer.content.replace(Some(range), &text);
            cx.emit(super::composer::ComposerEvent::Changed);
            cx.notify();
        });
    }

    /// The body of a session with a chat: the conversation, the requests,
    /// the queue, the status line and the field.
    pub(super) fn chat_body(&mut self, session: &Session, cx: &mut Context<Self>) -> Div {
        let Some(chat) = self.chat.as_mut() else {
            return div();
        };
        let Some(view) = chat.view.clone() else {
            let text = chat
                .error
                .clone()
                .unwrap_or_else(|| "abriendo la conversación…".into());
            return div()
                .flex()
                .flex_col()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(color(theme::MUTE))
                .text_size(px(13.))
                .child(text)
                .child(
                    div()
                        .text_color(color(theme::STONE))
                        .mt(px(8.))
                        .child("[t] abre el terminal"),
                );
        };
        if std::mem::take(&mut chat.stick) {
            chat.scroll.scroll_to_bottom();
        }
        let expanded = chat.expanded.clone();
        let choices = chat.choices.clone();
        let scroll = chat.scroll.clone();
        let menu = chat.menu.as_ref().map(|m| {
            let rows = composer_menu::window(&m.selection, MENU_ROWS);
            (
                rows.clone()
                    .map(|i| (i, m.entries[m.shown[i]].clone()))
                    .collect::<Vec<_>>(),
                m.selection.index,
                m.trigger.kind,
            )
        });
        let agent = session.agent;
        let working = view.state.status == ChatStatus::Working;
        let rows = titan_agent::chat::rows(&view.items);
        let ids = rows.iter().map(|at| view.items[*at].id.clone());
        let asked = view.state.requests.iter().map(|r| r.id.clone());
        let mut painter = chat.select.painter(ids.chain(asked));
        let mut blocks: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(row, at)| item_block(&mut painter, &view.items[*at], row, &expanded, cx))
            .collect();
        for (n, request) in view.state.requests.iter().enumerate() {
            painter.item(&request.id, rows.len() + n);
            blocks.push(request_block(&mut painter, request, &choices, cx));
        }
        if working {
            blocks.push(working_line(theme::agent_color(agent)));
        }
        chat.select.painted(painter);
        // Claude Code lists it as soon as it has it.
        let sending: Vec<AnyElement> = chat
            .sending
            .iter()
            .filter(|text| !view.state.queue.iter().any(|m| m.text == **text))
            .map(|text| queued_line("[>] enviando ·", text).into_any_element())
            .collect();
        let queue: Vec<AnyElement> = view
            .state
            .queue
            .iter()
            .map(|message| {
                let id = message.id.clone();
                let key = view.session.clone();
                let line = queued_line("[+] en cola ·", &message.text);
                if agent == AgentCli::ClaudeCode {
                    // It has no way to take a message back.
                    return line.into_any_element();
                }
                line.child(
                    link(SharedString::from(format!("unqueue-{id}")), "[x] quitar")
                        .text_color(color(theme::BODY))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.chat_simple(Request::ChatUnqueue {
                                session: key.clone(),
                                id: id.clone(),
                            });
                            cx.notify();
                        })),
                )
                .into_any_element()
            })
            .chain(sending)
            .collect();
        let menu_open = menu.is_some();
        let (marker, tone) = match view.state.status {
            ChatStatus::Idle => ("[+]", theme::MUTE),
            ChatStatus::Working => ("[>]", theme::SUCCESS),
            ChatStatus::Waiting => ("[?]", theme::WARNING),
            ChatStatus::ReadOnly | ChatStatus::Unreadable => ("[!]", theme::WARNING),
        };
        let hint = agent_field_hint(
            &view.state,
            crumb_name(&session.name, &session.project),
            session.agent,
        );
        self.chat_composer
            .update(cx, |c, _| c.set_placeholder(&hint));
        let key = view.session.clone();
        let status = div()
            .flex()
            .gap(px(8.))
            .px(px(16.))
            .pt(px(6.))
            .pb(px(4.))
            .text_size(px(12.))
            .text_color(color(theme::MUTE))
            .child(div().text_color(color(tone)).child(marker))
            .child(agent_status_line(&view.state, session.agent))
            .child(div().flex_grow_1())
            .when(menu_open, |d| {
                d.child(
                    div()
                        .text_color(color(theme::STONE))
                        .child("↑↓ elegir · tab/enter aceptar · esc cerrar"),
                )
            })
            .when(working && !menu_open, |d| {
                d.child(
                    link("chat-stop", "[x] detener")
                        .text_color(color(theme::BODY))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.chat_simple(Request::ChatInterrupt {
                                session: key.clone(),
                            });
                            cx.notify();
                        })),
                )
            });
        // The menu floats over the field and its status line.
        let field = div()
            .relative()
            // Selecting in the field leaves what was selected above.
            .capture_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                if let Some(chat) = this.chat.as_mut() {
                    chat.select.clear();
                }
                cx.notify();
            }))
            .child(status)
            .child(
                div()
                    .px(px(16.))
                    .pb(px(14.))
                    .pt(px(4.))
                    .child(self.chat_composer.clone()),
            )
            .when_some(menu, |d, (rows, selected, kind)| {
                d.child(menu_overlay(rows, selected, kind, cx))
            });
        div()
            .flex()
            .flex_col()
            .size_full()
            .capture_key_down(
                cx.listener(|this, event: &KeyDownEvent, _, cx| this.select_key(event, cx)),
            )
            .child(
                div()
                    .id("chat-scroll")
                    .flex_grow_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .py(px(16.))
                    .text_size(px(13.))
                    .line_height(px(LINE))
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            this.select_down(event, window, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                        this.select_move(event, cx);
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, cx| this.select_up(cx)),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, cx| this.select_up(cx)),
                    )
                    .children(blocks),
            )
            .when(!queue.is_empty(), |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(hairline())
                        .py(px(4.))
                        .children(queue),
                )
            })
            .child(field)
    }
}

/// A message that the session has not taken yet, in one line.
fn queued_line(state: &'static str, text: &str) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .px(px(16.))
        .py(px(4.))
        .text_size(px(12.))
        .text_color(color(theme::MUTE))
        .child(state)
        .child(
            div()
                .min_w(px(0.))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .text_color(color(theme::BODY))
                .child(text.replace('\n', " ")),
        )
}
