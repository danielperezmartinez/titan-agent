//! The sessions archived from titan-agent (docs/Decisiones/ADR-0021):
//! `archived.json` v1 in its settings folder, kept by the daemon, because
//! Claude Code has no list of them. Pure: the text and the list rules.

use serde::{Deserialize, Serialize};

use crate::session::{AgentCli, Session, SessionState};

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

/// A session that `claude rm` stopped but would not remove, to keep the work
/// of its worktree. `claude agents --json` leaves it out from then on, so
/// the daemon goes on listing it: it can be archived again later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptSession {
    pub session: Session,
    pub kept_ms: i64,
}

impl KeptSession {
    pub fn new(session: &Session, now_ms: i64) -> KeptSession {
        let mut session = session.clone();
        session.state = SessionState::Finished { failed: false };
        session.state_since_ms = Some(now_ms);
        session.pid = None;
        session.dialog = false;
        session.stoppable = false;
        KeptSession {
            session,
            kept_ms: now_ms,
        }
    }
}

/// What `archived.json` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Archive {
    pub sessions: Vec<ArchivedSession>,
    pub kept: Vec<KeptSession>,
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    sessions: Vec<ArchivedSession>,
    /// Since 0.10.0; older versions ignore it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept: Vec<KeptSession>,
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
        kept: file.kept,
    })
}

pub fn render_archive(archive: &Archive) -> String {
    let file = File {
        version: ARCHIVE_VERSION,
        sessions: archive.sessions.clone(),
        kept: archive.kept.clone(),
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

/// Adds to `sessions` the kept ones that their CLI does not list, and forgets
/// the ones that it lists again because they were woken. Returns whether
/// `kept` changed.
pub fn settle_kept(kept: &mut Vec<KeptSession>, sessions: &mut Vec<Session>, now_ms: i64) -> bool {
    let before = kept.len();
    kept.retain(|k| {
        let listed = sessions.iter().any(|s| s.key == k.session.key);
        // A poll that began before it was stopped still lists it.
        !listed || now_ms - k.kept_ms < ARCHIVE_GRACE_MS
    });
    for k in kept.iter() {
        if !sessions.iter().any(|s| s.key == k.session.key) {
            sessions.push(k.session.clone());
        }
    }
    kept.len() != before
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
    fn a_kept_session_stays_listed_until_it_is_woken() {
        let mut kept = vec![KeptSession::new(&listed()[0], 1_000)];
        // Its CLI leaves it out: it is shown, stopped.
        let mut sessions = vec![listed().remove(1)];
        assert!(!settle_kept(&mut kept, &mut sessions, 9_000_000));
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions[1].key, "cl:s1");
        assert_eq!(sessions[1].state, SessionState::Finished { failed: false });
        // A poll that was already running: neither twice nor forgotten.
        let mut sessions = listed();
        assert!(!settle_kept(&mut kept, &mut sessions, 2_000));
        assert_eq!((sessions.len(), kept.len()), (2, 1));
        // Woken from anywhere: its CLI has it again.
        assert!(settle_kept(&mut kept, &mut sessions, 9_000_000));
        assert_eq!((sessions.len(), kept.len()), (2, 0));
    }

    #[test]
    fn a_file_without_kept_sessions_is_read() {
        let old = r#"{"version":1,"sessions":[]}"#;
        assert_eq!(parse_archive(old), Ok(Archive::default()));
    }

    #[test]
    fn the_file_survives_a_round_trip_and_others_are_refused() {
        let archive = Archive {
            sessions: vec![ArchivedSession::new(&listed()[0], 5)],
            kept: vec![KeptSession::new(&listed()[1], 6)],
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
