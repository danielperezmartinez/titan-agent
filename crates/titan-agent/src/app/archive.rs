//! Archiving a session from its context menu and bringing it back from the
//! summary of its project (docs/Decisiones/ADR-0021). The CLI does it (the
//! daemon asks it); here are the warnings and the list.

use gpui::{Context, Pixels, Point};
use titan_agent_core::protocol::Request;
use titan_agent_core::session::{AgentCli, Session, SessionState};

use super::context_menu::ContextAction;
use super::rename::can_rename;
use super::{MainView, Pending, Selection};

/// The same sessions that can be renamed: the CLI takes orders about them.
pub(super) fn can_archive(session: &Session) -> bool {
    can_rename(session)
}

/// What the user should know before archiving it, if anything.
fn warning(session: &Session) -> Option<String> {
    let mut said = Vec::new();
    if session.state == SessionState::Working {
        said.push("Está trabajando: se detendrá.");
    }
    if session.agent == AgentCli::ClaudeCode && session.cwd.contains("/.claude/worktrees/") {
        said.push(
            "Trabaja en un worktree. Si lo creó Claude Code, también lo borra, con los ficheros que git ignora (.env, target…). Con cambios sin commit o sin subir no lo borra, y la sesión se detiene sin archivarse.",
        );
    }
    (!said.is_empty()).then(|| said.join(" "))
}

impl MainView {
    /// `archivar` of a session's menu, opened at `at`: at once, or after a
    /// second menu when something is lost with it.
    pub(super) fn ask_archive(&mut self, key: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        // Active, or from the history (ADR-0025).
        let Some(session) = self
            .session(key)
            .cloned()
            .or_else(|| self.past_session(key))
        else {
            return;
        };
        let Some(warning) = warning(&session) else {
            self.archive_session(key, cx);
            return;
        };
        let key = key.to_string();
        let actions = vec![
            ContextAction::new("[<]", "dejarla como está", |_, _, _| {}),
            ContextAction::new("[a]", "archivar", move |this, _, cx| {
                this.archive_session(&key, cx);
            })
            .danger(),
        ];
        self.open_context_menu(at, "archivar la sesión", actions, cx);
        self.context_menu_note(warning);
    }

    fn archive_session(&mut self, key: &str, cx: &mut Context<Self>) {
        let stop = self
            .session(key)
            .is_some_and(|s| s.state == SessionState::Working);
        let id = self.client.request(Request::SessionArchive {
            session: key.to_string(),
            stop,
        });
        self.pending.insert(id, Pending::Archive(key.to_string()));
        self.archiving.insert(key.to_string());
        self.tree_refused = None;
        cx.notify();
    }

    /// The daemon answered; `error` says why the session stays.
    pub(super) fn archived(&mut self, key: &str, error: Option<String>) {
        self.archiving.remove(key);
        if let Some(error) = error {
            self.tree_refused = Some(format!("no se ha podido archivar: {error}"));
        } else if self.selection == Selection::Session(key.to_string()) {
            // Its project shows it among the archived ones.
            let root = self
                .archived
                .iter()
                .find(|a| a.key == key)
                .map(|a| a.project_root.clone());
            self.close_chat();
            match root {
                Some(root) => self.select_project(root),
                None => self.selection = Selection::None,
            }
        }
    }

    pub(super) fn restore_session(&mut self, key: &str, cx: &mut Context<Self>) {
        let id = self.client.request(Request::SessionRestore {
            session: key.to_string(),
        });
        self.pending.insert(id, Pending::Restore(key.to_string()));
        self.archiving.insert(key.to_string());
        self.notice = None;
        cx.notify();
    }

    pub(super) fn restored(&mut self, key: &str, error: Option<String>) {
        self.archiving.remove(key);
        match error {
            Some(error) => {
                self.notice = Some((format!("no se ha podido recuperar: {error}"), true));
            }
            // Selected when the CLI lists it again.
            None => self.coming_back = Some(key.to_string()),
        }
    }

    /// Selects the session just restored, unless the user went elsewhere.
    pub(super) fn follow_restored(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.coming_back.clone() else {
            return;
        };
        if self.session(&key).is_some() {
            self.coming_back = None;
            if matches!(self.selection, Selection::Project(_)) {
                self.select_session(key, None, cx);
            }
        }
    }
}
