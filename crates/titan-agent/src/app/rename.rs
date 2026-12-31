//! Renaming a session in its row of the tree: from its context menu, with
//! F2 or with `/rename` in its chat. The CLI keeps the name (the daemon asks
//! it, `session_rename`); the row shows the new one meanwhile.

use std::collections::HashMap;

use gpui::{Context, Entity, Focusable, Subscription, Window, prelude::*};
use titan_agent::conversation::crumb_name;
use titan_agent_core::protocol::Request;
use titan_agent_core::session::{AgentCli, Session, SessionKind};

use super::composer::{Composer, ComposerEvent};
use super::{MainView, Pending};

#[derive(Default)]
pub(super) struct Renames {
    /// The row being written.
    editing: Option<Editing>,
    /// Names on their way to the CLI, by session.
    sent: HashMap<String, String>,
}

struct Editing {
    key: String,
    field: Entity<Composer>,
    _events: [Subscription; 2],
}

impl Renames {
    pub(super) fn field(&self, key: &str) -> Option<Entity<Composer>> {
        let editing = self.editing.as_ref().filter(|e| e.key == key)?;
        Some(editing.field.clone())
    }

    /// The field of the row being written, whichever it is.
    pub(super) fn field_of_editing(&self) -> Option<Entity<Composer>> {
        self.editing.as_ref().map(|e| e.field.clone())
    }

    pub(super) fn sent(&self, key: &str) -> Option<&str> {
        self.sent.get(key).map(String::as_str)
    }
}

/// Whether its CLI lets titan-agent rename it: not a session of another
/// terminal, nor one that is still being launched.
pub(super) fn can_rename(session: &Session) -> bool {
    match session.agent {
        AgentCli::ClaudeCode => {
            session.key.starts_with("cl:") && session.kind == SessionKind::Background
        }
        AgentCli::Codex => session.key.starts_with("cx:"),
    }
}

impl MainView {
    pub(super) fn start_rename(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session(key).filter(|s| can_rename(s)) else {
            return;
        };
        let name = crumb_name(&session.name, &session.project).to_string();
        let field = cx.new(|cx| Composer::single_line(&name, cx));
        let events = cx.subscribe(
            &field,
            |this, field, event: &ComposerEvent, cx| match event {
                ComposerEvent::Submit => {
                    let name = field.read(cx).text().to_string();
                    if let Some(editing) = this.renames.editing.take() {
                        this.rename_session(&editing.key, &name, cx);
                    }
                    this.blur_composer = true;
                    cx.notify();
                }
                ComposerEvent::Blurred => {
                    this.renames.editing = None;
                    this.blur_composer = true;
                    cx.notify();
                }
                ComposerEvent::Changed | ComposerEvent::MenuKey(_) | ComposerEvent::Attach(_) => {}
            },
        );
        let handle = field.read(cx).focus_handle(cx);
        // A click anywhere else leaves the name as it was.
        let left = cx.on_blur(&handle, window, |this, _, cx| {
            this.renames.editing = None;
            cx.notify();
        });
        self.renames.editing = Some(Editing {
            key: key.to_string(),
            field,
            _events: [events, left],
        });
        handle.focus(window, cx);
        cx.notify();
    }

    pub(super) fn rename_session(&mut self, key: &str, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        let same = self
            .session(key)
            .is_none_or(|s| crumb_name(&s.name, &s.project) == name);
        if name.is_empty() || same {
            return;
        }
        let id = self.client.request(Request::SessionRename {
            session: key.to_string(),
            name: name.to_string(),
        });
        self.pending.insert(id, Pending::Rename(key.to_string()));
        self.renames.sent.insert(key.to_string(), name.to_string());
        self.tree_refused = None;
        cx.notify();
    }

    /// The daemon answered; `error` says why the name stays as it was.
    pub(super) fn renamed(&mut self, key: &str, error: Option<String>) {
        self.renames.sent.remove(key);
        self.tree_refused = error.map(|e| format!("no se ha podido renombrar: {e}"));
    }

    /// The connection is gone, and its answers with it.
    pub(super) fn renames_lost(&mut self) {
        self.renames.sent.clear();
    }
}
