//! Renaming a session with the official way of each CLI: `/rename` of
//! Claude Code, typed in a `claude attach` when its process runs or given to
//! the session as it is woken, and `thread/name/set` of Codex's app-server.
//! Checked with Claude Code 2.1.348: `/rename` is a local command, so the
//! model is not asked anything, and it works while a turn runs.

use titan_agent_core::session::{AgentCli, Session, SessionKind};

use super::Hub;
use crate::codex::{CodexClient, socket_path as codex_socket_path};

type Failure = (&'static str, String);

impl Hub {
    pub(super) fn rename(&self, key: &str, name: &str) -> Result<(), Failure> {
        let name = clean_name(name).ok_or(("bad_name", "el nombre está vacío".to_string()))?;
        let session = self
            .lock()
            .sessions
            .iter()
            .find(|s| s.key == key)
            .cloned()
            .ok_or(("unknown_session", "sesión desconocida".to_string()))?;
        match session.agent {
            AgentCli::Codex => {
                let path = codex_socket_path(&self.config.codex).map_err(|e| ("codex", e))?;
                CodexClient::connect(&path)
                    .and_then(|mut client| client.rename(&session.cli_id, &name))
                    .map_err(|e| ("rename_failed", e))
            }
            AgentCli::ClaudeCode => self.rename_claude(&session, &name),
        }
    }

    #[cfg(not(unix))]
    fn rename_claude(&self, _: &Session, _: &str) -> Result<(), Failure> {
        Err(("unsupported", "necesita una terminal Unix".into()))
    }

    #[cfg(unix)]
    fn rename_claude(&self, session: &Session, name: &str) -> Result<(), Failure> {
        use super::chat::claude_send::{self, Attached, DRAWN};
        use std::time::{Duration, Instant};

        /// How long the new name may take to be in the session list.
        const LIMIT: Duration = Duration::from_secs(15);

        if session.kind != SessionKind::Background {
            return Err((
                "unsupported",
                "es una sesión de otro terminal: usa /rename allí".into(),
            ));
        }
        let command = format!("/rename {name}");
        if session.pid.is_none() {
            let target = super::chat::claude::Target {
                id: session
                    .key
                    .strip_prefix("cl:")
                    .unwrap_or(&session.key)
                    .to_string(),
                short_id: session.cli_id.clone(),
                cwd: session.cwd.clone(),
            };
            return claude_send::wake(&self.config.claude, &target, &command);
        }
        // With a dialog open, the keys would answer it.
        if session.dialog {
            return Err((
                "busy",
                "Claude espera una respuesta: contéstala antes".into(),
            ));
        }
        let args = ["attach".to_string(), session.cli_id.clone()];
        let mut attached = Attached::start(&self.config.claude, &args, &session.cwd)?;
        let pause = |attached: &mut Attached, wait: Duration| {
            let start = Instant::now();
            while start.elapsed() < wait && !attached.ended() {
                std::thread::sleep(Duration::from_millis(50));
            }
        };
        pause(&mut attached, DRAWN);
        // Ctrl+U takes away a draft left there, which would be sent with the
        // command (Ctrl+Y brings it back in the terminal).
        attached.key(b"\x15");
        pause(&mut attached, Duration::from_millis(100));
        attached.key(command.as_bytes());
        // On its own, or the terminal takes it all as a paste.
        pause(&mut attached, Duration::from_millis(400));
        attached.key(b"\r");
        let start = Instant::now();
        // As the session list shows it.
        let listed = titan_agent_core::launch::name_start(name);
        let mut done = false;
        while start.elapsed() < LIMIT && !done {
            std::thread::sleep(Duration::from_millis(100));
            done = self
                .lock()
                .sessions
                .iter()
                .any(|s| s.key == session.key && s.name == listed);
        }
        attached.leave();
        if done {
            Ok(())
        } else {
            Err((
                "rename_failed",
                "Claude Code no confirmó el nombre nuevo: mira el terminal".into(),
            ))
        }
    }
}

/// A name in one line, without control characters, of 80 characters at most;
/// `None` when nothing is left.
fn clean_name(name: &str) -> Option<String> {
    let line: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words: Vec<&str> = line.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(80).collect();
    let name = name.trim_end().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::clean_name;

    #[test]
    fn a_name_is_one_line_without_control_characters() {
        assert_eq!(
            clean_name("  Dos \n palabras\x1b ").unwrap(),
            "Dos palabras"
        );
        assert_eq!(clean_name(" \n\t"), None);
        assert_eq!(clean_name(&"ñ".repeat(90)).unwrap().chars().count(), 80);
    }
}
