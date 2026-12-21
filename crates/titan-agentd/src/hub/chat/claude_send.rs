//! The official Claude Code commands behind a chat's messages (docs/
//! Decisiones/ADR-0012 §3 and ADR-0018), checked with 2.1.348: a live
//! session is reached by attaching to it in a PTY of the daemon, and one
//! without a process is woken in the background.

use std::path::Path;
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use titan_agent_core::launch::parse_backgrounded_id;

use super::super::launch::run_once;
use super::Failure;
use super::claude::Target;

/// How long an attached terminal takes to be drawn and take keys.
pub(in crate::hub) const DRAWN: Duration = Duration::from_millis(1500);
/// How long `claude --bg --resume` may take to return.
const WAKE_LIMIT: Duration = Duration::from_secs(45);

/// `claude --bg --resume <id> -- "<text>"`: goes on with a session that has
/// no process, with its own id and saved options. (`--resume` alone would
/// tie it to the daemon's PTY.)
pub(in crate::hub) fn wake(program: &str, target: &Target, text: &str) -> Result<(), Failure> {
    let args = ["--bg", "--resume", &target.id, "--", text].map(String::from);
    let output =
        run_once(program, &args, &target.cwd, WAKE_LIMIT).map_err(|(_, e)| ("send_failed", e))?;
    match parse_backgrounded_id(&output) {
        // It was running after all, and Claude Code made a copy of it.
        Some(id) if id != target.short_id => Err((
            "send_failed",
            format!("Claude Code abrió una copia de la sesión ({id}) con el mensaje"),
        )),
        _ => Ok(()),
    }
}

/// A `claude` attached to a background session in a PTY of the daemon.
pub(in crate::hub) struct Attached {
    child: Box<dyn portable_pty::Child + Send + Sync>,
    /// Kept open while the child lives.
    _master: Box<dyn portable_pty::MasterPty + Send>,
    writer: Box<dyn std::io::Write + Send>,
}

impl Attached {
    pub(in crate::hub) fn start(
        program: &str,
        args: &[String],
        cwd: &str,
    ) -> Result<Attached, Failure> {
        spawn(program, args, Path::new(cwd)).map_err(|error| ("send_failed", error))
    }

    pub(in crate::hub) fn ended(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    pub(in crate::hub) fn key(&mut self, bytes: &[u8]) {
        let _ = self
            .writer
            .write_all(bytes)
            .and_then(|_| self.writer.flush());
    }

    /// Ctrl+Z detaches and exits with 0; the session goes on in the
    /// background. On its own thread, so that the chat goes on meanwhile,
    /// and more than once: a terminal that is not drawn yet misses it.
    pub(in crate::hub) fn leave(mut self) {
        std::thread::spawn(move || {
            for _ in 0..8 {
                self.key(b"\x1a");
                let pressed = Instant::now();
                while pressed.elapsed() < Duration::from_millis(500) {
                    if self.ended() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            let _ = self.child.kill();
            let _ = self.child.wait();
        });
    }
}

fn spawn(program: &str, args: &[String], cwd: &Path) -> Result<Attached, String> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 40,
            cols: 120,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;
    let mut command = CommandBuilder::new(program);
    command.args(args);
    command.cwd(cwd);
    command.env("TERM", "xterm-256color");
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|e| e.to_string())?;
    drop(pair.slave);
    // Its output is read and dropped, so it never blocks on a full PTY.
    if let Ok(mut reader) = pair.master.try_clone_reader() {
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while matches!(std::io::Read::read(&mut reader, &mut buffer), Ok(n) if n > 0) {}
        });
    }
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    Ok(Attached {
        child,
        _master: pair.master,
        writer,
    })
}
