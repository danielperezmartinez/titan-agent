//! A Claude Code session as a chat (docs/Decisiones/ADR-0012 §3): folds the
//! lines of its local transcript into [`ChatItem`]s. The format is internal
//! to Claude Code and changes between versions, so the parser is tolerant:
//! it only takes `user`, `assistant`, `system/turn_duration` and the queue
//! (`queue-operation` and the `queued_command` attachment) entries,
//! skips what it does not know, and says when it recognized nothing
//! ([`ClaudeChat::recognized`]) instead of inventing. Pure: the daemon reads
//! the file.
//!
//! [`hooks`] maps Claude Code's hooks to requests and the user's answers
//! back, and builds the `/` menu.

use std::collections::HashMap;

use serde_json::Value;

use crate::images::{label, part_images, split_images};

use super::{
    CHAT_ITEMS, ChatItem, ChatItemKind, PlanStatus, PlanStep, QueuedMessage, clip_output, clip_text,
};

pub mod hooks;

/// The chat of one Claude Code session, from its transcript.
#[derive(Debug, Clone, Default)]
pub struct ClaudeChat {
    items: Vec<ChatItem>,
    /// Uuid of the user's last prompt (the turn of what follows).
    turn: String,
    /// A prompt came after the last `turn_duration`.
    turn_open: bool,
    /// Lines seen and lines that were a known entry.
    lines: usize,
    known: usize,
    /// The model of the last assistant message.
    model: Option<String>,
    /// Item id of each tool use, for its result.
    tools: HashMap<String, String>,
    /// What Claude Code has not taken yet, oldest first: the user's messages
    /// and its own notices.
    queue: Vec<QueuedMessage>,
}

/// What an entry of type `user` really is.
enum Prompt {
    /// Written by the user.
    User(String, Vec<String>),
    /// Something Claude Code says itself, as a quiet line.
    Note(String),
    /// The user stopped the turn.
    Interrupted,
    /// Nothing to show.
    Hidden,
}

/// The text between `<tag>` and `</tag>`, if it is there.
fn tagged<'a>(text: &'a str, tag: &str) -> Option<&'a str> {
    let start = text.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = text[start..].find(&format!("</{tag}>"))? + start;
    Some(text[start..end].trim())
}

/// Claude Code puts its own notices, the commands of its terminal and their
/// output in `user` entries, between tags.
fn classify(text: &str) -> Prompt {
    let start = text.trim_start();
    let note = |text: Option<&str>| match text {
        Some(text) if !text.is_empty() => Prompt::Note(text.to_string()),
        _ => Prompt::Hidden,
    };
    if start.starts_with("[Request interrupted by user") {
        Prompt::Interrupted
    } else if start.starts_with("<task-notification>") {
        note(tagged(start, "summary"))
    } else if start.starts_with("<command-name>") || start.starts_with("<command-message>") {
        let name = tagged(start, "command-name").unwrap_or_default();
        let args = tagged(start, "command-args").unwrap_or_default();
        Prompt::User(format!("{name} {args}").trim().to_string(), Vec::new())
    } else if start.starts_with("<bash-input>") {
        let command = tagged(start, "bash-input").unwrap_or("");
        Prompt::User(format!("! {command}"), Vec::new())
    } else if start.starts_with("<bash-stdout>") {
        note(tagged(start, "bash-stdout"))
    } else if start.starts_with("<local-command-stdout>") {
        note(tagged(start, "local-command-stdout"))
    } else if start.starts_with("<system-reminder>") {
        Prompt::Hidden
    } else {
        let (text, images) = split_images(text);
        Prompt::User(text, images)
    }
}

/// What a tool returned: a text, or the `text` parts of a list.
fn result_text(content: Option<&Value>) -> String {
    content.and_then(prompt_text).unwrap_or_default()
}

fn text_of(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A unified-diff-like text of an edit, for the chat's diff block.
fn edit_diff(path: &str, old: &str, new: &str) -> String {
    let mut diff = format!("--- {path}\n+++ {path}\n@@ @@\n");
    for line in old.lines() {
        diff.push('-');
        diff.push_str(line);
        diff.push('\n');
    }
    for line in new.lines() {
        diff.push('+');
        diff.push_str(line);
        diff.push('\n');
    }
    diff
}

/// The paths and diff of a tool that changes files, if it is one.
pub fn file_change(tool: &str, input: &Value) -> Option<(Vec<String>, String)> {
    let path = text_of(
        input
            .get("file_path")
            .or_else(|| input.get("notebook_path")),
    );
    let diff = match tool {
        "Write" => edit_diff(&path, "", &text_of(input.get("content"))),
        "Edit" => edit_diff(
            &path,
            &text_of(input.get("old_string")),
            &text_of(input.get("new_string")),
        ),
        "MultiEdit" => input
            .get("edits")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|edit| {
                edit_diff(
                    &path,
                    &text_of(edit.get("old_string")),
                    &text_of(edit.get("new_string")),
                )
            })
            .collect::<Vec<_>>()
            .join(""),
        "NotebookEdit" => String::new(),
        _ => return None,
    };
    Some((vec![path], clip_text(diff.trim_end())))
}

/// One line that says what a tool does: `Read src/main.rs`, the command
/// of `Bash`.
pub fn tool_line(tool: &str, input: &Value) -> String {
    if tool == "Bash" {
        return text_of(input.get("command"));
    }
    let what = [
        "file_path",
        "path",
        "pattern",
        "url",
        "query",
        "description",
        "prompt",
    ]
    .iter()
    .find_map(|key| input.get(*key).and_then(Value::as_str))
    .map(|text| text.lines().next().unwrap_or("").to_string());
    match what {
        Some(what) if !what.is_empty() => format!("{tool} {what}"),
        _ => tool.to_string(),
    }
}

fn plan_status(text: &str) -> PlanStatus {
    match text {
        "completed" => PlanStatus::Completed,
        "in_progress" => PlanStatus::InProgress,
        _ => PlanStatus::Pending,
    }
}

/// The text of a user entry's content: a string, or its `text` parts.
/// `None` when it only carries tool results.
fn prompt_text(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => {
            let texts: Vec<&str> = parts
                .iter()
                .filter(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|p| p.get("text").and_then(Value::as_str))
                .collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        }
        _ => None,
    }
}

/// The text of a message of the user and the images it carries inside
/// (pasted in the terminal); `None` when it has neither.
fn message(content: &Value) -> Option<(String, Vec<String>)> {
    let images = part_images(Some(content));
    match prompt_text(content) {
        None if images.is_empty() => None,
        text => Some((text.unwrap_or_default(), images)),
    }
}

impl ClaudeChat {
    pub fn new() -> ClaudeChat {
        ClaudeChat::default()
    }

    /// Folds one line of the transcript; returns the items it added or
    /// changed (each once, in order).
    pub fn feed(&mut self, line: &str) -> Vec<ChatItem> {
        let line = line.trim();
        if line.is_empty() {
            return Vec::new();
        }
        self.lines += 1;
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        let kind = entry.get("type").and_then(Value::as_str).unwrap_or("");
        let changed = match kind {
            "user" => self.user(&entry),
            "assistant" => self.assistant(&entry),
            "queue-operation" => {
                self.queue_operation(&entry);
                Vec::new()
            }
            "attachment" => self.absorbed(&entry),
            "system" if entry.get("subtype").and_then(Value::as_str) == Some("turn_duration") => {
                self.known += 1;
                self.turn_open = false;
                // The commands of the turn are over.
                let mut changed = Vec::new();
                for item in &mut self.items {
                    if !item.done && matches!(item.kind, ChatItemKind::Command { .. }) {
                        item.done = true;
                        changed.push(item.id.clone());
                    }
                }
                changed
            }
            _ => Vec::new(),
        };
        let mut out: Vec<ChatItem> = Vec::new();
        for id in changed {
            if out.iter().any(|i| i.id == id) {
                continue;
            }
            if let Some(item) = self.items.iter().find(|i| i.id == id) {
                out.push(item.clone());
            }
        }
        let extra = self.items.len().saturating_sub(CHAT_ITEMS);
        self.items.drain(..extra);
        out
    }

    /// A message enters or leaves Claude Code's own queue.
    fn queue_operation(&mut self, entry: &Value) {
        let content = text_of(entry.get("content"));
        match entry.get("operation").and_then(Value::as_str) {
            Some("enqueue") => self.queue.push(QueuedMessage {
                id: format!("queued-{}", self.lines),
                text: content,
            }),
            // A turn starts with the oldest one.
            Some("dequeue") if !self.queue.is_empty() => {
                self.queue.remove(0);
            }
            Some("remove") => {
                if let Some(at) = self.queue.iter().position(|m| m.text == content) {
                    self.queue.remove(at);
                }
            }
            // Back to the terminal's field, or one this does not know: an
            // empty queue is better than one that never empties.
            Some("popAll") | Some("clear") => self.queue.clear(),
            _ => {}
        }
    }

    /// A message Claude took in the middle of a turn. It is the only thing
    /// read of the attachments.
    fn absorbed(&mut self, entry: &Value) -> Vec<String> {
        let Some(attachment) = entry.get("attachment") else {
            return Vec::new();
        };
        if attachment.get("type").and_then(Value::as_str) != Some("queued_command") {
            return Vec::new();
        }
        let Some((text, embedded)) = attachment.get("prompt").and_then(message) else {
            return Vec::new();
        };
        let id = match text_of(attachment.get("source_uuid")) {
            id if id.is_empty() => format!("absorbed-{}", self.lines),
            id => id,
        };
        let kind = match classify(&text) {
            Prompt::User(text, mut images) => {
                images.extend(embedded);
                ChatItemKind::User {
                    text: clip_text(&text),
                    images,
                }
            }
            Prompt::Note(text) => ChatItemKind::Note {
                text: clip_text(&text),
            },
            Prompt::Interrupted | Prompt::Hidden => return Vec::new(),
        };
        self.push(id.clone(), true, kind);
        vec![id]
    }

    fn user(&mut self, entry: &Value) -> Vec<String> {
        let Some(content) = entry.pointer("/message/content") else {
            return Vec::new();
        };
        self.known += 1;
        // What Claude Code adds itself (command outputs, reminders).
        if entry.get("isMeta").and_then(Value::as_bool) == Some(true) {
            return Vec::new();
        }
        let mut changed = Vec::new();
        if let Some(parts) = content.as_array() {
            for part in parts {
                if part.get("type").and_then(Value::as_str) != Some("tool_result") {
                    continue;
                }
                let tool = text_of(part.get("tool_use_id"));
                let Some(id) = self.tools.get(&tool).cloned() else {
                    continue;
                };
                let failed = part.get("is_error").and_then(Value::as_bool) == Some(true);
                if let Some(item) = self.items.iter_mut().find(|i| i.id == id) {
                    item.done = true;
                    if let ChatItemKind::Command {
                        exit_code,
                        output,
                        tool,
                        ..
                    } = &mut item.kind
                    {
                        *exit_code = Some(if failed { 1 } else { 0 });
                        let text = result_text(part.get("content"));
                        *output = if tool.as_deref() == Some("Read") && !failed {
                            // Its file is not for the chat: only its size.
                            Some(format!("{} líneas", text.lines().count()))
                        } else {
                            clip_output(&text)
                        };
                    }
                    changed.push(id);
                }
            }
        }
        if let Some((text, embedded)) = message(content) {
            let id = text_of(entry.get("uuid"));
            let id = if id.is_empty() {
                format!("user-{}", self.lines)
            } else {
                id
            };
            let kind = match classify(&text) {
                Prompt::User(text, mut images) => {
                    images.extend(embedded);
                    self.turn = id.clone();
                    self.turn_open = true;
                    ChatItemKind::User {
                        text: clip_text(&text),
                        images,
                    }
                }
                Prompt::Note(text) => ChatItemKind::Note {
                    text: clip_text(&text),
                },
                Prompt::Interrupted => {
                    self.turn_open = false;
                    ChatItemKind::Note {
                        text: "turno detenido".into(),
                    }
                }
                Prompt::Hidden => return changed,
            };
            self.push(id.clone(), true, kind);
            changed.push(id);
        }
        changed
    }

    fn assistant(&mut self, entry: &Value) -> Vec<String> {
        let Some(parts) = entry.pointer("/message/content").and_then(Value::as_array) else {
            return Vec::new();
        };
        self.known += 1;
        if let Some(model) = entry.pointer("/message/model").and_then(Value::as_str)
            && !model.starts_with('<')
        {
            self.model = Some(model.to_string());
        }
        let uuid = text_of(entry.get("uuid"));
        let mut changed = Vec::new();
        for (n, part) in parts.iter().enumerate() {
            let own = if uuid.is_empty() {
                format!("assistant-{}-{n}", self.lines)
            } else {
                format!("{uuid}-{n}")
            };
            let kind = match part.get("type").and_then(Value::as_str).unwrap_or("") {
                "text" => {
                    let text = text_of(part.get("text"));
                    if text.trim().is_empty() {
                        continue;
                    }
                    ChatItemKind::Agent {
                        text: clip_text(&text),
                    }
                }
                "thinking" => ChatItemKind::Reasoning {
                    text: clip_text(&text_of(part.get("thinking"))),
                },
                "tool_use" => {
                    let tool = text_of(part.get("name"));
                    let input = part.get("input").cloned().unwrap_or(Value::Null);
                    let tool_id = text_of(part.get("id"));
                    let kind = match tool.as_str() {
                        "TodoWrite" => ChatItemKind::Plan {
                            steps: input
                                .get("todos")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .map(|todo| PlanStep {
                                    text: clip_text(&text_of(todo.get("content"))),
                                    status: plan_status(
                                        todo.get("status").and_then(Value::as_str).unwrap_or(""),
                                    ),
                                })
                                .collect(),
                        },
                        "ExitPlanMode" => ChatItemKind::Agent {
                            text: clip_text(&format!("**Plan**\n\n{}", text_of(input.get("plan")))),
                        },
                        "AskUserQuestion" => ChatItemKind::Note {
                            text: clip_text(&format!(
                                "pregunta: {}",
                                input
                                    .get("questions")
                                    .and_then(Value::as_array)
                                    .into_iter()
                                    .flatten()
                                    .map(|q| text_of(q.get("question")))
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            )),
                        },
                        _ => match file_change(&tool, &input) {
                            Some((paths, diff)) => ChatItemKind::FileChange { paths, diff },
                            None => ChatItemKind::Command {
                                command: clip_text(&tool_line(&tool, &input)),
                                exit_code: None,
                                tool: Some(tool.clone()),
                                output: None,
                                duration_ms: None,
                            },
                        },
                    };
                    let id = if tool_id.is_empty() { own } else { tool_id };
                    self.tools.insert(id.clone(), id.clone());
                    let running = matches!(kind, ChatItemKind::Command { .. });
                    self.push(id.clone(), !running, kind);
                    changed.push(id);
                    continue;
                }
                _ => continue,
            };
            self.push(own.clone(), true, kind);
            changed.push(own);
        }
        changed
    }

    fn push(&mut self, id: String, done: bool, kind: ChatItemKind) {
        let item = ChatItem {
            id: id.clone(),
            turn: self.turn.clone(),
            done,
            kind,
        };
        match self.items.iter_mut().find(|i| i.id == id) {
            Some(old) => *old = item,
            None => self.items.push(item),
        }
    }

    pub fn items(&self) -> &[ChatItem] {
        &self.items
    }

    /// Whether the format was recognized: an empty transcript, or at least
    /// one known entry.
    pub fn recognized(&self) -> bool {
        self.lines == 0 || self.known > 0
    }

    /// A prompt came and its turn has not ended (no `turn_duration` yet).
    pub fn turn_open(&self) -> bool {
        self.turn_open
    }

    /// The model of the last assistant message.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// The user's messages that Claude has not taken yet, oldest first.
    pub fn queue(&self) -> Vec<QueuedMessage> {
        self.queue
            .iter()
            .filter_map(|m| match classify(&m.text) {
                Prompt::User(text, images) => Some(QueuedMessage {
                    id: m.id.clone(),
                    text: label(&text, images.len()),
                }),
                _ => None,
            })
            .collect()
    }

    /// How many messages of the user are exactly `text` (trimmed, with its
    /// mentions of images), taken or still in the queue: a sent message
    /// arrived when this grows.
    pub fn prompts(&self, text: &str) -> usize {
        let (text, images) = split_images(text.trim());
        let text = clip_text(text.trim());
        let taken = self
            .items
            .iter()
            .filter(|i| matches!(&i.kind, ChatItemKind::User { text: t, images: i } if t.trim() == text && *i == images))
            .count();
        let waiting = self
            .queue
            .iter()
            .filter(|m| {
                let (queued, with) = split_images(m.text.trim());
                clip_text(queued.trim()) == text && with == images
            })
            .count();
        taken + waiting
    }
}
