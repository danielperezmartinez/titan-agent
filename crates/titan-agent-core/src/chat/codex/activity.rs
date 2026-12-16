//! What Codex does besides talking, running commands and editing, as one
//! line each: searches, reads, tools of MCP servers, subagents, images…
//! The words follow those of its terminal («Searched the web for…»).

use serde_json::Value;

use super::{text_of, texts, unwrap_shell};
use crate::chat::{ChatItemKind, clip_output, clip_text};

/// Characters kept of a tool's arguments.
const ARGS_MAX: usize = 200;

fn str_of<'a>(item: &'a Value, key: &str) -> &'a str {
    item.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn line(label: &str, what: impl Into<String>) -> ChatItemKind {
    ChatItemKind::Activity {
        label: label.to_string(),
        what: clip_text(&what.into()),
        output: None,
        failed: false,
    }
}

/// A command that only reads, lists or searches files, as Codex itself
/// understands it (`commandActions`); `None` for any other.
pub(super) fn explored(item: &Value) -> Option<ChatItemKind> {
    let actions = item.get("commandActions")?.as_array()?;
    let mut label = "";
    let mut parts: Vec<String> = Vec::new();
    for action in actions {
        let path = str_of(action, "path");
        let (verb, what) = match str_of(action, "type") {
            "read" => ("Leyó", str_of(action, "name").to_string()),
            "listFiles" if path.is_empty() => ("Listó", "la carpeta".to_string()),
            "listFiles" => ("Listó", path.to_string()),
            "search" => {
                let query = str_of(action, "query");
                let place = match path {
                    "" => String::new(),
                    path => format!(" en {path}"),
                };
                match query {
                    "" => ("Buscó", format!("ficheros{place}")),
                    query => ("Buscó", format!("«{query}»{place}")),
                }
            }
            _ => return None,
        };
        // The verb is written again only when it changes.
        let part = if label.is_empty() || parts.is_empty() {
            label = verb;
            what
        } else if label == verb {
            what
        } else {
            format!("{} {what}", verb.to_lowercase())
        };
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    if parts.is_empty() {
        return None;
    }
    let code = item.get("exitCode").and_then(Value::as_i64).unwrap_or(0);
    let output = clip_output(str_of(item, "aggregatedOutput"));
    // A search without results ends with 1 and says nothing.
    let failed = code != 0 && !(code == 1 && output.is_none());
    Some(ChatItemKind::Activity {
        label: label.to_string(),
        what: clip_text(&parts.join(", ")),
        output: output.or_else(|| {
            failed.then(|| format!("código {code}: {}", unwrap_shell(str_of(item, "command"))))
        }),
        failed,
    })
}

/// Any other item; `None` for those that say nothing to the user.
pub(super) fn activity(item: &Value) -> Option<ChatItemKind> {
    Some(match str_of(item, "type") {
        "webSearch" => web(item),
        "mcpToolCall" => tool(
            item,
            str_of(item, "server"),
            result_text(item.get("result")),
        ),
        "dynamicToolCall" => {
            let shown = content_text(item.get("contentItems"));
            tool(item, str_of(item, "namespace"), shown)
        }
        "collabAgentToolCall" => subagents(item),
        "subAgentActivity" => {
            let did = match str_of(item, "kind") {
                "started" => "empezó",
                "interacted" => "recibió un mensaje",
                "interrupted" => "se interrumpió",
                "completed" => "terminó",
                _ => "trabajó",
            };
            line("Subagente", format!("{} {did}", str_of(item, "agentPath")))
        }
        "imageView" => line("Vio la imagen", str_of(item, "path")),
        "imageGeneration" => {
            let mut kind = line("Generó una imagen", str_of(item, "savedPath"));
            if let (ChatItemKind::Activity { failed, .. }, Some(_)) =
                (&mut kind, item.get("failure").filter(|f| !f.is_null()))
            {
                *failed = true;
            }
            kind
        }
        "enteredReviewMode" => line("Empezó una revisión", str_of(item, "review")),
        "contextCompaction" => line("Resumió la conversación", "para liberar contexto"),
        _ => return None,
    })
}

fn web(item: &Value) -> ChatItemKind {
    let action = item.get("action").cloned().unwrap_or(Value::Null);
    let query = || {
        let queries: Vec<&str> = action
            .get("queries")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        match (queries.is_empty(), str_of(&action, "query")) {
            (false, _) => queries.join(", "),
            (true, "") => str_of(item, "query").to_string(),
            (true, query) => query.to_string(),
        }
    };
    let mut kind = match str_of(&action, "type") {
        "openPage" => line("Abrió", str_of(&action, "url")),
        "findInPage" => line(
            "Buscó en la página",
            format!(
                "«{}» {}",
                str_of(&action, "pattern"),
                str_of(&action, "url")
            ),
        ),
        _ => line("Buscó en la web", query()),
    };
    let found: Vec<String> = item
        .get("results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|result| {
            let url = result.get("url")?.as_str()?;
            Some(match str_of(result, "title") {
                "" => url.to_string(),
                title => format!("{title} · {url}"),
            })
        })
        .collect();
    if let ChatItemKind::Activity { output, .. } = &mut kind {
        *output = clip_output(&found.join("\n"));
    }
    kind
}

/// A call to a tool: `server.tool` and its arguments, and what it gave.
fn tool(item: &Value, owner: &str, shown: String) -> ChatItemKind {
    let name = [owner, str_of(item, "tool")]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(".");
    let args = match item.get("arguments") {
        None | Some(Value::Null) => String::new(),
        Some(Value::Object(map)) if map.is_empty() => String::new(),
        Some(args) => {
            let text = args.to_string();
            let mut cut: String = text.chars().take(ARGS_MAX).collect();
            if cut.len() < text.len() {
                cut.push('…');
            }
            format!("({cut})")
        }
    };
    let error = item.pointer("/error/message").and_then(Value::as_str);
    ChatItemKind::Activity {
        label: "Usó".into(),
        what: format!("{name}{args}"),
        output: clip_output(error.unwrap_or(&shown)),
        failed: error.is_some()
            || str_of(item, "status") == "failed"
            || item.get("success") == Some(&Value::Bool(false)),
    }
}

fn result_text(result: Option<&Value>) -> String {
    texts(result.and_then(|r| r.get("content")))
}

/// The texts of a dynamic tool's `contentItems`.
fn content_text(items: Option<&Value>) -> String {
    items
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
}

fn subagents(item: &Value) -> ChatItemKind {
    let label = match str_of(item, "tool") {
        "spawnAgent" => "Lanzó un subagente",
        "wait" => "Esperó a sus subagentes",
        "closeAgent" => "Cerró un subagente",
        "interruptAgent" => "Interrumpió un subagente",
        "resumeAgent" => "Retomó un subagente",
        "listAgents" => "Miró sus subagentes",
        _ => "Escribió a un subagente",
    };
    let said: Vec<String> = item
        .get("agentsStates")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|states| states.values())
        .map(|state| text_of(state.get("message")))
        .filter(|message| !message.is_empty())
        .collect();
    let prompt = str_of(item, "prompt");
    let colon = if prompt.is_empty() { "" } else { ":" };
    ChatItemKind::Activity {
        label: format!("{label}{colon}"),
        what: clip_text(prompt),
        output: clip_output(&said.join("\n")),
        failed: str_of(item, "status") == "failed",
    }
}
