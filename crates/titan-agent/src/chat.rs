//! What the conversation of a session shows (docs/Decisiones visuales/
//! Conversación de sesión y campo de texto común.md): the chat as the daemon
//! sends it, folded from `chat_open` and the `chat_*` events, and the pure
//! rules of how it is painted (status line, prefixes, diff lines, plan
//! markers). The view only paints this.

use titan_agent_core::chat::{ChatItem, ChatItemKind, ChatState, PlanStatus};
use titan_agent_core::protocol::{ChatSnapshot, Event};
use titan_agent_core::session::AgentCli;

/// The chat of one session as the interface keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatView {
    pub session: String,
    /// Oldest first.
    pub items: Vec<ChatItem>,
    pub state: ChatState,
}

impl ChatView {
    /// The chat of a `chat_open` answer.
    pub fn from_snapshot(snapshot: ChatSnapshot) -> ChatView {
        let _ = snapshot;
        todo!()
    }

    /// Folds one event: `chat_item` adds the item or replaces the one with
    /// its id (in place), `chat_state` replaces the state and `chat_request`
    /// adds the request to the state's requests if it is not there. Returns
    /// whether the event was for this chat (another session's, or another
    /// kind of event, changes nothing).
    pub fn apply(&mut self, event: &Event) -> bool {
        let _ = event;
        todo!()
    }
}

/// The status line above the field, by the chat's status:
/// `libre · se envía ya`, `trabajando · irá a la cola`,
/// `te necesita · responde arriba`,
/// `solo lectura: sesión interactiva en otro terminal`,
/// `no se puede leer la conversación con esta versión: usa el terminal`.
pub fn status_line(state: &ChatState) -> &'static str {
    let _ = state;
    todo!()
}

/// The author prefix of an item: `tú ›` for the user; `cx <model> ›` or
/// `cl <model> ›` (by the session's agent) for the agent's text; `None` for
/// the other kinds, which have no prefix.
pub fn prefix(kind: &ChatItemKind, agent: AgentCli, model: &str) -> Option<String> {
    let _ = (kind, agent, model);
    todo!()
}

/// How a line of a diff is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLine {
    /// `diff --git`, `index`, `---`, `+++`.
    Header,
    /// `@@ … @@`.
    Hunk,
    /// `+…` (not `+++`).
    Added,
    /// `-…` (not `---`).
    Removed,
    Context,
}

/// Each line of `diff` with how it is painted.
pub fn diff_lines(diff: &str) -> Vec<(DiffLine, &str)> {
    let _ = diff;
    todo!()
}

/// The marker of a plan step: `[ ]` pending, `[>]` in progress, `[ok]` done.
pub fn plan_marker(status: PlanStatus) -> &'static str {
    let _ = status;
    todo!()
}
