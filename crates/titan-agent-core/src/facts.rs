//! What the detail panel shows of a session besides its state: the context
//! in use, the permission mode and the git branch. Every one is optional: it
//! is shown only when its CLI (or git) says it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::session::short_model;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionFacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextUse>,
    /// As the CLI names it (`auto`, `plan`, `acceptEdits`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission: Option<String>,
    /// Branch of the working folder, or the short commit of a detached one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

impl SessionFacts {
    pub fn is_empty(&self) -> bool {
        *self == SessionFacts::default()
    }
}

/// Tokens of the last request to the model: what its context holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextUse {
    pub used: u64,
    /// Size of the model's window, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
}

impl ContextUse {
    /// A window smaller than what it holds is not the real one.
    pub fn new(used: u64, window: Option<u64>) -> ContextUse {
        ContextUse {
            used,
            window: window.filter(|window| *window > 0 && used <= *window),
        }
    }

    /// From 0 to 1.
    pub fn share(self) -> Option<f32> {
        self.window
            .map(|window| (self.used as f64 / window as f64) as f32)
    }
}

/// `1234` → `1,2k`, `182000` → `182k`, `1000000` → `1M`.
pub fn tokens(count: u64) -> String {
    let (scaled, unit) = match count {
        0..=999 => return count.to_string(),
        // 999 500 and more would read `1000k`.
        1_000..=999_499 => (count as f64 / 1e3, "k"),
        _ => (count as f64 / 1e6, "M"),
    };
    let text = if scaled < 10. {
        format!("{scaled:.1}")
    } else {
        format!("{scaled:.0}")
    };
    let text = text.strip_suffix(".0").unwrap_or(&text).replace('.', ",");
    format!("{text}{unit}")
}

/// What the end of a Claude Code transcript says of its session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranscriptFacts {
    /// Short name of the last model that answered.
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission: Option<String>,
    pub context: Option<ContextUse>,
}

/// Reads the tail of a transcript, from its end (checked with Claude Code
/// 2.1.348). The answers of subagents do not count, and after a compaction
/// the context is the one it left.
pub fn transcript_facts(tail: &str) -> TranscriptFacts {
    let mut facts = TranscriptFacts::default();
    let mut compacted = None;
    for line in tail.lines().rev() {
        let answer = facts.model.is_none() && line.contains("\"usage\"");
        let permission = facts.permission.is_none() && line.contains("\"permission-mode\"");
        let boundary =
            facts.model.is_none() && compacted.is_none() && line.contains("\"compact_boundary\"");
        if !(answer || permission || boundary) {
            continue;
        }
        // The first line of the tail may be cut.
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let text = |key: &str| entry.get(key).and_then(Value::as_str);
        match text("type") {
            Some("permission-mode") if permission => {
                facts.permission = text("permissionMode").map(str::to_string);
            }
            Some("system") if boundary && text("subtype") == Some("compact_boundary") => {
                compacted = entry
                    .pointer("/compactMetadata/postTokens")
                    .and_then(Value::as_u64);
            }
            Some("assistant")
                if answer && entry.get("isSidechain").and_then(Value::as_bool) != Some(true) =>
            {
                let model = entry.pointer("/message/model").and_then(Value::as_str);
                let Some(model) = model.filter(|model| model.starts_with("claude-")) else {
                    continue;
                };
                let usage = |key: &str| {
                    entry
                        .pointer(&format!("/message/usage/{key}"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                };
                let used = usage("input_tokens")
                    + usage("cache_read_input_tokens")
                    + usage("cache_creation_input_tokens");
                facts.context = Some(ContextUse::new(
                    compacted.unwrap_or(used),
                    claude_window(model),
                ));
                facts.effort = text("effort").map(str::to_string);
                facts.model = Some(short_model(model));
            }
            _ => {}
        }
    }
    facts
}

/// The context window of a Claude model in Claude Code, which its transcript
/// does not say: 1M since the fifth generation, 200k up to 4.5. Between
/// them it depends on the plan, so it is not known.
fn claude_window(model: &str) -> Option<u64> {
    let mut numbers = model
        .split('-')
        .filter_map(|part| part.parse::<u32>().ok())
        // Not the date of `claude-haiku-4-5-20251001`.
        .filter(|number| *number < 1000);
    match (numbers.next()?, numbers.next().unwrap_or(0)) {
        (5.., _) => Some(1_000_000),
        (4, 6..) => None,
        _ => Some(200_000),
    }
}

/// The context of a Codex thread, from `thread/tokenUsage/updated`.
pub fn codex_context(params: &Value) -> Option<ContextUse> {
    let usage = params.get("tokenUsage")?;
    let used = usage.pointer("/last/totalTokens").and_then(Value::as_u64)?;
    let window = usage.get("modelContextWindow").and_then(Value::as_u64);
    Some(ContextUse::new(used, window))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(model: &str, read: u64, sidechain: bool) -> String {
        json!({"type": "assistant", "isSidechain": sidechain, "effort": "high",
               "message": {"model": model, "usage": {"input_tokens": 2,
               "cache_read_input_tokens": read, "cache_creation_input_tokens": 98}}})
        .to_string()
    }

    #[test]
    fn the_last_answer_of_the_session_gives_its_context() {
        let tail = [
            r#"cut"usage"}"#.to_string(),
            answer("claude-opus-5-5", 900, false),
            json!({"type": "permission-mode", "permissionMode": "plan"}).to_string(),
            answer("claude-opus-5-5", 181_900, false),
            answer("claude-haiku-5-5", 5, true),
            answer("<synthetic>", 0, false),
            json!({"type": "permission-mode", "permissionMode": "auto"}).to_string(),
        ]
        .join("\n");
        let facts = transcript_facts(&tail);
        assert_eq!(facts.model.as_deref(), Some("opus"));
        assert_eq!(facts.effort.as_deref(), Some("high"));
        assert_eq!(facts.permission.as_deref(), Some("auto"));
        let context = facts.context.unwrap();
        assert_eq!((context.used, context.window), (182_000, Some(1_000_000)));
        assert_eq!(context.share(), Some(0.182));
        assert_eq!(transcript_facts("").context, None);
    }

    #[test]
    fn after_a_compaction_the_context_is_what_it_left() {
        let boundary = json!({"type": "system", "subtype": "compact_boundary",
                              "compactMetadata": {"preTokens": 370_000, "postTokens": 54_000}});
        let mut tail = format!("{}\n{boundary}", answer("claude-opus-5-5", 370_000, false));
        assert_eq!(transcript_facts(&tail).context.unwrap().used, 54_000);
        tail += &format!("\n{}", answer("claude-opus-5-5", 60_000, false));
        assert_eq!(transcript_facts(&tail).context.unwrap().used, 60_100);
    }

    #[test]
    fn a_window_is_only_given_when_known() {
        assert_eq!(claude_window("claude-sonnet-5"), Some(1_000_000));
        assert_eq!(claude_window("claude-haiku-4-5-20251001"), Some(200_000));
        assert_eq!(claude_window("claude-opus-4-6"), None);
        assert_eq!(claude_window("claude-sample"), None);
        assert_eq!(ContextUse::new(300, Some(200)).window, None);
        let codex = json!({"tokenUsage": {"last": {"totalTokens": 19_012},
                                          "modelContextWindow": 258_400}});
        assert_eq!(
            codex_context(&codex),
            Some(ContextUse::new(19_012, Some(258_400)))
        );
        assert_eq!(codex_context(&json!({})), None);
    }

    #[test]
    fn tokens_are_short() {
        for (count, text) in [
            (950, "950"),
            (1_234, "1,2k"),
            (182_400, "182k"),
            (999_700, "1M"),
            (1_000_000, "1M"),
        ] {
            assert_eq!(tokens(count), text);
        }
    }
}
