//! The history of the sessions (docs/Decisiones/ADR-0025): what each CLI
//! lists that is no longer active. Claude Code's comes with every poll
//! (`claude agents --json --all`); Codex's is asked for when a window wants
//! it, at most every [`CODEX_REFRESH`]. The archived ones go in the
//! snapshot, as before (ADR-0021).

use std::time::{Duration, Instant};

use titan_agent_core::history::PastSession;
use titan_agent_core::protocol::HistoryResult;
use titan_agent_core::session::{AgentCli, Session};

use super::archive::claude_resume;
use super::{Hub, State};
use crate::codex::{CodexClient, socket_path as codex_socket_path};

type Failure = (&'static str, String);

/// How old the list of Codex threads may be when a window asks again.
const CODEX_REFRESH: Duration = Duration::from_secs(30);

/// What the daemon knows of the past sessions.
#[derive(Default)]
pub(super) struct Past {
    claude: Vec<PastSession>,
    /// Every Codex thread that is not archived, and when it was read.
    codex: Option<(Instant, Vec<PastSession>)>,
}

/// A past or archived session, as it is shown when opened.
pub(super) fn past_session(state: &State, key: &str) -> Option<Session> {
    find(state, key).map(|p| p.session.clone()).or_else(|| {
        let archived = state.archive.get(key)?;
        Some(PastSession::archived(archived).session)
    })
}

fn find<'a>(state: &'a State, key: &str) -> Option<&'a PastSession> {
    let codex = state.past.codex.iter().flat_map(|(_, list)| list);
    state
        .past
        .claude
        .iter()
        .chain(codex)
        .find(|p| p.key() == key)
}

/// It is no longer past (archived, resumed): out of the lists until the
/// next poll says otherwise.
pub(super) fn forget_past(state: &mut State, key: &str) {
    state.past.claude.retain(|p| p.key() != key);
    if let Some((_, list)) = &mut state.past.codex {
        list.retain(|p| p.key() != key);
    }
}

impl Hub {
    /// What the last poll of Claude Code found that is no longer active.
    pub fn set_claude_past(&self, past: Vec<PastSession>) {
        self.lock().past.claude = past;
    }

    /// The past sessions of every project, the most recent first: neither
    /// the active nor the archived ones. Without Codex, only Claude Code's.
    pub(super) fn history(&self) -> HistoryResult {
        let fresh = self
            .lock()
            .past
            .codex
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < CODEX_REFRESH);
        if !fresh {
            let read = codex_socket_path(&self.config.codex)
                .and_then(|path| CodexClient::connect(&path))
                .and_then(|mut client| client.history());
            match read {
                Ok(list) => self.lock().past.codex = Some((Instant::now(), list)),
                Err(error) => eprintln!("titan-agentd: historial de Codex: {error}"),
            }
        }
        let state = self.lock();
        let codex = state.past.codex.iter().flat_map(|(_, list)| list);
        let mut sessions: Vec<PastSession> = state
            .past
            .claude
            .iter()
            .chain(codex)
            .filter(|p| {
                let key = p.key();
                !state.archive.has(key) && !state.sessions.iter().any(|s| s.key == key)
            })
            .cloned()
            .collect();
        sessions.sort_by_key(|p| std::cmp::Reverse(p.last_ms));
        HistoryResult { sessions }
    }

    /// `[<] reanudar` of a stopped or finished Claude Code session: it goes
    /// on without a turn, and the next poll lists it as active.
    pub(super) fn resume(&self, key: &str) -> Result<(), Failure> {
        let past = find(&self.lock(), key).cloned().ok_or((
            "unknown_session",
            "la sesión no está en el historial".into(),
        ))?;
        if past.session.agent != AgentCli::ClaudeCode {
            return Err((
                "unsupported",
                "un hilo de Codex se reanuda escribiendo en su chat".into(),
            ));
        }
        let session = &past.session;
        let id = key.strip_prefix("cl:").unwrap_or(key);
        claude_resume(
            &self.config.claude,
            id,
            &session.cli_id,
            &[&session.cwd, &session.project_root],
        )
        .map_err(|error| ("resume_failed", error))?;
        forget_past(&mut self.lock(), key);
        Ok(())
    }
}
