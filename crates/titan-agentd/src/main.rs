//! titan-agentd: headless daemon of titan-agent (ADR-0004).
//!
//! Discovers Claude Code and Codex sessions, keeps the terminals attached to
//! them alive and serves the local protocol of ADR-0007 on a Unix socket.

mod claude;
mod codex;
mod git;
mod hook;
mod hub;
mod login_env;
mod projects;
mod teams;
mod update;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use hub::{Config, Hub};

/// Codex quota is read at most this often.
const QUOTA_INTERVAL: Duration = Duration::from_secs(60);
use titan_agent_core::protocol::{socket_name, socket_path_named};
use titan_agent_core::session::AgentCli;

fn main() {
    let mut args = std::env::args().skip(1);
    let mut explicit_socket = std::env::var("TITAN_AGENTD_SOCKET").ok();
    let mut hook_mode = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            // Claude Code's hooks (ADR-0012 §3): `hook [--socket <ruta>]`.
            "hook" => hook_mode = true,
            "--version" | "-V" => {
                println!("titan-agentd {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            "--socket" => explicit_socket = args.next(),
            "--print-socket" => {
                println!("{}", resolve_socket(explicit_socket.as_deref()).display());
                return;
            }
            // The `--settings` of the Claude Code hooks for this socket.
            "--print-hook-settings" => {
                let socket = resolve_socket(explicit_socket.as_deref());
                match hook::command(&socket) {
                    Some(command) => println!(
                        "{}",
                        titan_agent_core::chat::claude::hooks::hook_settings(&command)
                    ),
                    None => std::process::exit(1),
                }
                return;
            }
            "--help" | "-h" => {
                println!(
                    "titan-agentd {}\n\nUso: titan-agentd [--socket <ruta>] [--print-socket] [--print-hook-settings] [--version]\n\
                     \x20      titan-agentd hook [--socket <ruta>]  (hooks de Claude Code)\n\n\
                     Variables: TITAN_AGENTD_SOCKET (ruta del socket), TITAN_AGENTD_POLL_MS\n\
                     (intervalo de sondeo), TITAN_AGENTD_CLAUDE y TITAN_AGENTD_CODEX (ejecutables),\n\
                     TITAN_AGENTD_LOGIN_ENV=1 (adoptar el entorno de la shell de login al arrancar).",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            other => {
                eprintln!("titan-agentd: argumento desconocido: {other}");
                std::process::exit(2);
            }
        }
    }

    let socket = resolve_socket(explicit_socket.as_deref());
    if hook_mode {
        std::process::exit(hook::run(&socket));
    }
    // Before anything else runs: on success this process is replaced.
    if let Some(error) = login_env::adopt() {
        eprintln!("titan-agentd: sin el entorno de la shell de login: {error}");
    }
    let config = Config {
        claude: std::env::var("TITAN_AGENTD_CLAUDE").unwrap_or_else(|_| "claude".into()),
        codex: std::env::var("TITAN_AGENTD_CODEX").unwrap_or_else(|_| "codex".into()),
        poll: Duration::from_millis(
            std::env::var("TITAN_AGENTD_POLL_MS")
                .ok()
                .and_then(|ms| ms.parse().ok())
                .unwrap_or(2000),
        ),
        home: std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from),
        // projects.json (ADR-0014) lives with the interface's defaults.json.
        config_dir: titan_agent_core::update::config_dir(
            std::env::var("TITAN_AGENT_CONFIG_DIR").ok().as_deref(),
            std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
            std::env::var("HOME").ok().as_deref(),
        ),
        hook_command: hook::command(&socket),
    };
    let hub = Hub::with_updater(config, update::Updater::from_env());
    spawn_claude_poller(Arc::clone(&hub));
    {
        let hub = Arc::clone(&hub);
        std::thread::spawn(move || update::Updater::run(hub));
    }
    spawn_codex_poller(Arc::clone(&hub));
    spawn_team_reader(Arc::clone(&hub));
    if let Err(error) = server::serve(&socket, hub) {
        eprintln!("titan-agentd: {error}");
        std::process::exit(1);
    }
}

fn resolve_socket(explicit: Option<&str>) -> PathBuf {
    let runtime = std::env::var("XDG_RUNTIME_DIR").ok();
    let temp = std::env::temp_dir();
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    // A debug build has its own socket, so it never takes the place of the
    // installed daemon (ADR-0011 §4).
    PathBuf::from(socket_path_named(
        explicit,
        runtime.as_deref(),
        &temp.to_string_lossy(),
        &user,
        socket_name(cfg!(debug_assertions)),
    ))
}

fn spawn_claude_poller(hub: Arc<Hub>) {
    std::thread::spawn(move || {
        let mut source =
            claude::ClaudeSource::new(hub.config.claude.clone(), hub.config.home.clone());
        let mut checked: Option<std::time::Instant> = None;
        loop {
            hub.set_source(AgentCli::ClaudeCode, source.sessions());
            if checked.is_none_or(|at| at.elapsed() >= hub::KEPT_CHECK) {
                checked = Some(std::time::Instant::now());
                hub.check_kept();
            }
            std::thread::sleep(hub.config.poll);
        }
    });
}

fn spawn_codex_poller(hub: Arc<Hub>) {
    std::thread::spawn(move || {
        loop {
            let connected = codex::socket_path(&hub.config.codex)
                .and_then(|path| codex::CodexClient::connect(&path));
            match connected {
                Ok(mut client) => {
                    let mut quota_read: Option<Instant> = None;
                    loop {
                        match client.sessions() {
                            Ok(sessions) => hub.set_source(AgentCli::Codex, Ok(sessions)),
                            Err(error) => {
                                hub.set_source(AgentCli::Codex, Err(error));
                                break;
                            }
                        }
                        if quota_read.is_none_or(|at| at.elapsed() >= QUOTA_INTERVAL) {
                            quota_read = Some(Instant::now());
                            hub.set_quotas(AgentCli::Codex, client.quotas().unwrap_or_default());
                        }
                        std::thread::sleep(hub.config.poll);
                    }
                }
                Err(error) => hub.set_source(AgentCli::Codex, Err(error)),
            }
            // Without the shared daemon there is no fresh quota to show.
            hub.set_quotas(AgentCli::Codex, Vec::new());
            std::thread::sleep(hub.config.poll.max(Duration::from_secs(5)));
        }
    });
}

/// Follows the events of the team tool in the folders of known sessions.
fn spawn_team_reader(hub: Arc<Hub>) {
    std::thread::spawn(move || {
        loop {
            hub.refresh_teams();
            std::thread::sleep(hub.config.poll);
        }
    });
}

#[cfg(unix)]
mod server {
    use std::fs::{File, OpenOptions};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc::channel;

    use titan_agent_core::protocol::{ClientMessage, ServerMessage, decode_line, encode_line};

    use crate::hub::Hub;

    pub fn serve(socket: &Path, hub: Arc<Hub>) -> Result<(), String> {
        if let Some(dir) = socket.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|error| format!("no se pudo crear {}: {error}", dir.display()))?;
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
        // One daemon per socket: hold an exclusive lock for our whole life.
        let lock_path = socket.with_extension("sock.lock");
        let lock: File = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(|error| format!("no se pudo abrir {}: {error}", lock_path.display()))?;
        if lock.try_lock().is_err() {
            return Err(format!("ya hay un titan-agentd en {}", socket.display()));
        }
        // The launcher finds the daemon of a bad version by this pid.
        let pid_path = socket.with_file_name(titan_agent_core::protocol::PID_FILE);
        if let Err(error) = std::fs::write(&pid_path, std::process::id().to_string()) {
            eprintln!(
                "titan-agentd: no se pudo escribir {}: {error}",
                pid_path.display()
            );
        }
        let _ = std::fs::remove_file(socket);
        let listener = UnixListener::bind(socket)
            .map_err(|error| format!("no se pudo escuchar en {}: {error}", socket.display()))?;
        let _ = std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600));
        eprintln!(
            "titan-agentd {} escuchando en {}",
            env!("CARGO_PKG_VERSION"),
            socket.display()
        );

        let next_client = AtomicU64::new(1);
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let id = next_client.fetch_add(1, Ordering::Relaxed);
            let hub = Arc::clone(&hub);
            std::thread::spawn(move || client(id, stream, hub));
        }
        drop(lock);
        Ok(())
    }

    fn client(id: u64, stream: UnixStream, hub: Arc<Hub>) {
        let Ok(mut writer) = stream.try_clone() else {
            return;
        };
        let (tx, rx) = channel::<String>();
        hub.add_client(id, tx.clone());
        std::thread::spawn(move || {
            for line in rx {
                if writer.write_all(line.as_bytes()).is_err() {
                    break;
                }
            }
            let _ = writer.shutdown(std::net::Shutdown::Both);
        });
        let mut hello_done = false;
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            match decode_line::<ClientMessage>(&line) {
                Ok(message) => hub.handle(id, message, &mut hello_done),
                Err(error) => {
                    // Answer malformed requests with their id when it can be
                    // recovered, and with a null id otherwise.
                    let request_id = serde_json::from_str::<serde_json::Value>(&line)
                        .ok()
                        .and_then(|v| v.get("id").and_then(serde_json::Value::as_u64));
                    let answer = match request_id {
                        Some(request_id) => {
                            ServerMessage::error(request_id, "bad_request", error.to_string())
                        }
                        None => ServerMessage::bad_line(error.to_string()),
                    };
                    if let Some(text) = crate::hub::requests::describe_answer(&answer) {
                        crate::hub::requests::log(id, &text);
                    }
                    let _ = tx.send(encode_line(&answer));
                }
            }
        }
        hub.remove_client(id);
    }
}

#[cfg(not(unix))]
mod server {
    use std::path::Path;
    use std::sync::Arc;

    use crate::hub::Hub;

    pub fn serve(_socket: &Path, _hub: Arc<Hub>) -> Result<(), String> {
        Err("el socket local de Windows (named pipe) aún no está implementado".into())
    }
}
