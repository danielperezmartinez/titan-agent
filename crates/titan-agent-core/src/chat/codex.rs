//! A Codex thread as a chat: folds the app-server's history, notifications
//! and requests into [`ChatItem`]s, a [`ChatState`] and [`ChatRequest`]s,
//! and turns the user's answers into the JSON-RPC results Codex expects.
//! Pure: the daemon does the I/O.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::images::{label, part_images};

use super::{
    CHAT_ITEMS, ChatAnswer, ChatItem, ChatItemKind, ChatRequest, ChatState, ChatStatus, PlanStatus,
    PlanStep, Question, QuestionOption, QueuedMessage, RequestKind, clip_output, clip_text,
};

mod activity;
mod menu;

pub use menu::{codex_menu, skill_inputs};

/// Prefix of the id of the request made from an item's questions.
pub const ASKED: &str = "asked-";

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

fn text_of(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// `content[]` texts of type `text` (or `input[]`), joined with `\n`.
fn texts(parts: Option<&Value>) -> String {
    parts
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A Codex thread item as a chat item kind; `None` for the kinds not shown.
fn item_kind(item: &Value) -> Option<ChatItemKind> {
    Some(match item.get("type").and_then(Value::as_str)? {
        "userMessage" => ChatItemKind::User {
            text: clip_text(&texts(item.get("content"))),
            images: part_images(item.get("content")),
        },
        "agentMessage" => match async_questions(item) {
            Some(questions) => ChatItemKind::Asked { questions },
            None => ChatItemKind::Agent {
                text: clip_text(&text_of(item.get("text"))),
            },
        },
        // The plan to approve, written; its steps come with the turn.
        "plan" => ChatItemKind::Agent {
            text: clip_text(&format!(
                "**Plan propuesto**\n\n{}",
                item.get("text")?.as_str()?
            )),
        },
        // What the review says.
        "exitedReviewMode" => ChatItemKind::Agent {
            text: clip_text(&text_of(item.get("review"))),
        },
        "reasoning" => ChatItemKind::Reasoning {
            text: clip_text(
                &item
                    .get("summary")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        },
        "commandExecution" => match activity::explored(item) {
            Some(kind) => kind,
            None => ChatItemKind::Command {
                command: clip_text(unwrap_shell(
                    item.get("command").and_then(Value::as_str).unwrap_or(""),
                )),
                exit_code: item.get("exitCode").and_then(Value::as_i64),
                tool: None,
                output: item
                    .get("aggregatedOutput")
                    .and_then(Value::as_str)
                    .and_then(clip_output),
                duration_ms: item.get("durationMs").and_then(Value::as_u64),
            },
        },
        "fileChange" => {
            let changes = item.get("changes").and_then(Value::as_array);
            let field = |key: &str| -> Vec<String> {
                changes
                    .into_iter()
                    .flatten()
                    .filter_map(|change| change.get(key).and_then(Value::as_str))
                    .map(str::to_string)
                    .collect()
            };
            ChatItemKind::FileChange {
                paths: field("path"),
                diff: clip_text(&field("diff").join("\n")),
            }
        }
        _ => return activity::activity(item),
    })
}

/// The questions an agent message carries, if it asks without waiting.
fn async_questions(item: &Value) -> Option<Vec<Question>> {
    let questions: Vec<Question> = item
        .get("questions")?
        .as_array()?
        .iter()
        .enumerate()
        .map(|(n, q)| Question {
            id: n.to_string(),
            header: String::new(),
            question: text_of(q.get("title")),
            options: q
                .get("options")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|label| QuestionOption {
                    label: label.to_string(),
                    description: String::new(),
                })
                .collect(),
            // Codex always takes the user's own words.
            other: true,
            multi: false,
        })
        .collect();
    (!questions.is_empty()).then_some(questions)
}

/// How a turn ended, if Codex says anything of it.
fn turn_end(turn: &Value) -> Option<ChatItem> {
    let duration_ms = turn.get("durationMs").and_then(Value::as_u64);
    let at = turn.get("completedAt").and_then(Value::as_i64);
    let error = match turn.get("status").and_then(Value::as_str) {
        Some("inProgress") => return None,
        Some("interrupted") => Some("interrumpido".to_string()),
        _ => turn
            .pointer("/error/message")
            .and_then(Value::as_str)
            .map(clip_text),
    };
    if duration_ms.is_none() && at.is_none() && error.is_none() {
        return None;
    }
    let turn = text_of(turn.get("id"));
    Some(ChatItem {
        id: format!("end-{turn}"),
        turn,
        done: true,
        kind: ChatItemKind::TurnEnd {
            duration_ms,
            at,
            error,
        },
    })
}

fn plan_status(text: &str) -> PlanStatus {
    match text {
        "completed" => PlanStatus::Completed,
        "inProgress" => PlanStatus::InProgress,
        _ => PlanStatus::Pending,
    }
}

/// A JSON-RPC id as the request's id: a number's digits, a string itself.
fn request_id(id: &Value) -> String {
    match id {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

impl CodexChat {
    /// An empty chat of `thread` for the session key `session`.
    pub fn new(session: &str, thread: &str) -> CodexChat {
        CodexChat {
            thread: thread.to_string(),
            items: Vec::new(),
            state: ChatState {
                session: session.to_string(),
                ..ChatState::default()
            },
            active_turn: None,
            rpc_ids: Vec::new(),
            turn_diffs: Vec::new(),
        }
    }

    /// The history: the `data` of a `thread/turns/list` result (turns
    /// newest first, each with its `items`). Replaces the items.
    pub fn load_turns(&mut self, data: &Value) {
        self.items.clear();
        let turns: Vec<&Value> = data.as_array().into_iter().flatten().collect();
        for turn in turns.into_iter().rev() {
            let id = text_of(turn.get("id"));
            for item in turn
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(kind) = item_kind(item) {
                    self.items.push(ChatItem {
                        id: text_of(item.get("id")),
                        turn: id.clone(),
                        done: true,
                        kind,
                    });
                }
            }
            self.items.extend(turn_end(turn));
        }
        self.trim();
        self.drop_asked();
        // Those the user has not written after.
        let last = self
            .items
            .iter()
            .rposition(|item| matches!(item.kind, ChatItemKind::User { .. }))
            .map_or(0, |at| at + 1);
        let asked: Vec<ChatRequest> = self.items[last..]
            .iter()
            .filter_map(asked_request)
            .collect();
        self.state.requests.extend(asked);
        self.restate();
    }

    /// The thread's `status` object (`{"type": "idle" | "active" | …}`) of
    /// `thread/resume` or `thread/read`.
    pub fn set_status(&mut self, status: &Value) {
        if status.get("type").and_then(Value::as_str) == Some("active") {
            if self.active_turn.is_none() {
                self.active_turn = Some(String::new());
            }
        } else {
            self.active_turn = None;
            self.state.since = None;
        }
        self.restate();
    }

    /// The result of `thread/queue/list` (`{"data": [{id, input}]}`).
    pub fn set_queue(&mut self, result: &Value) {
        self.state.queue = result
            .get("data")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|entry| QueuedMessage {
                id: text_of(entry.get("id")),
                text: label(
                    &texts(entry.get("input")),
                    part_images(entry.get("input")).len(),
                ),
            })
            .collect();
    }

    /// The user already wrote something that waits in the queue when the
    /// chat opens: what was asked before is answered.
    pub fn settle_asked(&mut self) {
        if !self.state.queue.is_empty() {
            self.drop_asked();
        }
    }

    /// The message that answers a question asked without waiting, or `None`
    /// when `request` is not one (it has a JSON-RPC answer: [`Self::answer`]).
    /// The request stays until [`Self::asked_answered`].
    pub fn asked_message(
        &self,
        request: &str,
        answer: &ChatAnswer,
    ) -> Option<Result<String, String>> {
        request.strip_prefix(ASKED)?;
        let waiting = self.state.requests.iter().find(|r| r.id == request);
        Some(match (waiting.map(|r| &r.kind), answer) {
            (Some(RequestKind::Question { questions }), ChatAnswer::Answers { answers }) => {
                asked_text(questions, answers)
            }
            (None, _) => Err(format!("la petición {request} ya no espera")),
            _ => Err("esa respuesta no encaja con la petición".into()),
        })
    }

    /// The answer of `request` was sent: it no longer waits.
    pub fn asked_answered(&mut self, request: &str) {
        self.take_request(request);
        self.restate();
    }

    fn drop_asked(&mut self) {
        self.state.requests.retain(|r| !r.id.starts_with(ASKED));
    }

    /// One message from the app-server: a notification or a request of the
    /// server. Messages of other threads change nothing.
    pub fn apply(&mut self, message: &Value) -> Vec<ChatUpdate> {
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            return Vec::new();
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        if params.get("threadId").and_then(Value::as_str) != Some(self.thread.as_str()) {
            return Vec::new();
        }
        let before = self.state.clone();
        let mut updates = Vec::new();
        if let Some(id) = message.get("id") {
            if let Some(request) = self.request(method, &params, id) {
                self.rpc_ids.push((request.id.clone(), id.clone()));
                self.state.requests.push(request.clone());
                updates.push(ChatUpdate::Request(request));
            }
        } else {
            let turn = text_of(params.get("turnId"));
            match method {
                "item/started" | "item/completed" => {
                    let item = params.get("item").cloned().unwrap_or(Value::Null);
                    if let Some(kind) = item_kind(&item) {
                        let item = ChatItem {
                            id: text_of(item.get("id")),
                            turn,
                            done: method == "item/completed",
                            kind,
                        };
                        let known = self.items.iter().any(|old| old.id == item.id && old.done);
                        let item = self.put(item);
                        // Whatever the user writes answers what was asked.
                        if matches!(item.kind, ChatItemKind::User { .. }) {
                            self.drop_asked();
                        }
                        let request = asked_request(&item).filter(|_| item.done && !known);
                        updates.push(ChatUpdate::Item(item));
                        if let Some(request) = request {
                            self.state.requests.push(request.clone());
                            updates.push(ChatUpdate::Request(request));
                        }
                    }
                }
                "item/agentMessage/delta"
                | "item/plan/delta"
                | "item/reasoning/summaryTextDelta" => {
                    let id = text_of(params.get("itemId"));
                    let delta = text_of(params.get("delta"));
                    if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
                        if let ChatItemKind::Agent { text } | ChatItemKind::Reasoning { text } =
                            &mut item.kind
                        {
                            *text = clip_text(&format!("{text}{delta}"));
                        }
                        item.done = false;
                        updates.push(ChatUpdate::Item(item.clone()));
                    }
                }
                "turn/plan/updated" => {
                    let steps: Vec<PlanStep> = params
                        .get("plan")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|step| PlanStep {
                            text: clip_text(&text_of(step.get("step"))),
                            status: plan_status(
                                step.get("status").and_then(Value::as_str).unwrap_or(""),
                            ),
                        })
                        .collect();
                    let done = steps.iter().all(|s| s.status == PlanStatus::Completed);
                    let item = ChatItem {
                        id: format!("plan-{turn}"),
                        turn,
                        done,
                        kind: ChatItemKind::Plan { steps },
                    };
                    updates.push(ChatUpdate::Item(self.put(item)));
                }
                "turn/diff/updated" => {
                    let diff = text_of(params.get("diff"));
                    self.turn_diffs.retain(|(t, _)| *t != turn);
                    self.turn_diffs.push((turn, diff));
                }
                "turn/started" => {
                    self.active_turn = Some(text_of(params.pointer("/turn/id")));
                    self.state.since = params.pointer("/turn/startedAt").and_then(Value::as_i64);
                }
                "turn/completed" => {
                    let turn = text_of(params.pointer("/turn/id"));
                    self.active_turn = None;
                    self.state.since = None;
                    if let Some(index) = self.turn_diffs.iter().position(|(t, _)| *t == turn) {
                        let (_, diff) = self.turn_diffs.remove(index);
                        let item = ChatItem {
                            id: format!("diff-{turn}"),
                            turn,
                            done: true,
                            kind: ChatItemKind::TurnDiff {
                                diff: clip_text(&diff),
                            },
                        };
                        updates.push(ChatUpdate::Item(self.put(item)));
                    }
                    if let Some(end) = params.get("turn").and_then(turn_end) {
                        updates.push(ChatUpdate::Item(self.put(end)));
                    }
                }
                "thread/status/changed" => {
                    if let Some(status) = params.get("status") {
                        self.set_status(status);
                    }
                }
                "serverRequest/resolved" => {
                    let id = params.get("requestId").map(request_id).unwrap_or_default();
                    if let Some(request) = self.take_request(&id) {
                        let note = ChatItem {
                            id: format!("note-{id}"),
                            turn: request.turn,
                            done: true,
                            kind: ChatItemKind::Note {
                                text: "respondida en otra pantalla".into(),
                            },
                        };
                        updates.push(ChatUpdate::Item(self.put(note)));
                    }
                }
                _ => {}
            }
        }
        self.restate();
        if self.state != before {
            updates.push(ChatUpdate::State);
        }
        updates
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
        let waiting = self
            .state
            .requests
            .iter()
            .find(|r| r.id == request)
            .ok_or_else(|| format!("la petición {request} ya no espera"))?;
        let result = codex_answer(&waiting.kind, answer)?;
        let turn = waiting.turn.clone();
        let rpc = self
            .rpc_ids
            .iter()
            .find(|(id, _)| id == request)
            .map(|(_, rpc)| rpc.clone())
            .unwrap_or(Value::Null);
        self.take_request(request);
        self.restate();
        let note = ChatItem {
            id: format!("note-{request}"),
            turn,
            done: true,
            kind: ChatItemKind::Note {
                text: clip_text(&answer_note(answer)),
            },
        };
        let note = self.put(note);
        Ok((rpc, result, note))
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

    /// Adds `item`, or replaces the one with its id in place; returns it.
    fn put(&mut self, item: ChatItem) -> ChatItem {
        match self.items.iter_mut().find(|old| old.id == item.id) {
            Some(old) => *old = item.clone(),
            None => {
                self.items.push(item.clone());
                self.trim();
            }
        }
        item
    }

    fn trim(&mut self) {
        let extra = self.items.len().saturating_sub(CHAT_ITEMS);
        self.items.drain(..extra);
    }

    fn take_request(&mut self, id: &str) -> Option<ChatRequest> {
        self.rpc_ids.retain(|(request, _)| request != id);
        let index = self.state.requests.iter().position(|r| r.id == id)?;
        Some(self.state.requests.remove(index))
    }

    fn restate(&mut self) {
        if matches!(
            self.state.status,
            ChatStatus::ReadOnly | ChatStatus::Unreadable
        ) {
            return;
        }
        // What was asked without waiting does not stop anything.
        let stops = |r: &ChatRequest| !r.id.starts_with(ASKED);
        self.state.status = if self.state.requests.iter().any(stops) {
            ChatStatus::Waiting
        } else if self.active_turn.is_some() {
            ChatStatus::Working
        } else {
            ChatStatus::Idle
        };
    }

    /// A request of the server as a chat request, if it is one shown.
    fn request(&self, method: &str, params: &Value, id: &Value) -> Option<ChatRequest> {
        let optional = |key: &str| params.get(key).and_then(Value::as_str).map(str::to_string);
        let kind = match method {
            "item/commandExecution/requestApproval" => RequestKind::Command {
                command: clip_text(unwrap_shell(
                    params.get("command").and_then(Value::as_str).unwrap_or(""),
                )),
                cwd: optional("cwd"),
                reason: optional("reason"),
            },
            "item/fileChange/requestApproval" => {
                let item = text_of(params.get("itemId"));
                let (paths, diff) = self
                    .items
                    .iter()
                    .find_map(|i| match &i.kind {
                        ChatItemKind::FileChange { paths, diff } if i.id == item => {
                            Some((paths.clone(), diff.clone()))
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                RequestKind::Files {
                    paths,
                    diff,
                    reason: optional("reason"),
                }
            }
            "item/tool/requestUserInput" => RequestKind::Question {
                questions: params
                    .get("questions")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|q| Question {
                        id: text_of(q.get("id")),
                        header: text_of(q.get("header")),
                        question: text_of(q.get("question")),
                        options: q
                            .get("options")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .map(|o| QuestionOption {
                                label: text_of(o.get("label")),
                                description: text_of(o.get("description")),
                            })
                            .collect(),
                        other: q.get("isOther").and_then(Value::as_bool).unwrap_or(false),
                        multi: false,
                    })
                    .collect(),
            },
            "mcpServer/elicitation/request" => RequestKind::Elicitation {
                server: text_of(params.get("serverName")),
                message: optional("message")
                    .or_else(|| optional("description"))
                    .unwrap_or_default(),
            },
            _ => return None,
        };
        Some(ChatRequest {
            id: request_id(id),
            turn: text_of(params.get("turnId")),
            kind,
        })
    }
}

/// The request of an item that asks without waiting.
fn asked_request(item: &ChatItem) -> Option<ChatRequest> {
    let ChatItemKind::Asked { questions } = &item.kind else {
        return None;
    };
    Some(ChatRequest {
        id: format!("{ASKED}{}", item.id),
        turn: item.turn.clone(),
        kind: RequestKind::Question {
            questions: questions.clone(),
        },
    })
}

/// The answers as the user's message: the answer itself or, with several
/// questions, each one after its question.
fn asked_text(
    questions: &[Question],
    answers: &BTreeMap<String, String>,
) -> Result<String, String> {
    let given: Vec<(&str, &str)> = questions
        .iter()
        .filter_map(|q| Some((q.question.as_str(), answers.get(&q.id)?.trim())))
        .filter(|(_, answer)| !answer.is_empty())
        .collect();
    if given.len() != questions.len() {
        return Err("falta alguna respuesta".into());
    }
    Ok(match given[..] {
        [(_, answer)] => answer.to_string(),
        _ => given
            .iter()
            .map(|(question, answer)| format!("{question}\n{answer}"))
            .collect::<Vec<_>>()
            .join("\n\n"),
    })
}

/// The JSON-RPC result Codex expects for `answer` to a request of `kind`.
/// Errors when the answer does not fit (e.g. `answers` to a command).
pub fn codex_answer(kind: &RequestKind, answer: &ChatAnswer) -> Result<Value, String> {
    let wrong = || Err("esa respuesta no encaja con la petición".to_string());
    match (kind, answer) {
        (RequestKind::Command { .. } | RequestKind::Files { .. }, _) => {
            let decision = match answer {
                ChatAnswer::Allow { session: false } => "accept",
                ChatAnswer::Allow { session: true } => "acceptForSession",
                ChatAnswer::Deny => "decline",
                ChatAnswer::Cancel => "cancel",
                _ => return wrong(),
            };
            Ok(json!({"decision": decision}))
        }
        (RequestKind::Question { .. }, ChatAnswer::Answers { answers }) => {
            let answers: serde_json::Map<String, Value> = answers
                .iter()
                .map(|(id, text)| (id.clone(), json!({"answers": [text]})))
                .collect();
            Ok(json!({"answers": answers}))
        }
        (RequestKind::Elicitation { .. }, ChatAnswer::Allow { .. }) => {
            Ok(json!({"action": "accept", "content": {}}))
        }
        (RequestKind::Elicitation { .. }, ChatAnswer::Deny) => Ok(json!({"action": "decline"})),
        (RequestKind::Elicitation { .. }, ChatAnswer::Cancel) => Ok(json!({"action": "cancel"})),
        _ => wrong(),
    }
}

/// The text of the note left when the user answers (`respondiste «…»`).
pub fn answer_note(answer: &ChatAnswer) -> String {
    let said = match answer {
        ChatAnswer::Allow { session: false } => "permitir".to_string(),
        ChatAnswer::Allow { session: true } => "permitir en esta sesión".to_string(),
        ChatAnswer::Deny => "denegar".to_string(),
        ChatAnswer::Cancel => "cancelar el turno".to_string(),
        ChatAnswer::Answers { answers } => answers.values().cloned().collect::<Vec<_>>().join(", "),
        ChatAnswer::Reject { reason } => format!("rechazar: {reason}"),
        ChatAnswer::Terminal => "en el terminal".to_string(),
    };
    format!("respondiste «{said}»")
}

/// `/usr/bin/bash -lc 'cargo test'` → `cargo test`.
pub fn unwrap_shell(command: &str) -> &str {
    let Some((program, rest)) = command.split_once(' ') else {
        return command;
    };
    let shell = program.rsplit('/').next().unwrap_or(program);
    let Some(script) = ["sh", "bash", "zsh"]
        .contains(&shell)
        .then(|| {
            rest.strip_prefix("-lc ")
                .or_else(|| rest.strip_prefix("-c "))
        })
        .flatten()
    else {
        return command;
    };
    let script = script.trim();
    for quote in ['\'', '"'] {
        if let Some(inner) = script
            .strip_prefix(quote)
            .and_then(|s| s.strip_suffix(quote))
            .filter(|inner| !inner.contains(quote))
        {
            return inner;
        }
    }
    script
}

#[cfg(test)]
mod tests;
