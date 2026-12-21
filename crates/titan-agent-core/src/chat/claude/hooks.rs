//! Claude Code's hooks as chat requests (docs/Decisiones/ADR-0012 §3), the
//! hook output for each answer of the user, the `--settings` that puts the
//! hooks on a session, the user's settings with the hook for every session
//! (ADR-0024), and the `/` menu. Pure.
//!
//! All of them come by `PermissionRequest`, which runs while Claude Code
//! shows its dialog (ADR-0020):
//! - a command or files to allow;
//! - `AskUserQuestion`: the answers, as `updatedInput`;
//! - `ExitPlanMode`: only a rejection with the user's reason; approving it
//!   is left to the terminal (allowing it here leaves the dialog open).
//!
//! Sessions launched before 0.10.0 also have a `PreToolUse` hook for the
//! last two. It runs before the dialog, which would not be shown while it
//! waits, so it ends at once. The hook never decides alone.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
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
        ("PermissionRequest", "AskUserQuestion") => RequestKind::Question {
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
                        multi: q
                            .get("multiSelect")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                    }
                })
                .collect(),
        },
        ("PermissionRequest", "ExitPlanMode") => RequestKind::Plan {
            plan: clip_text(
                tool_input
                    .get("plan")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
        },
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
    if event != "PermissionRequest" {
        return wrong();
    }
    let deny = |message: &str| json!({"behavior": "deny", "message": message});
    let decision = match (tool, answer) {
        ("AskUserQuestion", ChatAnswer::Answers { answers }) => {
            let mut updated = input.get("tool_input").cloned().unwrap_or(json!({}));
            updated["answers"] = json!(answers);
            json!({"behavior": "allow", "updatedInput": updated})
        }
        ("AskUserQuestion", ChatAnswer::Deny | ChatAnswer::Cancel) => {
            deny("El usuario ha preferido no responder.")
        }
        ("ExitPlanMode", ChatAnswer::Reject { reason }) if !reason.trim().is_empty() => {
            deny(reason.trim())
        }
        ("ExitPlanMode", ChatAnswer::Allow { .. }) => return Ok(None),
        ("AskUserQuestion" | "ExitPlanMode", _) => return wrong(),
        (_, ChatAnswer::Allow { session }) => {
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
        (_, ChatAnswer::Deny) => deny("El usuario lo ha denegado desde titan-agent."),
        (_, ChatAnswer::Cancel) => json!({"behavior": "deny", "interrupt": true,
            "message": "El usuario ha cancelado el turno desde titan-agent."}),
        _ => return wrong(),
    };
    Ok(Some(json!({"hookSpecificOutput": {
        "hookEventName": "PermissionRequest", "decision": decision}})))
}

/// Seconds a hook waits for the chat. Its dialog is in the terminal all the
/// while, so it only has to outlast the user being away.
pub const HOOK_TIMEOUT_S: u64 = 24 * 60 * 60;

/// The `--settings` JSON with titan-agent's hooks; `command` is the hook
/// command (`'<titan-agentd>' hook --socket '<socket>'`).
pub fn hook_settings(command: &str) -> String {
    let hook = json!([{"type": "command", "command": command, "timeout": HOOK_TIMEOUT_S}]);
    json!({"hooks": {
        "PermissionRequest": [{"matcher": "*", "hooks": hook}],
    }})
    .to_string()
}

/// Whether the user's Claude Code settings carry titan-agent's hook for
/// every session (ADR-0024).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlobalHook {
    /// Not there.
    Off,
    /// There, with this daemon's command.
    Ours,
    /// There, with another titan-agent's (the stable app or the canary).
    Other,
}

/// Whether `command` (a hook's) is titan-agent's.
fn is_titan_hook(command: &str) -> bool {
    command.contains("titan-agentd") && command.contains(" hook --socket ")
}

/// The commands of the `PermissionRequest` hooks in Claude Code's settings.
fn permission_commands(settings: &Value) -> impl Iterator<Item = &str> {
    settings
        .pointer("/hooks/PermissionRequest")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|group| group.get("hooks").and_then(Value::as_array))
        .flatten()
        .filter_map(|hook| hook.get("command").and_then(Value::as_str))
}

/// [`GlobalHook`] of the settings for this daemon's hook `command`.
pub fn global_hook(settings: &Value, command: &str) -> GlobalHook {
    let mut state = GlobalHook::Off;
    for found in permission_commands(settings).filter(|c| is_titan_hook(c)) {
        if found == command {
            return GlobalHook::Ours;
        }
        state = GlobalHook::Other;
    }
    state
}

/// The settings with titan-agent's hook for every session: every
/// titan-agent hook taken out (another app's too: only one answers), then
/// `command`'s added if it is `Some`. Everything else stays as it was; a
/// group, a list or `hooks` left empty goes away.
pub fn with_global_hook(mut settings: Value, command: Option<&str>) -> Result<Value, String> {
    let root = settings
        .as_object_mut()
        .ok_or("los ajustes de Claude Code no son un objeto JSON")?;
    if let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) {
        if let Some(groups) = hooks
            .get_mut("PermissionRequest")
            .and_then(Value::as_array_mut)
        {
            for group in groups.iter_mut() {
                if let Some(list) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                    list.retain(|hook| {
                        !hook
                            .get("command")
                            .and_then(Value::as_str)
                            .is_some_and(is_titan_hook)
                    });
                }
            }
            groups.retain(|group| {
                group
                    .get("hooks")
                    .and_then(Value::as_array)
                    .is_none_or(|list| !list.is_empty())
            });
            if groups.is_empty() {
                hooks.remove("PermissionRequest");
            }
        }
        if hooks.is_empty() {
            root.remove("hooks");
        }
    }
    if let Some(command) = command {
        let hooks = root
            .entry("hooks")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or("`hooks` no es un objeto en los ajustes de Claude Code")?;
        let groups = hooks
            .entry("PermissionRequest")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("`hooks.PermissionRequest` no es una lista en los ajustes de Claude Code")?;
        groups.push(json!({"matcher": "*", "hooks": [
            {"type": "command", "command": command, "timeout": HOOK_TIMEOUT_S}]}));
    }
    Ok(settings)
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
