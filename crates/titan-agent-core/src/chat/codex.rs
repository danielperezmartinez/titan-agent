//! A Codex thread as a chat: folds the app-server's history, notifications
//! and requests into [`ChatItem`]s, a [`ChatState`] and [`ChatRequest`]s,
//! and turns the user's answers into the JSON-RPC results Codex expects.
//! Pure: the daemon does the I/O.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::images::{label, part_images};

use super::{
    CHAT_ITEMS, ChatAnswer, ChatItem, ChatItemKind, ChatRequest, ChatState, ChatStatus, MenuAction,
    MenuEntry, PlanStatus, PlanStep, Question, QuestionOption, QueuedMessage, RequestKind,
    clip_output, clip_text,
};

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
        "agentMessage" => ChatItemKind::Agent {
            text: clip_text(&text_of(item.get("text"))),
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
        "commandExecution" => ChatItemKind::Command {
            command: clip_text(unwrap_shell(
                item.get("command").and_then(Value::as_str).unwrap_or(""),
            )),
            exit_code: item.get("exitCode").and_then(Value::as_i64),
            tool: None,
            output: item
                .get("aggregatedOutput")
                .and_then(Value::as_str)
                .and_then(clip_output),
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
        _ => return None,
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
        }
        self.trim();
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
                        updates.push(ChatUpdate::Item(self.put(item)));
                    }
                }
                "item/agentMessage/delta" | "item/reasoning/summaryTextDelta" => {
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
                }
                "turn/completed" => {
                    let turn = text_of(params.pointer("/turn/id"));
                    self.active_turn = None;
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
        self.state.status = if !self.state.requests.is_empty() {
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

fn data(result: &Value) -> impl Iterator<Item = &Value> {
    result
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn command(
    label: String,
    description: String,
    group: &str,
    name: &str,
    args: &[(&str, &str)],
) -> MenuEntry {
    MenuEntry {
        label,
        description,
        group: group.to_string(),
        action: MenuAction::Command {
            command: name.to_string(),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
        },
    }
}

/// The `/` menu of a Codex session from the results of `model/list`,
/// `collaborationMode/list`, `permissionProfile/list` and `skills/list`.
pub fn codex_menu(
    models: &Value,
    modes: &Value,
    profiles: &Value,
    skills: &Value,
) -> Vec<MenuEntry> {
    let mut entries = vec![command(
        "/compact".into(),
        "resumir la conversación".into(),
        "comandos",
        "compact",
        &[],
    )];
    for mode in data(modes) {
        let id = text_of(mode.get("mode"));
        entries.push(command(
            format!("/{id}"),
            text_of(mode.get("name")),
            "modos",
            "mode",
            &[("mode", &id)],
        ));
    }
    for model in data(models).filter(|m| m.get("hidden") != Some(&Value::Bool(true))) {
        let id = text_of(model.get("id"));
        entries.push(command(
            format!("/model {id}"),
            text_of(model.get("displayName")),
            "modelos",
            "model",
            &[("model", &id)],
        ));
    }
    for profile in data(profiles).filter(|p| p.get("allowed") != Some(&Value::Bool(false))) {
        let id = text_of(profile.get("id"));
        entries.push(command(
            format!("/permisos {}", id.trim_start_matches(':')),
            String::new(),
            "permisos",
            "permissions",
            &[("profile", &id)],
        ));
    }
    let mut seen = Vec::new();
    for skill in skill_list(skills) {
        let name = text_of(skill.get("name"));
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        entries.push(MenuEntry {
            label: format!("${name}"),
            description: text_of(skill.get("description")),
            group: "skills".into(),
            action: MenuAction::Insert {
                text: format!("${name} "),
            },
        });
    }
    entries
}

fn skill_list(skills: &Value) -> impl Iterator<Item = &Value> {
    data(skills).flat_map(|entry| {
        entry
            .get("skills")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    })
}

/// The `skill` input elements for the `$<name>` words of `text` that name
/// a skill of a `skills/list` result: `{"type": "skill", "name", "path"}`,
/// once per skill, in the order they appear.
pub fn skill_inputs(text: &str, skills: &Value) -> Vec<Value> {
    let mut inputs: Vec<Value> = Vec::new();
    for word in text.split_whitespace() {
        let Some(name) = word.strip_prefix('$') else {
            continue;
        };
        if inputs.iter().any(|input| input["name"] == name) {
            continue;
        }
        if let Some(skill) =
            skill_list(skills).find(|s| s.get("name").and_then(Value::as_str) == Some(name))
        {
            inputs.push(json!({"type": "skill", "name": name, "path": text_of(skill.get("path"))}));
        }
    }
    inputs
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
