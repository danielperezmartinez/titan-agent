//! Archiving a session and bringing it back with the official way of each
//! CLI (docs/Decisiones/ADR-0021): `claude rm` and `claude --bg --resume`;
//! `thread/archive` and `thread/unarchive` of Codex's app-server. Checked
//! with Claude Code 2.1.348 and Codex 0.178.
//!
//! Claude Code has no list of the sessions taken out of its own, so the
//! daemon keeps one, `archived.json`, for both CLIs. It also has the
//! sessions that `claude rm` stopped and refused to remove, which `claude
//! agents --json` no longer lists (only with `--all`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use titan_agent_core::archive::{
    ARCHIVE_FILE, ARCHIVE_GRACE_MS, Archive, ArchivedSession, KeptSession, parse_archive,
    render_archive, settle_archive, settle_kept,
};
use titan_agent_core::discovery::parse_claude_agents;
use titan_agent_core::launch::parse_backgrounded_id;
use titan_agent_core::session::{AgentCli, Session, SessionKind, SessionState};

use super::{Hub, State, broadcast_snapshot, launch::run_once, now_ms, rebuild};
use crate::claude::run_with_timeout;
use crate::codex::{CodexClient, socket_path as codex_socket_path};

type Failure = (&'static str, String);

/// How long `claude rm` and `claude --bg --resume` may take.
const LIMIT: Duration = Duration::from_secs(45);
/// How often the kept sessions are looked for in `claude agents --all`.
pub(crate) const KEPT_CHECK: Duration = Duration::from_secs(30);

/// `archived.json` in the settings folder.
pub(super) struct ArchiveStore {
    path: Option<PathBuf>,
    list: Vec<ArchivedSession>,
    kept: Vec<KeptSession>,
    /// Why the file could not be read: it is then never written.
    unreadable: Option<String>,
}

impl ArchiveStore {
    pub(super) fn load(config_dir: Option<&Path>) -> ArchiveStore {
        let path = config_dir.map(|dir| dir.join(ARCHIVE_FILE));
        let read = match path.as_deref().map(std::fs::read_to_string) {
            Some(Ok(text)) => parse_archive(&text),
            Some(Err(error)) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("no se pudo leer {ARCHIVE_FILE}: {error}"))
            }
            _ => Ok(Archive::default()),
        };
        let (archive, unreadable) = match read {
            Ok(archive) => (archive, None),
            Err(error) => {
                eprintln!("titan-agentd: {error}");
                (Archive::default(), Some(error))
            }
        };
        ArchiveStore {
            path,
            list: archive.sessions,
            kept: archive.kept,
            unreadable,
        }
    }

    /// Newest first.
    pub(super) fn list(&self) -> Vec<ArchivedSession> {
        self.list.iter().rev().cloned().collect()
    }

    /// Takes the archived sessions out of what the CLIs list, and adds the
    /// ones that were stopped but not archived.
    pub(super) fn settle(&mut self, sessions: &mut Vec<Session>) {
        let now = now_ms();
        let archived = settle_archive(&mut self.list, sessions, now);
        if settle_kept(&mut self.kept, sessions, now) || archived {
            self.save_or_log();
        }
    }

    fn save_or_log(&self) {
        if let Err(error) = self.save() {
            eprintln!("titan-agentd: {error}");
        }
    }

    /// Through a temporary file, so that it is never left half written.
    fn save(&self) -> Result<(), String> {
        if let Some(error) = &self.unreadable {
            return Err(format!("{error}; no se toca el fichero"));
        }
        let path = self
            .path
            .as_ref()
            .ok_or("no hay carpeta de configuración")?;
        let fail = |error: std::io::Error| format!("no se pudo escribir {ARCHIVE_FILE}: {error}");
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let archive = Archive {
            sessions: self.list.clone(),
            kept: self.kept.clone(),
        };
        std::fs::write(&tmp, render_archive(&archive)).map_err(fail)?;
        std::fs::rename(&tmp, path).map_err(|error| {
            let _ = std::fs::remove_file(&tmp);
            fail(error)
        })
    }
}

impl Hub {
    pub(super) fn archive(&self, key: &str, stop: bool) -> Result<(), Failure> {
        let session = {
            let state = self.lock();
            // Before the CLI does anything: a session archived without a
            // record of it could not be brought back from the window.
            state.archive.save().map_err(|e| ("config_error", e))?;
            state
                .sessions
                .iter()
                .find(|s| s.key == key)
                .cloned()
                .ok_or(("unknown_session", "sesión desconocida".to_string()))?
        };
        if session.state == SessionState::Working && !stop {
            return Err(("busy", "la sesión está trabajando".into()));
        }
        match session.agent {
            AgentCli::Codex => {
                let path = codex_socket_path(&self.config.codex).map_err(|e| ("codex", e))?;
                CodexClient::connect(&path)
                    .and_then(|mut client| {
                        if session.stoppable {
                            client.interrupt(&session.cli_id)?;
                        }
                        client.archive(&session.cli_id)
                    })
                    .map_err(|e| ("archive_failed", e))?;
            }
            AgentCli::ClaudeCode if session.kind != SessionKind::Background => {
                return Err((
                    "unsupported",
                    "es una sesión de otro terminal: ciérrala allí".into(),
                ));
            }
            AgentCli::ClaudeCode => {
                if let Err(refused) = claude_rm(&self.config.claude, &session.cli_id) {
                    self.keep(&session);
                    return Err(refused);
                }
            }
        }
        let mut state = self.lock();
        // Its terminal has nothing to show any more.
        for terminal in state.terminals.values_mut() {
            if terminal.session == key {
                let _ = terminal.killer.kill();
            }
        }
        state.archive.kept.retain(|k| k.session.key != key);
        state.archive.list.retain(|a| a.key != key);
        let archived = ArchivedSession::new(&session, now_ms());
        state.archive.list.push(archived);
        state.archive.save_or_log();
        refresh(&mut state);
        Ok(())
    }

    /// `claude rm` said no: if Claude Code still has the session, it goes on
    /// in the list, stopped, so that it can be archived again.
    fn keep(&self, session: &Session) {
        if claude_has(&self.config.claude).is_ok_and(|keys| !keys.contains(&session.key)) {
            return;
        }
        let mut state = self.lock();
        state.archive.kept.retain(|k| k.session.key != session.key);
        state.archive.kept.push(KeptSession::new(session, now_ms()));
        state.archive.save_or_log();
        refresh(&mut state);
    }

    /// Forgets the kept sessions that Claude Code no longer has (removed from
    /// a terminal). Costs nothing when there are none.
    pub fn check_kept(&self) {
        if self.lock().archive.kept.is_empty() {
            return;
        }
        let Ok(keys) = claude_has(&self.config.claude) else {
            return;
        };
        let now = now_ms();
        let mut state = self.lock();
        let before = state.archive.kept.len();
        state
            .archive
            .kept
            .retain(|k| keys.contains(&k.session.key) || now - k.kept_ms < ARCHIVE_GRACE_MS);
        if state.archive.kept.len() != before {
            state.archive.save_or_log();
            refresh(&mut state);
        }
    }

    pub(super) fn restore(&self, key: &str) -> Result<(), Failure> {
        let failed = |error: String| ("restore_failed", error);
        let archived = self
            .lock()
            .archive
            .list
            .iter()
            .find(|a| a.key == key)
            .cloned()
            .ok_or(("unknown_session", "la sesión no está archivada".to_string()))?;
        match archived.agent {
            AgentCli::Codex => {
                let path = codex_socket_path(&self.config.codex).map_err(|e| ("codex", e))?;
                CodexClient::connect(&path)
                    .and_then(|mut client| client.unarchive(&archived.cli_id))
                    .map_err(failed)?;
            }
            AgentCli::ClaudeCode => {
                let id = key.strip_prefix("cl:").unwrap_or(key);
                // Its worktree may be gone with it.
                let cwd = [&archived.cwd, &archived.project_root]
                    .into_iter()
                    .find(|cwd| Path::new(cwd).is_dir())
                    .ok_or_else(|| failed("su carpeta ya no existe".into()))?;
                let args = ["--bg", "--resume", id].map(String::from);
                let output = run_once(&self.config.claude, &args, cwd, LIMIT)
                    .map_err(|(_, e)| failed(e.replace("no lanzó la sesión", "no la recuperó")))?;
                // It was running after all, and Claude Code made a copy.
                if let Some(copy) = parse_backgrounded_id(&output)
                    && copy != archived.cli_id
                {
                    return Err(failed(format!(
                        "Claude Code abrió una copia de la sesión ({copy})"
                    )));
                }
            }
        }
        let mut state = self.lock();
        state.archive.list.retain(|a| a.key != key);
        state.archive.save_or_log();
        refresh(&mut state);
        Ok(())
    }
}

fn refresh(state: &mut State) {
    rebuild(state);
    broadcast_snapshot(state, false);
}

/// The keys of every session Claude Code has, also the stopped ones.
fn claude_has(program: &str) -> Result<Vec<String>, String> {
    let output = run_with_timeout(
        std::process::Command::new(program).args(["agents", "--json", "--all"]),
        Duration::from_secs(15),
    )?;
    Ok(parse_claude_agents(&output)?
        .into_iter()
        .map(|s| s.key)
        .collect())
}

/// `claude rm <id>` stops the session and takes it out of the list, with the
/// worktree Claude Code made for it. It keeps both, with the session already
/// stopped, when that worktree has work that would be lost.
fn claude_rm(program: &str, id: &str) -> Result<(), Failure> {
    // Not in the folder it may delete.
    let home = std::env::temp_dir();
    run_once(
        program,
        &["rm".into(), id.into()],
        &home.to_string_lossy(),
        LIMIT,
    )
    .map(|_| ())
    .map_err(|(_, said)| {
        (
            "archive_failed",
            refusal(id, said.trim_start_matches("el CLI no lanzó la sesión: ")),
        )
    })
}

/// Why `claude rm` said no, in one line.
fn refusal(id: &str, output: &str) -> String {
    let lower = output.to_lowercase();
    if lower.contains("uncommitted") {
        return "queda detenida, pero no archivada: su worktree tiene cambios sin commit".into();
    }
    if lower.contains("unpushed") {
        return "queda detenida, pero no archivada: su worktree tiene commits sin subir".into();
    }
    let said: Vec<&str> = output.split_whitespace().take(40).collect();
    if said.is_empty() {
        format!("claude rm {id} falló sin decir por qué")
    } else {
        said.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::refusal;

    #[test]
    fn a_refusal_says_what_would_be_lost() {
        let kept = "kept a1 — its worktree is still at “/p/w”\n  The worktree has uncommitted changes. Deleting it would lose them.";
        assert!(refusal("a1", kept).contains("sin commit"));
        assert_eq!(refusal("a1", "No job\n found"), "No job found");
        assert!(refusal("a1", "").contains("claude rm a1"));
    }
}
