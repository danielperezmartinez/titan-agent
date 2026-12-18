//! `titan-agentd hook`: the command of titan-agent's Claude Code hooks
//! (docs/Decisiones/ADR-0012 §3). Reads the hook's input from stdin, asks
//! the daemon (request `hook`) and prints what the user answered in the
//! chat. Claude Code shows its own dialog meanwhile (ADR-0020). With no
//! answer (it was given in the terminal, the daemon is not running, anything
//! fails) it prints nothing and ends with 0. It never decides alone.

use std::io::Read;
use std::path::Path;

use serde_json::Value;

/// Runs the hook and returns its exit code (always 0).
pub fn run(socket: &Path) -> i32 {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return 0;
    }
    let Ok(input) = serde_json::from_str::<Value>(&input) else {
        return 0;
    };
    if let Some(output) = ask(socket, input) {
        println!("{output}");
    }
    0
}

/// How long a daemon that went away (an update restarts it) is waited for.
#[cfg(unix)]
const BACK: std::time::Duration = std::time::Duration::from_secs(60);

#[cfg(unix)]
fn ask(socket: &Path, input: Value) -> Option<Value> {
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    let mut stream = UnixStream::connect(socket).ok()?;
    loop {
        if let Some(answer) = ask_once(stream, &input) {
            return answer;
        }
        // The daemon ended without answering: asked again when it is back.
        let left = Instant::now();
        stream = loop {
            std::thread::sleep(Duration::from_millis(500));
            match UnixStream::connect(socket) {
                Ok(stream) => break stream,
                Err(_) if left.elapsed() < BACK => {}
                Err(_) => return None,
            }
        };
    }
}

/// `None`: the connection ended before the answer.
#[cfg(unix)]
fn ask_once(stream: std::os::unix::net::UnixStream, input: &Value) -> Option<Option<Value>> {
    use std::io::{BufRead, BufReader, Write};

    use crate::hub::HOOK_CLIENT;
    use serde_json::json;

    let mut writer = stream.try_clone().ok()?;
    let protocol = titan_agent_core::protocol::PROTOCOL_VERSION;
    let hello = json!({"id": 1, "method": "hello",
        "params": {"protocol": protocol, "client": HOOK_CLIENT}});
    let hook = json!({"id": 2, "method": "hook", "params": {"input": input}});
    writer
        .write_all(format!("{hello}\n{hook}\n").as_bytes())
        .ok()?;
    for line in BufReader::new(stream).lines() {
        let Ok(message) = serde_json::from_str::<Value>(&line.ok()?) else {
            return Some(None);
        };
        match message.get("id").and_then(Value::as_u64) {
            Some(1) if message.get("error").is_some() => return Some(None),
            Some(2) => {
                return Some(
                    message
                        .pointer("/result/output")
                        .filter(|o| !o.is_null())
                        .cloned(),
                );
            }
            _ => {}
        }
    }
    None
}

#[cfg(not(unix))]
fn ask(_socket: &Path, _input: Value) -> Option<Value> {
    None
}

/// The hook command for the `--settings` of a session and for the user's
/// settings (ADR-0024): this executable, `hook` and the daemon's socket,
/// quoted for the shell. An installed app names its `current` link
/// instead: the canary keeps only its newest builds (ADR-0015 §3), an
/// update leaves the stable app's old version behind, and a session (or the
/// user's settings) outlives many of them.
pub fn command(socket: &Path) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let name = exe.file_name()?.to_owned();
    let exe = match titan_agent_core::update::canary::canary_root(&exe) {
        Some((root, _)) if titan_agent_core::channel::CHANNEL.is_canary() => {
            root.join("current/bin").join(&name)
        }
        _ => match titan_agent_core::update::install_root(&exe) {
            Some((root, _)) if !titan_agent_core::channel::CHANNEL.is_canary() => {
                root.join("current/bin").join(&name)
            }
            _ => exe,
        },
    };
    let quote = titan_agent_core::launch::shell_quote;
    Some(format!(
        "{} hook --socket {}",
        quote(exe.to_str()?),
        quote(socket.to_str()?)
    ))
}
