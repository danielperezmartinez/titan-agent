//! The user's login shell environment.
//!
//! The interface is usually opened from the desktop menu, so neither it nor
//! the daemon went through the user's shell: whatever the shell sets up
//! (mise, nvm, additions to `PATH`) is missing in every process the daemon
//! launches, and Claude Code's hooks that run `node` fail. When the interface
//! starts the daemon it sets [`FLAG`] to `1`; the daemon then reads the
//! environment of an interactive login shell once, at startup, and replaces
//! itself (`exec`) with the same arguments and that environment, so terminals,
//! `claude --bg`, the chat and every other child inherit it. If the shell
//! fails or takes too long, the daemon carries on with the environment it had.

use std::ffi::OsString;
use std::time::Duration;

/// `1`: read the login shell environment at startup (set by the interface).
/// `adopted`: already read; set by the daemon on itself so it does it once.
pub const FLAG: &str = "TITAN_AGENTD_LOGIN_ENV";

/// The longest a shell may take to report its environment.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Surrounds the environment in the shell's output, so whatever the user's
/// startup files print (greetings, warnings) is left out.
const MARKER: &str = "__TITAN_AGENTD_LOGIN_ENV_9c41__";

/// Variables that describe the shell process itself, not the user's setup.
const SKIPPED: &[&str] = &[
    "_",
    "PWD",
    "OLDPWD",
    "SHLVL",
    "TERM",
    "COLORTERM",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
];

/// Reads the login shell environment and replaces this process with one that
/// has it, if the interface asked for it ([`FLAG`] is `1`). Returns only when
/// nothing was asked or something failed, with the reason in the latter case.
#[cfg(unix)]
pub fn adopt() -> Option<String> {
    use std::os::unix::process::CommandExt;
    if std::env::var_os(FLAG).is_none_or(|value| value != "1") {
        return None;
    }
    let shell = match std::env::var_os("SHELL") {
        Some(shell) if !shell.is_empty() => shell,
        _ => return Some("SHELL no está definida".into()),
    };
    let shell_env = match capture(&shell, TIMEOUT) {
        Ok(env) => env,
        Err(error) => return Some(error),
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => return Some(format!("no se encuentra el ejecutable: {error}")),
    };
    let error = std::process::Command::new(&exe)
        .args(std::env::args_os().skip(1))
        .envs(shell_env)
        .env(FLAG, "adopted")
        .exec();
    Some(format!("no se pudo relanzar {}: {error}", exe.display()))
}

#[cfg(not(unix))]
pub fn adopt() -> Option<String> {
    None
}

/// Runs `shell` as an interactive login shell and returns the variables of its
/// environment that the daemon adopts ([`parse`]).
#[cfg(unix)]
fn capture(
    shell: &std::ffi::OsStr,
    timeout: Duration,
) -> Result<Vec<(OsString, OsString)>, String> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let script = format!("printf '%s' {MARKER}; env -0; printf '%s' {MARKER}");
    let mut child = Command::new(shell)
        .args(["-l", "-i", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // Its own group, so an interactive shell never takes a terminal's
        // foreground and the whole group can be killed on timeout.
        .process_group(0)
        .spawn()
        .map_err(|error| format!("no se pudo ejecutar {}: {error}", shell.display()))?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut output = Vec::new();
        let _ = stdout.read_to_end(&mut output);
        let _ = sender.send(output);
    });
    let start = Instant::now();
    let kill = |child: &mut std::process::Child| {
        // The negative pid is the whole group, also what the shell started.
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .status();
        let _ = child.kill();
        let _ = child.wait();
    };
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                kill(&mut child);
                return Err(format!(
                    "{} no respondió en {} s",
                    shell.display(),
                    timeout.as_secs()
                ));
            }
            Err(error) => {
                kill(&mut child);
                return Err(format!("{}: {error}", shell.display()));
            }
        }
    }
    // Something the shell left running may keep its output open: wait only
    // for what remains of the timeout.
    let remaining = timeout
        .saturating_sub(start.elapsed())
        .max(Duration::from_millis(100));
    let output = receiver
        .recv_timeout(remaining)
        .map_err(|_| format!("{} dejó su salida abierta", shell.display()))?;
    parse(&output).ok_or_else(|| format!("{} no informó de su entorno", shell.display()))
}

/// Takes the `KEY=VALUE` entries, separated by NUL, between the first and the
/// last [`MARKER`] of `output`, leaving out [`SKIPPED`], the daemon's own
/// `TITAN_AGENT*` settings (they come from whoever started it) and malformed
/// entries. `None` if the markers are missing or no variable is left.
pub fn parse(output: &[u8]) -> Option<Vec<(OsString, OsString)>> {
    let marker = MARKER.as_bytes();
    let start = find(output, marker)? + marker.len();
    let end = rfind(output, marker)?;
    if end < start {
        return None;
    }
    let env: Vec<(OsString, OsString)> = output[start..end]
        .split(|byte| *byte == 0)
        .filter_map(|entry| {
            let entry = std::str::from_utf8(entry).ok()?;
            let (key, value) = entry.split_once('=')?;
            let keep =
                !key.is_empty() && !SKIPPED.contains(&key) && !key.starts_with("TITAN_AGENT");
            keep.then(|| (key.into(), value.into()))
        })
        .collect();
    (!env.is_empty()).then_some(env)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn rfind(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(entries: &[&str]) -> Vec<u8> {
        let mut out = b"Welcome to fish\n".to_vec();
        out.extend_from_slice(MARKER.as_bytes());
        for entry in entries {
            out.extend_from_slice(entry.as_bytes());
            out.push(0);
        }
        out.extend_from_slice(MARKER.as_bytes());
        out.extend_from_slice(b"bye\n");
        out
    }

    fn keys(env: &[(OsString, OsString)]) -> Vec<&str> {
        env.iter().map(|(key, _)| key.to_str().unwrap()).collect()
    }

    #[test]
    fn parse_keeps_variables_between_the_markers() {
        let env = parse(&output(&[
            "PATH=/srv/someone/.local/share/mise/shims:/usr/bin",
            "EDITOR=vim",
            "WITH_EQUALS=a=b",
        ]))
        .unwrap();
        assert_eq!(keys(&env), ["PATH", "EDITOR", "WITH_EQUALS"]);
        assert_eq!(env[0].1, "/srv/someone/.local/share/mise/shims:/usr/bin");
        assert_eq!(env[2].1, "a=b");
    }

    #[test]
    fn parse_leaves_out_shell_and_daemon_variables() {
        let env = parse(&output(&[
            "PWD=/tmp",
            "SHLVL=2",
            "_=/usr/bin/env",
            "TERM=dumb",
            "TITAN_AGENTD_SOCKET=/elsewhere.sock",
            "TITAN_AGENT_CONFIG_DIR=/elsewhere",
            "=broken",
            "no-equals",
            "HOME=/srv/someone",
        ]))
        .unwrap();
        assert_eq!(keys(&env), ["HOME"]);
    }

    #[test]
    fn parse_needs_both_markers_and_a_variable() {
        assert!(parse(b"PATH=/usr/bin\0").is_none());
        let mut half = MARKER.as_bytes().to_vec();
        half.extend_from_slice(b"PATH=/usr/bin\0");
        assert!(parse(&half).is_none());
        assert!(parse(&output(&[])).is_none());
    }

    #[cfg(unix)]
    fn fake_shell(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
        let source = dir.join("shell.src");
        std::fs::write(&source, format!("#!/bin/sh\n{body}\n")).unwrap();
        // Another process writes the executable: if this one held it open for
        // writing, a fork from a parallel test would inherit the descriptor
        // and running the script would fail with "Text file busy".
        let path = dir.join("shell");
        let status = std::process::Command::new("install")
            .args(["-m", "755"])
            .args([&source, &path])
            .status()
            .unwrap();
        assert!(status.success());
        path
    }

    #[cfg(unix)]
    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "titan-agentd-login-env-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(unix)]
    #[test]
    fn capture_runs_the_script_in_a_login_shell() {
        let dir = temp_dir("ok");
        // Checks the flags, prints a greeting and runs the script with an
        // environment of its own, as a shell's startup files would.
        let shell = fake_shell(
            &dir,
            r#"[ "$1 $2 $3" = "-l -i -c" ] || exit 9
echo "Welcome"
exec env -i PATH=/opt/tools/bin:/usr/bin:/bin FROM_RC=yes /bin/sh -c "$4""#,
        );
        let env = capture(shell.as_os_str(), Duration::from_secs(5)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(env.contains(&("FROM_RC".into(), "yes".into())));
        assert!(env.contains(&("PATH".into(), "/opt/tools/bin:/usr/bin:/bin".into())));
    }

    #[cfg(unix)]
    #[test]
    fn capture_gives_up_on_a_shell_that_hangs() {
        let dir = temp_dir("hang");
        let shell = fake_shell(&dir, "sleep 30");
        let start = std::time::Instant::now();
        let error = capture(shell.as_os_str(), Duration::from_millis(300)).unwrap_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(error.contains("no respondió"), "{error}");
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn capture_fails_when_the_shell_reports_nothing() {
        let dir = temp_dir("silent");
        let shell = fake_shell(&dir, "echo hello");
        let error = capture(shell.as_os_str(), Duration::from_secs(5)).unwrap_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(error.contains("no informó"), "{error}");
    }
}
