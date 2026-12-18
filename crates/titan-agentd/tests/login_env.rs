//! The daemon adopts the user's login shell environment when the interface
//! asks for it (`TITAN_AGENTD_LOGIN_ENV=1`), so what it launches finds the
//! tools the shell sets up. A fake shell (a script) plays the user's shell: it
//! is the only one that puts the fake `claude` on the `PATH`.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const AGENTS: &str = r#"[
  {"id":"ab12cd34","pid":1,"cwd":"/tmp","kind":"background","startedAt":1700000000000,
   "sessionId":"ab12cd34-0000-4000-8000-000000000001","name":"prueba: kite","status":"busy"}
]"#;

const FAKE_CLAUDE: &str = r#"#!/bin/sh
case "$1" in
  agents) cat "$FAKE_DIR/agents.json" ;;
  attach)
    printf 'attached to %s from_shell=%s flag=%s\r\n' "$2" "$FROM_SHELL" "$TITAN_AGENTD_LOGIN_ENV"
    while IFS= read -r line; do :; done ;;
esac
"#;

/// The user's shell: prints a greeting, as startup files do, and runs the
/// command with the environment its startup files would set up.
fn fake_shell(tools: &Path) -> String {
    format!(
        r#"#!/bin/sh
[ "$1 $2 $3" = "-l -i -c" ] || exit 9
echo "Welcome to the shell"
export PATH="{tools}:$PATH" FROM_SHELL=yes TITAN_AGENTD_SOCKET=/not/this.sock
exec /bin/sh -c "$4"
"#,
        tools = tools.display()
    )
}

fn write_script(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Fixture {
    dir: PathBuf,
    socket: PathBuf,
    daemon: Child,
}

impl Fixture {
    fn start(name: &str, flag: Option<&str>) -> Fixture {
        let dir = std::env::temp_dir().join(format!(
            "titan-agentd-login-env-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let tools = dir.join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::write(dir.join("agents.json"), AGENTS).unwrap();
        write_script(&tools.join("claude"), FAKE_CLAUDE);
        let shell = dir.join("shell");
        write_script(&shell, &fake_shell(&tools));
        let socket = dir.join("run").join("agentd.sock");
        let mut command = Command::new(env!("CARGO_BIN_EXE_titan-agentd"));
        command
            .env_remove("TITAN_AGENTD_LOGIN_ENV")
            .env("SHELL", &shell)
            .env("PATH", "/usr/bin:/bin")
            .env("TITAN_AGENTD_SOCKET", &socket)
            // A bare name: only the shell's PATH has it.
            .env("TITAN_AGENTD_CLAUDE", "claude")
            .env("TITAN_AGENTD_CODEX", dir.join("no-codex"))
            .env("TITAN_AGENTD_POLL_MS", "200")
            .env("HOME", &dir)
            .env_remove("XDG_CONFIG_HOME")
            .env("FAKE_DIR", &dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(flag) = flag {
            command.env("TITAN_AGENTD_LOGIN_ENV", flag);
        }
        let daemon = command.spawn().unwrap();
        let start = Instant::now();
        while !socket.exists() {
            assert!(start.elapsed() < Duration::from_secs(10), "no socket");
            std::thread::sleep(Duration::from_millis(20));
        }
        Fixture {
            dir,
            socket,
            daemon,
        }
    }

    fn connect(&self) -> Connection {
        let stream = UnixStream::connect(&self.socket).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let mut connection = Connection {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
        };
        connection
            .send(json!({"id": 1, "method": "hello", "params": {"protocol": 1, "client": "test"}}));
        connection.until(|m| m["id"] == 1);
        connection.send(json!({"id": 2, "method": "subscribe"}));
        connection
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Connection {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
}

impl Connection {
    fn send(&mut self, message: Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).unwrap();
    }

    fn until(&mut self, mut matches: impl FnMut(&Value) -> bool) -> Value {
        loop {
            let mut line = String::new();
            self.reader.read_line(&mut line).unwrap();
            assert!(!line.is_empty(), "the daemon closed the connection");
            let message: Value = serde_json::from_str(&line).unwrap();
            if matches(&message) {
                return message;
            }
        }
    }

    fn claude_source_ok(&mut self) -> bool {
        let sessions = self.until(|m| m["event"] == "sessions");
        sessions["params"]["sources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["agent"] == "claude_code")
            .unwrap()["ok"]
            == true
    }
}

#[test]
fn launched_processes_get_the_login_shell_environment() {
    let fixture = Fixture::start("adopted", Some("1"));
    let mut c = fixture.connect();
    // `claude` is found only through the shell's PATH.
    c.until(|m| {
        m["event"] == "sessions"
            && m["params"]["sessions"]
                .as_array()
                .is_some_and(|s| s.len() == 1)
    });
    // A terminal gets the shell's variables, and the daemon kept its own
    // socket although the shell had another one.
    c.send(json!({"id": 3, "method": "attach", "params": {
        "session": "cl:ab12cd34-0000-4000-8000-000000000001", "cols": 80, "rows": 24}}));
    let attached = c.until(|m| m["id"] == 3);
    let terminal = attached["result"]["terminal"].as_str().unwrap().to_string();
    let mut seen = String::new();
    while !seen.contains("flag=adopted") {
        let message = c.until(|m| m["event"] == "output");
        if message["params"]["terminal"] == terminal.as_str() {
            let data = message["params"]["data"].as_str().unwrap();
            let bytes = titan_agent_core::protocol::decode_bytes(data).unwrap();
            seen.push_str(&String::from_utf8_lossy(&bytes));
        }
    }
    assert!(seen.contains("from_shell=yes"), "{seen:?}");
}

#[test]
fn without_the_flag_the_environment_is_left_alone() {
    let fixture = Fixture::start("left-alone", None);
    let mut c = fixture.connect();
    assert!(!c.claude_source_ok(), "claude is not on the daemon's PATH");
}
