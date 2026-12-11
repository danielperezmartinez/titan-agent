//! What the conversation of a session shows (docs/Decisiones visuales/
//! Conversación de sesión y campo de texto común.md): the chat as the daemon
//! sends it, folded from `chat_open` and the `chat_*` events, and the pure
//! rules of how it is painted (status line, prefixes, diff lines, plan
//! markers). The view only paints this.

use std::collections::BTreeMap;

use titan_agent_core::chat::{ChatItem, ChatItemKind, ChatState, ChatStatus, PlanStatus, Question};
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
        ChatView {
            session: snapshot.session,
            items: snapshot.items,
            state: snapshot.state,
        }
    }

    /// Folds one event: `chat_item` adds the item or replaces the one with
    /// its id (in place), `chat_state` replaces the state and `chat_request`
    /// adds the request to the state's requests if it is not there. Returns
    /// whether the event was for this chat (another session's, or another
    /// kind of event, changes nothing).
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::ChatItem { session, item } if *session == self.session => {
                match self.items.iter_mut().find(|old| old.id == item.id) {
                    Some(old) => *old = item.clone(),
                    None => self.items.push(item.clone()),
                }
                true
            }
            Event::ChatState(state) if state.session == self.session => {
                self.state = state.clone();
                true
            }
            Event::ChatRequest { session, request } if *session == self.session => {
                if !self.state.requests.iter().any(|r| r.id == request.id) {
                    self.state.requests.push(request.clone());
                }
                true
            }
            _ => false,
        }
    }
}

/// The status line above the field, by the chat's status:
/// `libre · se envía ya`, `trabajando · irá a la cola`,
/// `te necesita · responde arriba`,
/// `solo lectura: sesión interactiva en otro terminal`,
/// `no se puede leer la conversación con esta versión: usa el terminal`.
pub fn status_line(state: &ChatState) -> &'static str {
    match state.status {
        ChatStatus::Idle => "libre · se envía ya",
        ChatStatus::Working => "trabajando · irá a la cola",
        ChatStatus::Waiting => "te necesita · responde arriba",
        ChatStatus::ReadOnly => "solo lectura: sesión interactiva en otro terminal",
        ChatStatus::Unreadable => {
            "no se puede leer la conversación con esta versión: usa el terminal"
        }
    }
}

/// [`status_line`] for a session of `agent`: Claude Code never queues, so
/// while it works the message waits in the field; a session that needs an
/// answer outside the chat says where.
pub fn agent_status_line(state: &ChatState, agent: AgentCli) -> &'static str {
    match (state.status, agent) {
        (ChatStatus::Working, AgentCli::ClaudeCode) => "trabajando · espera a que acabe",
        (ChatStatus::Waiting, _) if state.requests.is_empty() => {
            "te necesita · responde en el terminal ([t])"
        }
        _ => status_line(state),
    }
}

/// [`field_hint`] for a session of `agent`.
pub fn agent_field_hint(state: &ChatState, name: &str, agent: AgentCli) -> String {
    match (state.status, agent) {
        (ChatStatus::Working | ChatStatus::Waiting, AgentCli::ClaudeCode) => {
            format!("escribe a {name}… · se podrá enviar cuando acabe")
        }
        _ => field_hint(state, name),
    }
}

/// Whether Enter sends now: Codex takes a message in any live state (it
/// queues it); Claude Code only when it is free.
pub fn can_send(state: &ChatState, agent: AgentCli) -> bool {
    match state.status {
        ChatStatus::Idle => true,
        ChatStatus::Working | ChatStatus::Waiting => agent == AgentCli::Codex,
        ChatStatus::ReadOnly | ChatStatus::Unreadable => false,
    }
}

/// The author prefix of an item: `tú ›` for the user; `cx <model> ›` or
/// `cl <model> ›` (by the session's agent) for the agent's text; `None` for
/// the other kinds, which have no prefix.
pub fn prefix(kind: &ChatItemKind, agent: AgentCli, model: &str) -> Option<String> {
    match kind {
        ChatItemKind::User { .. } => Some("tú ›".into()),
        ChatItemKind::Agent { .. } => {
            let cli = match agent {
                AgentCli::Codex => "cx",
                AgentCli::ClaudeCode => "cl",
            };
            Some(format!("{cli} {model} ›"))
        }
        _ => None,
    }
}

/// One painted item of the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// Its place in the chat's items.
    pub index: usize,
    /// It opens a block, with the hairline above and the author prefix: a
    /// message of the user, or the agent's first item after it.
    pub starts_turn: bool,
}

/// The items that are painted, oldest first: one block and one prefix per
/// turn (the agent's text, reasoning, commands and edits of a turn read as
/// its lines), and one «pensando…» per stretch of the agent's activity
/// (the reasoning between two messages folds into the first one).
pub fn rows(items: &[ChatItem]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut thinking = false;
    // The kind of the block being painted: `Some(true)` the user's.
    let mut user_block: Option<bool> = None;
    for (index, item) in items.iter().enumerate() {
        let user = matches!(item.kind, ChatItemKind::User { .. });
        match item.kind {
            ChatItemKind::Reasoning { .. } if std::mem::replace(&mut thinking, true) => continue,
            ChatItemKind::User { .. } | ChatItemKind::Agent { .. } => thinking = false,
            _ => {}
        }
        let starts_turn = user || user_block != Some(false);
        user_block = Some(user);
        rows.push(Row { index, starts_turn });
    }
    rows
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
    diff.lines()
        .map(|line| {
            let kind = if ["diff --git", "index ", "--- ", "+++ "]
                .iter()
                .any(|p| line.starts_with(p))
            {
                DiffLine::Header
            } else if line.starts_with("@@") {
                DiffLine::Hunk
            } else if line.starts_with('+') {
                DiffLine::Added
            } else if line.starts_with('-') {
                DiffLine::Removed
            } else {
                DiffLine::Context
            };
            (kind, line)
        })
        .collect()
}

/// The marker of a plan step: `[ ]` pending, `[>]` in progress, `[ok]` done.
pub fn plan_marker(status: PlanStatus) -> &'static str {
    match status {
        PlanStatus::Pending => "[ ]",
        PlanStatus::InProgress => "[>]",
        PlanStatus::Completed => "[ok]",
    }
}

/// The answers of a question request once every question has a choice
/// (question id → option label or the user's own text, not blank);
/// `None` while one is missing.
pub fn question_answers(
    questions: &[Question],
    chosen: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    questions
        .iter()
        .map(|q| {
            chosen
                .get(&q.id)
                .map(|text| text.trim())
                .filter(|text| !text.is_empty())
                .map(|text| (q.id.clone(), text.to_string()))
        })
        .collect()
}

/// The hint of the text field: who it writes to and when it goes.
pub fn field_hint(state: &ChatState, name: &str) -> String {
    let when = match state.status {
        ChatStatus::Working => "se enviará al acabar el turno",
        ChatStatus::Waiting => "se enviará cuando respondas",
        _ => "/ comandos · @ ficheros · shift+enter nueva línea",
    };
    format!("escribe a {name}… · {when}")
}
