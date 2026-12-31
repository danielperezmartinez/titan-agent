//! The sessions archived from titan-agent (docs/Decisiones/ADR-0021 and
//! ADR-0025):
//! `archived.json` v1 in its settings folder, kept by the daemon, because
//! Claude Code has no list of them. Pure: the text and the list rules.

use serde::{Deserialize, Serialize};

use crate::session::{AgentCli, Session};

pub const ARCHIVE_FILE: &str = "archived.json";
const ARCHIVE_VERSION: u32 = 1;

/// How long a CLI may go on listing a session it has just archived (a poll
/// that began before). Later, a listed session is one that came back.
pub const ARCHIVE_GRACE_MS: i64 = 20_000;

/// An archived session: enough to show it and to bring it back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivedSession {
    /// As [`Session::key`].
    pub key: String,
    pub agent: AgentCli,
    pub cli_id: String,
    pub name: String,
    pub cwd: String,
    pub project_root: String,
    pub project: String,
    pub archived_ms: i64,
}

impl ArchivedSession {
    pub fn new(session: &Session, now_ms: i64) -> ArchivedSession {
        ArchivedSession {
            key: session.key.clone(),
            agent: session.agent,
            cli_id: session.cli_id.clone(),
            name: session.name.clone(),
            cwd: session.cwd.clone(),
            project_root: session.project_root.clone(),
            project: session.project.clone(),
            archived_ms: now_ms,
        }
    }
}

/// What `archived.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Archive {
    pub sessions: Vec<ArchivedSession>,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    sessions: Vec<ArchivedSession>,
    // A `kept` list of the first builds of 0.10.0 is ignored: those
    // sessions are in the history now (ADR-0025).
}

/// Anything but a well-formed v1 file is an error, so that the daemon never
/// overwrites a file it does not understand.
pub fn parse_archive(text: &str) -> Result<Archive, String> {
    let file: File =
        serde_json::from_str(text).map_err(|e| format!("{ARCHIVE_FILE} no se entiende: {e}"))?;
    if file.version != ARCHIVE_VERSION {
        return Err(format!("{ARCHIVE_FILE} es de la versión {}", file.version));
    }
    Ok(Archive {
        sessions: file.sessions,
    })
}

pub fn render_archive(archive: &Archive) -> String {
    let file = File {
        version: ARCHIVE_VERSION,
        sessions: archive.sessions.clone(),
    };
    let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
    text.push('\n');
    text
}

/// Compares what the CLIs list with the archive: takes out of `sessions` the
/// ones archived just now, and out of `archive` the ones that came back (also
/// from the CLI itself). Returns whether the archive changed.
pub fn settle_archive(
    archive: &mut Vec<ArchivedSession>,
    sessions: &mut Vec<Session>,
    now_ms: i64,
) -> bool {
    let before = archive.len();
    archive.retain(|archived| {
        now_ms - archived.archived_ms < ARCHIVE_GRACE_MS
            || !sessions.iter().any(|s| s.key == archived.key)
    });
    sessions.retain(|s| !archive.iter().any(|archived| archived.key == s.key));
    archive.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::parse_claude_agents;

    fn listed() -> Vec<Session> {
        parse_claude_agents(
            r#"[{"id":"a1","sessionId":"s1","cwd":"/p","kind":"background","name":"una","status":"idle"},
                {"id":"a2","sessionId":"s2","cwd":"/p","kind":"background","name":"dos","status":"idle"}]"#,
        )
        .unwrap()
    }

    #[test]
    fn a_session_leaves_the_list_and_comes_back() {
        let mut sessions = listed();
        let mut archive = vec![ArchivedSession::new(&sessions[0], 1_000)];
        // The poll that was already running still lists it.
        assert!(!settle_archive(&mut archive, &mut sessions, 2_000));
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].name, "dos");
        // Not listed any more: it stays archived, however long.
        assert!(!settle_archive(&mut archive, &mut sessions, 9_000_000));
        assert_eq!(archive.len(), 1);
        // Resumed from a terminal: it is not archived any more.
        let mut sessions = listed();
        assert!(settle_archive(&mut archive, &mut sessions, 9_000_000));
        assert!(archive.is_empty());
        assert_eq!(sessions.len(), 2);
    }

    #[test]
    fn a_file_with_or_without_kept_sessions_is_read() {
        let old = r#"{"version":1,"sessions":[]}"#;
        assert_eq!(parse_archive(old), Ok(Archive::default()));
        let kept = r#"{"version":1,"sessions":[],"kept":[{"session":{},"kept_ms":1}]}"#;
        assert_eq!(parse_archive(kept), Ok(Archive::default()));
    }

    #[test]
    fn the_file_survives_a_round_trip_and_others_are_refused() {
        let archive = Archive {
            sessions: vec![ArchivedSession::new(&listed()[0], 5)],
        };
        assert_eq!(parse_archive(&render_archive(&archive)), Ok(archive));
        for bad in [
            "",
            "[]",
            r#"{"version":2,"sessions":[]}"#,
            r#"{"version":1}"#,
        ] {
            assert!(parse_archive(bad).is_err(), "{bad}");
        }
    }
}
