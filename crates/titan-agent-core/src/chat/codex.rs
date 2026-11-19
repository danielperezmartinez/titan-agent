//! A Codex thread as a chat: folds the app-server's history, notifications
//! and requests into [`ChatItem`]s, a [`ChatState`] and [`ChatRequest`]s,
//! and turns the user's answers into the JSON-RPC results Codex expects.
//! Pure: the daemon does the I/O.

use serde_json::Value;

use super::{ChatAnswer, ChatItem, ChatRequest, ChatState, MenuEntry, RequestKind};

/// What one message changed, for the daemon to send on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatUpdate {
    /// A new item, or a new version of one (same id).
    Item(ChatItem),
    /// The state changed (status, queue or requests).
    State,
    /// A new request for the user (the state changed too).
    Request(ChatRequest),
}

/// The chat of one Codex thread.
#[derive(Debug, Clone)]
pub struct CodexChat {
    thread: String,
    items: Vec<ChatItem>,
    state: ChatState,
    active_turn: Option<String>,
    /// JSON-RPC id of each waiting request, by request id.
    rpc_ids: Vec<(String, Value)>,
    /// Diff of each running turn, appended as a `turn_diff` item when the
    /// turn completes.
    turn_diffs: Vec<(String, String)>,
}

impl CodexChat {
    /// An empty chat of `thread` for the session key `session`.
    pub fn new(session: &str, thread: &str) -> CodexChat {
        let _ = (session, thread);
        todo!()
    }

    /// The history: the `data` of a `thread/turns/list` result (turns
    /// newest first, each with its `items`). Replaces the items.
    pub fn load_turns(&mut self, data: &Value) {
        let _ = data;
        todo!()
    }

    /// The thread's `status` object (`{"type": "idle" | "active" | …}`) of
    /// `thread/resume` or `thread/read`.
    pub fn set_status(&mut self, status: &Value) {
        let _ = status;
        todo!()
    }

    /// The result of `thread/queue/list` (`{"data": [{id, input}]}`).
    pub fn set_queue(&mut self, result: &Value) {
        let _ = result;
        todo!()
    }

    /// One message from the app-server: a notification or a request of the
    /// server. Messages of other threads change nothing.
    pub fn apply(&mut self, message: &Value) -> Vec<ChatUpdate> {
        let _ = message;
        todo!()
    }

    /// The user answered `request`: returns the JSON-RPC id to answer, its
    /// result and the note item that records the answer. The request
    /// leaves the state. Errors: unknown request, or an answer that does
    /// not fit its kind.
    pub fn answer(
        &mut self,
        request: &str,
        answer: &ChatAnswer,
    ) -> Result<(Value, Value, ChatItem), String> {
        let _ = (request, answer);
        todo!()
    }

    pub fn items(&self) -> &[ChatItem] {
        &self.items
    }

    pub fn state(&self) -> &ChatState {
        &self.state
    }

    /// The turn in progress, if one is known.
    pub fn active_turn(&self) -> Option<&str> {
        self.active_turn.as_deref()
    }

    pub fn thread(&self) -> &str {
        &self.thread
    }
}

/// The JSON-RPC result Codex expects for `answer` to a request of `kind`.
/// Errors when the answer does not fit (e.g. `answers` to a command).
pub fn codex_answer(kind: &RequestKind, answer: &ChatAnswer) -> Result<Value, String> {
    let _ = (kind, answer);
    todo!()
}

/// The text of the note left when the user answers (`respondiste «…»`).
pub fn answer_note(answer: &ChatAnswer) -> String {
    let _ = answer;
    todo!()
}

/// The `/` menu of a Codex session from the results of `model/list`,
/// `collaborationMode/list`, `permissionProfile/list` and `skills/list`.
pub fn codex_menu(models: &Value, modes: &Value, profiles: &Value, skills: &Value) -> Vec<MenuEntry> {
    let _ = (models, modes, profiles, skills);
    todo!()
}

/// The `skill` input elements for the `$<name>` words of `text` that name
/// a skill of a `skills/list` result: `{"type": "skill", "name", "path"}`,
/// once per skill, in the order they appear.
pub fn skill_inputs(text: &str, skills: &Value) -> Vec<Value> {
    let _ = (text, skills);
    todo!()
}

/// `/usr/bin/bash -lc 'cargo test'` → `cargo test`.
pub fn unwrap_shell(command: &str) -> &str {
    let _ = command;
    todo!()
}
