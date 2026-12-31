//! Archiving a session and bringing it back with the official way of each
//! CLI (docs/Decisiones/ADR-0021): `claude rm` and `claude --bg --resume`;
//! `thread/archive` and `thread/unarchive` of Codex's app-server. Checked
//! with Claude Code 2.1.348 and Codex 0.178.
//!
//! Claude Code has no list of the sessions taken out of its own, so the
//! daemon keeps one, `archived.json`, for both CLIs. A session that `claude
//! rm` stopped and refused to remove stays in Claude Code's own list as
//! stopped, and so in the history (ADR-0025).

use std::path::{Path, PathBuf};
use std::time::Duration;

use titan_agent_core::archive::{
    ARCHIVE_FILE, Archive, ArchivedSession, parse_archive, render_archive, settle_archive,
};
use titan_agent_core::launch::parse_backgrounded_id;
use titan_agent_core::session::{AgentCli, Session, SessionKind, SessionState};

use super::{Hub, State, broadcast_snapshot, launch::run_once, now_ms, rebuild};
use crate::codex::{CodexClient, socket_path as codex_socket_path};

type Failure = (&'static str, String);

/// How long `claude rm` and `claude --bg --resume` may take.
const LIMIT: Duration = Duration::from_secs(45);

/// `archived.json` in the settings folder.
pub(super) struct ArchiveStore {
    path: Option<PathBuf>,
    list: Vec<ArchivedSession>,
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
            unreadable,
        }
    }

    /// Newest first.
    pub(super) fn list(&self) -> Vec<ArchivedSession> {
        self.list.iter().rev().cloned().collect()
    }

    /// Takes the archived sessions out of what the CLIs list.
    pub(super) fn settle(&mut self, sessions: &mut Vec<Session>) {
        if settle_archive(&mut self.list, sessions, now_ms()) {
            self.save_or_log();
        }
    }

    pub(super) fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub(super) fn get(&self, key: &str) -> Option<&ArchivedSession> {
        self.list.iter().find(|a| a.key == key)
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
            // Active, or in the history (ADR-0025).
            state
                .sessions
                .iter()
                .find(|s| s.key == key)
                .cloned()
                .or_else(|| super::history::past_session(&state, key))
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
            // Refused, it stays stopped: the history shows it.
            AgentCli::ClaudeCode => claude_rm(&self.config.claude, &session.cli_id)?,
        }
        let mut state = self.lock();
        // Its terminal has nothing to show any more.
        for terminal in state.terminals.values_mut() {
            if terminal.session == key {
                let _ = terminal.killer.kill();
            }
        }
        super::history::forget_past(&mut state, key);
        state.archive.list.retain(|a| a.key != key);
        let archived = ArchivedSession::new(&session, now_ms());
        state.archive.list.push(archived);
        state.archive.save_or_log();
        refresh(&mut state);
        Ok(())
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
                claude_resume(
                    &self.config.claude,
                    id,
                    &archived.cli_id,
                    &[&archived.cwd, &archived.project_root],
                )
                .map_err(failed)?;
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

/// `claude --bg --resume <id>` in the first of `folders` that exists (its
/// worktree may be gone): the session goes on, with its id, without a turn.
/// `short_id` is the one `claude --bg` prints for it.
pub(super) fn claude_resume(
    program: &str,
    id: &str,
    short_id: &str,
    folders: &[&str],
) -> Result<(), String> {
    let cwd = folders
        .iter()
        .find(|cwd| Path::new(cwd).is_dir())
        .ok_or_else(|| "su carpeta ya no existe".to_string())?;
    let args = ["--bg", "--resume", id].map(String::from);
    let output = run_once(program, &args, cwd, LIMIT)
        .map_err(|(_, e)| e.replace("no lanzó la sesión", "no la recuperó"))?;
    // It was running after all, and Claude Code made a copy.
    match parse_backgrounded_id(&output) {
        Some(copy) if copy != short_id => {
            Err(format!("Claude Code abrió una copia de la sesión ({copy})"))
        }
        _ => Ok(()),
    }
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
