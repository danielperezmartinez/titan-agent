//! The conversation of a session (docs/Decisiones/ADR-0012): its items,
//! its state, its queue and the requests that wait for the user, as the
//! daemon sends them to the interface (`chat_*` of the protocol). Pure.
//!
//! [`codex`] builds them from Codex's app-server messages, [`claude`] from
//! Claude Code's local transcript and hooks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub mod claude;
pub mod codex;

/// Items a chat keeps and sends at most (the most recent ones).
pub const CHAT_ITEMS: usize = 300;
/// Characters (not bytes) kept of an item's text or diff.
pub const CHAT_TEXT_MAX: usize = 20_000;

/// One block of the conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatItem {
    /// Unique in the chat; an update of an item keeps its id.
    pub id: String,
    /// Id of the turn it belongs to (empty if none).
    pub turn: String,
    /// `false` while it is still growing (streaming, a running command).
    pub done: bool,
    #[serde(flatten)]
    pub kind: ChatItemKind,
}

/// What an item is. On the wire, `"kind": "<snake_case>"` beside its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatItemKind {
    /// A message of the user.
    User { text: String },
    /// Text of the agent.
    Agent { text: String },
    /// The agent's reasoning summary (shown folded).
    Reasoning { text: String },
    /// A command and, once finished, its exit code.
    Command {
        command: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i64>,
    },
    /// Files changed by one item, with their diff.
    FileChange { paths: Vec<String>, diff: String },
    /// The plan of a turn.
    Plan { steps: Vec<PlanStep> },
    /// The diff of the whole turn so far.
    TurnDiff { diff: String },
    /// A quiet line (e.g. how a request was answered).
    Note { text: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanStep {
    pub text: String,
    pub status: PlanStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanStatus {
    Pending,
    InProgress,
    Completed,
}

/// What the session is doing, for the status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatStatus {
    /// No turn: a message starts one at once.
    #[default]
    Idle,
    /// A turn runs: a message goes to the queue.
    Working,
    /// A request waits for the user.
    Waiting,
    /// It can be read but not written (an interactive session elsewhere).
    ReadOnly,
    /// Its conversation cannot be read: only the terminal.
    Unreadable,
}

/// A message in the official queue, not started yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedMessage {
    pub id: String,
    pub text: String,
}

/// The state of a chat (event `chat_state`): replaces the previous one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ChatState {
    pub session: String,
    pub status: ChatStatus,
    /// Oldest first.
    #[serde(default)]
    pub queue: Vec<QueuedMessage>,
    /// Requests waiting for an answer, oldest first.
    #[serde(default)]
    pub requests: Vec<ChatRequest>,
    /// Why the status is `read_only` or `unreadable`, if it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Something the session asks the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatRequest {
    /// Unique in the chat while it waits.
    pub id: String,
    #[serde(default)]
    pub turn: String,
    #[serde(flatten)]
    pub kind: RequestKind,
}

/// On the wire, `"kind": "<snake_case>"` beside its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RequestKind {
    /// Run a command.
    Command {
        command: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cwd: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// Change files.
    Files {
        paths: Vec<String>,
        diff: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    /// One or more questions with options.
    Question { questions: Vec<Question> },
    /// A tool (MCP server) asks something.
    Elicitation { server: String, message: String },
    /// A plan to approve (Claude Code's `ExitPlanMode`): it is rejected
    /// from the chat, with a reason, and approved in the terminal.
    Plan { plan: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub header: String,
    pub question: String,
    pub options: Vec<QuestionOption>,
    /// Whether a free answer («otra») is allowed.
    pub other: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionOption {
    pub label: String,
    pub description: String,
}

/// The user's answer to a request (request `chat_answer`). On the wire,
/// `"kind": "<snake_case>"` beside its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChatAnswer {
    /// Allow (a command, files, an elicitation); `session`: also the next
    /// ones like it in this session.
    Allow {
        #[serde(default)]
        session: bool,
    },
    /// Deny; the agent goes on.
    Deny,
    /// Deny and stop the turn.
    Cancel,
    /// Question id → the chosen option's label or the user's own text.
    Answers { answers: BTreeMap<String, String> },
    /// Reject a plan with the user's reason.
    Reject { reason: String },
    /// Leave it to the terminal (a plan is approved there).
    Terminal,
}

/// One entry of the `/` menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuEntry {
    /// What is shown and filtered (`/compact`, `$equipo`…).
    pub label: String,
    pub description: String,
    /// Section title of the menu (`comandos`, `modelos`, `skills`…).
    pub group: String,
    pub action: MenuAction,
}

/// On the wire, `"kind": "<snake_case>"` beside its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MenuAction {
    /// Puts `text` in the field in place of what was typed after `/`.
    Insert { text: String },
    /// Runs a command of the daemon (`chat_command`) with these arguments.
    Command {
        command: String,
        #[serde(default)]
        args: BTreeMap<String, String>,
    },
    /// Opens the terminal with `text` typed, without Enter (Claude Code).
    Terminal { text: String },
}

/// `text` cut to [`CHAT_TEXT_MAX`] characters, with `…` when it is cut.
pub fn clip_text(text: &str) -> String {
    if text.chars().count() <= CHAT_TEXT_MAX {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(CHAT_TEXT_MAX - 1).collect();
    cut.push('…');
    cut
}
