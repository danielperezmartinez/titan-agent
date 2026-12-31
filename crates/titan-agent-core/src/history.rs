//! The sessions of each project that are no longer active
//! (docs/Decisiones/ADR-0025): the ones Claude Code stopped or finished
//! (`claude agents --json --all`), the Codex threads that are neither loaded
//! nor recent (`thread/list`), and the ones archived from titan-agent
//! (ADR-0021). Pure: how they are told apart, merged and searched.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::archive::ArchivedSession;
use crate::chat::ChatItemKind;
use crate::chat::claude::ClaudeChat;
use crate::discovery::claude_session;
use crate::session::{AgentCli, Session, SessionKind, SessionState};
use crate::tree::same_root;

/// Why a session is no longer active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PastState {
    /// Stopped by someone (`claude stop`, «detener», a refused `claude rm`).
    Stopped,
    /// Its work ended: Claude Code retired it, or a Codex thread at rest.
    Finished,
    Failed,
    /// Archived from titan-agent.
    Archived,
}

impl PastState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stopped => "detenida",
            Self::Finished => "terminada",
            Self::Failed => "terminada con error",
            Self::Archived => "archivada",
        }
    }
}

/// A session that is no longer active: what is shown of it in the history
/// and, opened, as a finished session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastSession {
    pub session: Session,
    pub state: PastState,
    /// Its last activity (the transcript's, the thread's update, the
    /// archiving), in Unix milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_ms: Option<i64>,
    /// Its first message, the brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
}

impl PastSession {
    /// A session as it is shown once it has no process: finished, without a
    /// terminal to attach to and nothing to stop.
    pub fn new(session: &Session, state: PastState) -> PastSession {
        let mut session = session.clone();
        session.state = SessionState::Finished {
            failed: state == PastState::Failed,
        };
        session.pid = None;
        session.attach = None;
        session.dialog = false;
        session.stoppable = false;
        session.launched_here = false;
        PastSession {
            last_ms: session.started_at_ms,
            session,
            state,
            prompt: None,
        }
    }

    pub fn archived(archived: &ArchivedSession) -> PastSession {
        let session = Session {
            key: archived.key.clone(),
            agent: archived.agent,
            cli_id: archived.cli_id.clone(),
            name: archived.name.clone(),
            cwd: archived.cwd.clone(),
            project_root: archived.project_root.clone(),
            project: archived.project.clone(),
            kind: SessionKind::Background,
            state: SessionState::Finished { failed: false },
            model: None,
            effort: None,
            role: None,
            parent: None,
            started_at_ms: None,
            state_since_ms: None,
            pid: None,
            attach: None,
            dialog: false,
            stoppable: false,
            launched_here: false,
            facts: Default::default(),
        };
        PastSession {
            session,
            state: PastState::Archived,
            last_ms: Some(archived.archived_ms),
            prompt: None,
        }
    }

    pub fn key(&self) -> &str {
        &self.session.key
    }

    /// `[<] reanudar`: Claude Code wakes it without a turn. A Codex thread
    /// is resumed by writing in its chat; an archived one is recovered.
    pub fn resumable(&self) -> bool {
        self.session.agent == AgentCli::ClaudeCode
            && matches!(self.state, PastState::Stopped | PastState::Finished)
    }
}

/// The state that `claude agents --json --all` gives to a session without a
/// process that is no longer active.
fn claude_past_state(entry: &Value) -> Option<PastState> {
    if entry.get("pid").is_some_and(|pid| !pid.is_null()) {
        return None;
    }
    match entry.get("state").and_then(Value::as_str)? {
        "stopped" => Some(PastState::Stopped),
        "done" | "completed" => Some(PastState::Finished),
        "failed" | "error" => Some(PastState::Failed),
        _ => None,
    }
}

/// Splits `claude agents --json --all` (checked with 2.1.353) into the
/// active sessions, the same that `claude agents --json` gives, and the
/// past ones: `done` or `stopped` and without a process.
pub fn split_claude_agents(json: &str) -> Result<(Vec<Session>, Vec<PastSession>), String> {
    let value: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let entries = value
        .as_array()
        .ok_or_else(|| "claude agents --json did not return an array".to_string())?;
    let mut live = Vec::new();
    let mut past = Vec::new();
    for entry in entries {
        let Some(session) = claude_session(entry) else {
            continue;
        };
        match claude_past_state(entry) {
            Some(state) => past.push(PastSession::new(&session, state)),
            None => live.push(session),
        }
    }
    Ok((live, past))
}

/// The history of a project: its past sessions and the archived ones, the
/// most recent first, without the ones that are active again.
pub fn project_history(
    root: &str,
    past: &[PastSession],
    archived: &[ArchivedSession],
    live: &[Session],
) -> Vec<PastSession> {
    let active = |key: &str| live.iter().any(|s| s.key == key);
    let mut list: Vec<PastSession> = archived
        .iter()
        .filter(|a| same_root(&a.project_root, root) && !active(&a.key))
        .map(PastSession::archived)
        .collect();
    for p in past {
        let key = p.key();
        if same_root(&p.session.project_root, root)
            && !active(key)
            && !list.iter().any(|seen| seen.key() == key)
        {
            list.push(p.clone());
        }
    }
    list.sort_by(|a, b| {
        b.last_ms
            .cmp(&a.last_ms)
            .then_with(|| a.session.name.cmp(&b.session.name))
    });
    list
}

/// Longest brief kept, in characters.
const PROMPT_CHARS: usize = 200;

/// The first message of the user in the beginning of a Claude Code
/// transcript, in one line.
pub fn claude_first_prompt(head: &str) -> Option<String> {
    let mut chat = ClaudeChat::default();
    for line in head.lines() {
        for item in chat.feed(line) {
            if let ChatItemKind::User { text, .. } = item.kind {
                let words: Vec<&str> = text.split_whitespace().collect();
                if !words.is_empty() {
                    return Some(words.join(" ").chars().take(PROMPT_CHARS).collect());
                }
            }
        }
    }
    None
}

/// Lower case and without accents, for a search that ignores both.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Whether every word of `query` is in one of `fields`, ignoring case and
/// accents. An empty query matches everything.
pub fn search_matches(query: &str, fields: &[&str]) -> bool {
    text_matches(query, &search_text(fields))
}

/// The fields of a session as the search looks at them, to work them out
/// once and match many queries against them with [`text_matches`].
pub fn search_text(fields: &[&str]) -> String {
    fold(&fields.join("\n"))
}

/// Whether every word of `query` is in `text`, made by [`search_text`].
pub fn text_matches(query: &str, text: &str) -> bool {
    fold(query)
        .split_whitespace()
        .all(|word| text.contains(word))
}

/// What the search looks at in a session besides its state and date: name,
/// brief, folder, branch, CLI and model.
pub fn search_fields(session: &Session, prompt: Option<&str>) -> Vec<String> {
    let folder = session
        .cwd
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    vec![
        session.name.clone(),
        prompt.unwrap_or_default().to_string(),
        folder.to_string(),
        session.facts.branch.clone().unwrap_or_default(),
        session.agent.to_string(),
        session.agent.tag().to_string(),
        match session.agent {
            AgentCli::ClaudeCode => "claude".to_string(),
            AgentCli::Codex => "codex".to_string(),
        },
        session.model.clone().unwrap_or_default(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: &str = r#"[
        {"id":"a1","sessionId":"s1","cwd":"/p","kind":"background","name":"viva","state":"working","status":"busy","pid":10},
        {"id":"a2","sessionId":"s2","cwd":"/p","kind":"background","name":"espera","state":"blocked"},
        {"id":"a3","sessionId":"s3","cwd":"/p","kind":"background","name":"hecha con proceso","state":"done","status":"idle","pid":11},
        {"id":"a4","sessionId":"s4","cwd":"/p","kind":"background","name":"detenida","state":"stopped","startedAt":5},
        {"id":"a5","sessionId":"s5","cwd":"/p/.claude/worktrees/w","kind":"background","name":"retirada","state":"done","startedAt":7}
    ]"#;

    #[test]
    fn the_full_list_splits_like_the_short_one() {
        let (live, past) = split_claude_agents(ALL).unwrap();
        let keys: Vec<_> = live.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["cl:s1", "cl:s2", "cl:s3"]);
        let past: Vec<_> = past.iter().map(|p| (p.key(), p.state)).collect();
        assert_eq!(
            past,
            [
                ("cl:s4", PastState::Stopped),
                ("cl:s5", PastState::Finished)
            ]
        );
        assert!(split_claude_agents("{}").is_err());
    }

    #[test]
    fn a_past_session_has_nothing_to_attach_or_stop() {
        let (_, past) = split_claude_agents(ALL).unwrap();
        let p = &past[1];
        assert_eq!(p.session.project_root, "/p");
        assert_eq!(p.session.state, SessionState::Finished { failed: false });
        assert!(p.session.attach.is_none() && !p.session.stoppable);
        assert_eq!(p.last_ms, Some(7));
        assert!(p.resumable());
    }

    #[test]
    fn the_history_merges_archived_and_leaves_out_the_active() {
        let (live, past) = split_claude_agents(ALL).unwrap();
        let archived = ArchivedSession::new(&past[0].session, 100);
        let mut other = past[1].clone();
        other.session.key = "cl:otro".into();
        other.session.project_root = "/q".into();
        let list = project_history(
            "/p/",
            &[past.clone(), vec![other]].concat(),
            &[archived],
            &live,
        );
        let shown: Vec<_> = list.iter().map(|p| (p.key(), p.state)).collect();
        assert_eq!(
            shown,
            [
                ("cl:s4", PastState::Archived),
                ("cl:s5", PastState::Finished)
            ]
        );
        assert!(!list[0].resumable());
        // Woken from a terminal: it is active, not past.
        let mut woken = live.clone();
        woken.push(past[1].session.clone());
        assert_eq!(project_history("/p", &past, &[], &woken).len(), 1);
    }

    #[test]
    fn the_brief_is_the_first_message_of_the_user() {
        let head = concat!(
            r#"{"type":"user","message":{"role":"user","content":"Arregla\n  el mapa"},"uuid":"u1","timestamp":"2026-12-18T10:00:00Z"}"#,
            "\n",
            r#"{"type":"user","message":{"role":"user","content":"otra"},"uuid":"u2","timestamp":"2026-12-18T10:01:00Z"}"#,
            "\n{\"type\":\"assist",
        );
        assert_eq!(
            claude_first_prompt(head).as_deref(),
            Some("Arregla el mapa")
        );
        assert_eq!(claude_first_prompt("{\"type\":\"summ"), None);
    }

    #[test]
    fn the_search_wants_every_word_and_ignores_accents() {
        let fields = ["Migración del login", "rama feat/oauth"];
        assert!(search_matches("", &fields));
        assert!(search_matches("MIGRACION oauth", &fields));
        assert!(!search_matches("migración pagos", &fields));
        let (_, past) = split_claude_agents(ALL).unwrap();
        let fields = search_fields(&past[1].session, Some("Arregla el mapa"));
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        assert!(search_matches("claude mapa w", &fields));
        assert!(!search_matches("codex", &fields));
    }
}
