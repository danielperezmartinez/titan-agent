//! Claude Code's hooks as chat requests (docs/Decisiones/ADR-0012 §3), the
//! hook output for each answer of the user, the `--settings` that puts the
//! hooks on a session, and the `/` menu. Pure.
//!
//! What a hook does, by event and tool:
//! - `PermissionRequest`: a command or files to allow; for `ExitPlanMode`
//!   and `AskUserQuestion` it never decides (they are `PreToolUse`'s, and
//!   the plan is approved in the terminal).
//! - `PreToolUse` on `AskUserQuestion`: the answers, as `updatedInput`.
//! - `PreToolUse` on `ExitPlanMode`: only a rejection with the user's
//!   reason; approving it is left to the terminal (no hook can).
//!
//! The hook never decides alone: with no answer it ends without output
//! and Claude Code shows its own dialog.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::super::{
    ChatAnswer, MenuAction, MenuEntry, Question, QuestionOption, RequestKind, clip_text,
};
use super::{file_change, tool_line};

/// What a hook asks: the full session id and the request for the chat.
/// `None`: nothing for the chat (the hook ends without deciding).
pub fn hook_request(input: &Value) -> Option<(String, RequestKind)> {
    let session = input.get("session_id").and_then(Value::as_str)?.to_string();
    let event = input.get("hook_event_name").and_then(Value::as_str)?;
    let tool = input.get("tool_name").and_then(Value::as_str)?;
    let tool_input = input.get("tool_input").cloned().unwrap_or(Value::Null);
    let kind = match (event, tool) {
        ("PermissionRequest", "ExitPlanMode" | "AskUserQuestion") => return None,
        ("PermissionRequest", _) => match file_change(tool, &tool_input) {
            Some((paths, diff)) => RequestKind::Files {
                paths,
                diff,
                reason: None,
            },
            None => RequestKind::Command {
                command: clip_text(&tool_line(tool, &tool_input)),
                cwd: input.get("cwd").and_then(Value::as_str).map(str::to_string),
                reason: tool_input
                    .get("description")
                    .and_then(Value::as_str)
                    .filter(|_| tool == "Bash")
                    .map(str::to_string),
            },
        },
        ("PreToolUse", "AskUserQuestion") => RequestKind::Question {
            questions: tool_input
                .get("questions")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|q| {
                    let text = |key: &str| {
                        q.get(key)
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string()
                    };
                    Question {
                        // Claude Code takes the answers by question text.
                        id: text("question"),
                        header: text("header"),
                        question: text("question"),
                        options: q
                            .get("options")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .map(|o| QuestionOption {
                                label: o
                                    .get("label")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string(),
                                description: o
                                    .get("description")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string(),
                            })
                            .collect(),
                        other: true,
                    }
                })
                .collect(),
        },
        ("PreToolUse", "ExitPlanMode") => RequestKind::Plan {
            plan: clip_text(
                tool_input
                    .get("plan")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
        },
        _ => return None,
    };
    Some((session, kind))
}

/// What the hook prints for `answer` to the request it made from `input`.
/// `Ok(None)`: no decision (Claude Code shows its dialog). Errors when the
/// answer does not fit the request.
pub fn hook_output(input: &Value, answer: &ChatAnswer) -> Result<Option<Value>, String> {
    let wrong = || Err("esa respuesta no encaja con la petición".to_string());
    let event = input
        .get("hook_event_name")
        .and_then(Value::as_str)
        .unwrap_or("");
    let tool = input.get("tool_name").and_then(Value::as_str).unwrap_or("");
    if answer == &ChatAnswer::Terminal {
        return Ok(None);
    }
    match (event, tool) {
        ("PermissionRequest", _) => {
            let decision = match answer {
                ChatAnswer::Allow { session } => {
                    let mut decision = json!({"behavior": "allow"});
                    if *session
                        && let Some(suggestions) = input
                            .get("permission_suggestions")
                            .filter(|s| s.as_array().is_some_and(|a| !a.is_empty()))
                    {
                        decision["updatedPermissions"] = suggestions.clone();
                    }
                    decision
                }
                ChatAnswer::Deny => json!({"behavior": "deny",
                    "message": "El usuario lo ha denegado desde titan-agent."}),
                ChatAnswer::Cancel => json!({"behavior": "deny", "interrupt": true,
                    "message": "El usuario ha cancelado el turno desde titan-agent."}),
                _ => return wrong(),
            };
            Ok(Some(json!({"hookSpecificOutput": {
                "hookEventName": "PermissionRequest", "decision": decision}})))
        }
        ("PreToolUse", "AskUserQuestion") => match answer {
            ChatAnswer::Answers { answers } => {
                let mut updated = input.get("tool_input").cloned().unwrap_or(json!({}));
                updated["answers"] = json!(answers);
                Ok(Some(pre_tool_use("allow", None, Some(updated))))
            }
            ChatAnswer::Deny | ChatAnswer::Cancel => Ok(Some(pre_tool_use(
                "deny",
                Some("El usuario ha preferido no responder."),
                None,
            ))),
            _ => wrong(),
        },
        ("PreToolUse", "ExitPlanMode") => match answer {
            ChatAnswer::Reject { reason } if !reason.trim().is_empty() => {
                Ok(Some(pre_tool_use("deny", Some(reason.trim()), None)))
            }
            ChatAnswer::Allow { .. } => Ok(None),
            _ => wrong(),
        },
        _ => wrong(),
    }
}

fn pre_tool_use(decision: &str, reason: Option<&str>, input: Option<Value>) -> Value {
    let mut out = json!({"hookEventName": "PreToolUse", "permissionDecision": decision});
    if let Some(reason) = reason {
        out["permissionDecisionReason"] = json!(reason);
    }
    if let Some(input) = input {
        out["updatedInput"] = input;
    }
    json!({ "hookSpecificOutput": out })
}

/// Seconds a hook waits for the chat before Claude Code shows its dialog.
pub const HOOK_TIMEOUT_S: u64 = 600;

/// The `--settings` JSON with titan-agent's hooks; `command` is the hook
/// command (`'<titan-agentd>' hook --socket '<socket>'`).
pub fn hook_settings(command: &str) -> String {
    let hook = json!([{"type": "command", "command": command, "timeout": HOOK_TIMEOUT_S}]);
    json!({"hooks": {
        "PermissionRequest": [{"matcher": "*", "hooks": hook}],
        "PreToolUse": [{"matcher": "AskUserQuestion|ExitPlanMode", "hooks": hook}],
    }})
    .to_string()
}

/// Claude Code's own commands: they open the terminal with the command
/// typed, and the user presses Enter there.
const CLI_COMMANDS: [(&str, &str); 10] = [
    ("/compact", "resumir la conversación"),
    ("/clear", "empezar de cero"),
    ("/model", "cambiar de modelo"),
    ("/context", "qué ocupa el contexto"),
    ("/cost", "uso de la sesión"),
    ("/permissions", "permisos de las herramientas"),
    ("/memory", "editar la memoria"),
    ("/review", "revisar los cambios"),
    ("/agents", "subagentes"),
    ("/mcp", "servidores MCP"),
];

/// The `/` menu of a Claude Code session: the CLI's commands (to the
/// terminal) and the skills `(name, description)`, sent as a message with
/// the name at the start, without the slash.
pub fn claude_menu(skills: &[(String, String)]) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = CLI_COMMANDS
        .iter()
        .map(|(command, description)| MenuEntry {
            label: command.to_string(),
            description: description.to_string(),
            group: "comandos".into(),
            action: MenuAction::Terminal {
                text: command.to_string(),
            },
        })
        .collect();
    // The window does this one by itself (`session_rename`).
    entries.push(MenuEntry {
        label: "/rename".into(),
        description: "cambiar el nombre de la sesión".into(),
        group: "comandos".into(),
        action: MenuAction::Insert {
            text: "/rename ".into(),
        },
    });
    let mut seen = Vec::new();
    for (name, description) in skills {
        if name.is_empty() || seen.contains(name) {
            continue;
        }
        seen.push(name.clone());
        entries.push(MenuEntry {
            label: name.clone(),
            description: description.clone(),
            group: "skills".into(),
            action: MenuAction::Insert {
                text: format!("{name} "),
            },
        });
    }
    entries
}

/// `name` and `description` of a `SKILL.md`'s front matter; `None` without
/// a name.
pub fn skill_front(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let mut fields = BTreeMap::new();
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
            fields.insert(key.trim().to_string(), value.to_string());
        }
    }
    let name = fields.remove("name").filter(|n| !n.is_empty())?;
    let description = fields.remove("description").unwrap_or_default();
    Some((name, description))
}
