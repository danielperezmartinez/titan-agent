//! Shared state of the daemon: known sessions, connected clients and the
//! terminals it keeps alive.
//!
//! Launches live in `hub/launch.rs`, terminals in `hub/terminals.rs` and the
//! reading of Codex threads by key in `hub/threads.rs`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use portable_pty::{ChildKiller, MasterPty};
use titan_agent_core::discovery::link_sessions;
use titan_agent_core::facts::ContextUse;
use titan_agent_core::launch::LaunchSpec;
use titan_agent_core::protocol::{
    ClientMessage, Event, HelloResult, LaunchRef, PROTOCOL_VERSION, ProjectAddResult, Request,
    ServerMessage, SourceStatus, TeamTask, TerminalRef, encode_line,
};
use titan_agent_core::quota::Quota;

use crate::projects::ProjectStore;
use crate::teams::TeamScanner;
use titan_agent_core::session::{AgentCli, Session, SessionState};

use crate::claude::run_with_timeout;
use crate::codex::{CodexClient, socket_path as codex_socket_path};

mod archive;
mod chat;
mod history;
mod hooks;
mod images;
mod inbox;
mod launch;
mod rename;
pub(crate) mod requests;
mod terminals;
mod threads;
mod update;

#[derive(Clone)]
pub struct Config {
    pub claude: String,
    pub codex: String,
    pub poll: Duration,
    pub home: Option<PathBuf>,
    /// Settings folder of titan-agent, for `projects.json`.
    pub config_dir: Option<PathBuf>,
    /// The command of the Claude Code hooks (`'<titan-agentd>' hook
    /// --socket '<socket>'`, ADR-0012 §3), if the daemon knows its path.
    pub hook_command: Option<String>,
}

/// The `client` of `hello` that `titan-agentd hook` sends.
pub const HOOK_CLIENT: &str = "titan-agentd hook";

pub struct Hub {
    pub config: Config,
    /// The updater (ADR-0011); inactive outside an install.
    pub updater: crate::update::Updater,
    state: Mutex<State>,
    /// Follows the team events. Never locked while waiting for `state`
    /// (the other order is used by [`Hub::set_source`]).
    teams: Mutex<TeamScanner>,
}

struct Client {
    tx: Sender<String>,
    subscribed: bool,
    /// Past `hello`: a window, for the safe condition of the updater.
    hello: bool,
}

struct Terminal {
    session: String,
    master: Box<dyn MasterPty + Send>,
    input: Sender<Vec<u8>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    history: VecDeque<u8>,
    viewers: HashSet<u64>,
    size: (u16, u16),
}

struct State {
    claude: Vec<Session>,
    codex: Vec<Session>,
    sources: [SourceStatus; 2],
    /// First time each session was seen in its current state.
    since: HashMap<String, (SessionState, i64)>,
    sessions: Vec<Session>,
    clients: HashMap<u64, Client>,
    terminals: HashMap<String, Terminal>,
    next_terminal: u64,
    last_snapshot: String,
    launches: Vec<Launched>,
    next_launch: u64,
    /// Every launch token seen, valid or not: a token is good for one click.
    used_tokens: HashSet<String>,
    /// Launches that succeeded recently, to refuse a repeat.
    recent: Vec<(Instant, LaunchSpec)>,
    /// Launched TUIs that ended before their launch was confirmed, as
    /// terminal id → (exit code, last output).
    ended_early: HashMap<String, (Option<u32>, String)>,
    /// Open team tasks, from [`crate::teams::TeamScanner`].
    teams: Vec<TeamTask>,
    /// Quotas reported by each CLI, by agent.
    quotas: HashMap<AgentCli, Vec<Quota>>,
    /// The imported projects (ADR-0014).
    projects: ProjectStore,
    /// Each source (Claude Code, Codex) has reported at least once.
    reported: [bool; 2],
    /// Open chats, by session key (ADR-0012).
    chats: HashMap<String, chat::ChatEntry>,
    /// What Claude Code asks the user, oldest first (ADR-0020).
    hooks: Vec<hooks::Waiting>,
    /// What the `requests` event lists (the narrow window's inbox).
    inbox: inbox::Inbox,
    next_hook: u64,
    /// Sessions archived from here (ADR-0021).
    archive: archive::ArchiveStore,
    /// Sessions that are no longer active (ADR-0025).
    past: history::Past,
    /// Context of the Codex threads whose chat was opened: Codex says it
    /// only to who resumes the thread.
    contexts: HashMap<String, ContextUse>,
}

/// A session launched by this daemon (ADR-0016).
struct Launched {
    /// Provisional key, `launch:<n>`.
    key: String,
    spec: LaunchSpec,
    at_ms: i64,
    at: Instant,
    /// The CLI is still being run (`claude --bg` has not returned).
    running: bool,
    /// Id printed by `claude --bg`.
    cli_id: Option<String>,
    /// Keys of the sessions known when it was launched.
    known: HashSet<String>,
    /// The real session, once discovered.
    session: Option<String>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

impl Hub {
    #[cfg(test)]
    pub fn new(config: Config) -> Arc<Hub> {
        Hub::with_updater(config, crate::update::Updater::inactive())
    }

    pub fn with_updater(config: Config, updater: crate::update::Updater) -> Arc<Hub> {
        let projects = ProjectStore::load(config.config_dir.as_deref());
        let archive = archive::ArchiveStore::load(config.config_dir.as_deref());
        Arc::new(Hub {
            config,
            updater,
            teams: Mutex::new(TeamScanner::default()),
            state: Mutex::new(State {
                claude: Vec::new(),
                codex: Vec::new(),
                sources: [
                    SourceStatus {
                        agent: AgentCli::ClaudeCode,
                        ok: false,
                        detail: Some("buscando sesiones".into()),
                    },
                    SourceStatus {
                        agent: AgentCli::Codex,
                        ok: false,
                        detail: Some("buscando sesiones".into()),
                    },
                ],
                since: HashMap::new(),
                sessions: Vec::new(),
                clients: HashMap::new(),
                terminals: HashMap::new(),
                next_terminal: 1,
                last_snapshot: String::new(),
                launches: Vec::new(),
                next_launch: 1,
                used_tokens: HashSet::new(),
                recent: Vec::new(),
                ended_early: HashMap::new(),
                teams: Vec::new(),
                quotas: HashMap::new(),
                projects,
                reported: [false; 2],
                chats: HashMap::new(),
                hooks: Vec::new(),
                inbox: Default::default(),
                next_hook: 0,
                archive,
                past: history::Past::default(),
                contexts: HashMap::new(),
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// Stores what a discovery source found and tells the clients if the
    /// snapshot changed.
    pub fn set_source(self: &Arc<Self>, agent: AgentCli, found: Result<Vec<Session>, String>) {
        self.set_source_inner(agent, found);
        // A working session that stopped may let a ready version apply.
        self.updater.changed(self);
    }

    fn set_source_inner(&self, agent: AgentCli, mut found: Result<Vec<Session>, String>) {
        for session in found.iter_mut().flatten() {
            session.facts.branch = crate::git::branch(&session.cwd);
        }
        let mut state = self.lock();
        let index = match agent {
            AgentCli::ClaudeCode => 0,
            AgentCli::Codex => 1,
        };
        match found {
            Ok(sessions) => {
                state.sources[index] = SourceStatus {
                    agent,
                    ok: true,
                    detail: None,
                };
                match agent {
                    AgentCli::ClaudeCode => {
                        state.claude = sessions;
                        hooks::settle(&mut state);
                    }
                    AgentCli::Codex => state.codex = sessions,
                }
            }
            Err(detail) => {
                state.sources[index] = SourceStatus {
                    agent,
                    ok: false,
                    detail: Some(detail),
                };
                // Keep the last good list of a source that fails once, but
                // drop it when the source is gone (no daemon, no CLI).
                match agent {
                    AgentCli::ClaudeCode => state.claude.clear(),
                    AgentCli::Codex => state.codex.clear(),
                }
            }
        }
        rebuild(&mut state);
        // First start without projects.json: once both sources have
        // spoken, the projects that have sessions are imported.
        state.reported[index] = true;
        if state.reported == [true; 2] {
            let sessions = state.sessions.clone();
            state.projects.first_discovery(&sessions, now_ms());
        }
        // The teams of the sessions just found go in the same snapshot.
        let folders = team_folders(&state);
        state.teams = self.scan_teams(&folders);
        broadcast_snapshot(&mut state, false);
    }

    fn scan_teams(&self, folders: &[String]) -> Vec<TeamTask> {
        self.teams
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .scan(folders, now_ms())
    }

    /// Reads new team events; called on every poll.
    pub fn refresh_teams(&self) {
        let folders = team_folders(&self.lock());
        let teams = self.scan_teams(&folders);
        let mut state = self.lock();
        if state.teams != teams {
            state.teams = teams;
            broadcast_snapshot(&mut state, false);
        }
    }

    /// What the context of a Codex thread holds now.
    pub fn set_context(&self, key: &str, context: ContextUse) {
        let mut state = self.lock();
        if state.contexts.insert(key.to_string(), context) != Some(context) {
            rebuild(&mut state);
            broadcast_snapshot(&mut state, false);
        }
    }

    /// Replaces the quotas of one CLI (empty when it cannot be read).
    pub fn set_quotas(&self, agent: AgentCli, quotas: Vec<Quota>) {
        let mut state = self.lock();
        if state.quotas.get(&agent) != Some(&quotas) {
            state.quotas.insert(agent, quotas);
            broadcast_snapshot(&mut state, false);
        }
    }

    pub fn add_client(&self, id: u64, tx: Sender<String>) {
        self.lock().clients.insert(
            id,
            Client {
                tx,
                subscribed: false,
                hello: false,
            },
        );
    }

    pub fn remove_client(self: &Arc<Self>, id: u64) {
        self.chat_client_gone(id);
        {
            let mut state = self.lock();
            state.clients.remove(&id);
            state.hooks.retain_mut(|w| w.forget(id));
            inbox::broadcast(&mut state);
            for terminal in state.terminals.values_mut() {
                terminal.viewers.remove(&id);
            }
        }
        // The last window closed: a ready version may apply now.
        self.updater.changed(self);
    }

    /// Handles one request line from a client.
    pub fn handle(self: &Arc<Self>, client: u64, message: ClientMessage, hello_done: &mut bool) {
        let id = message.id;
        if let Some(text) = requests::describe(&message.request) {
            requests::log(client, &text);
        }
        let reply = |state: &State, answer: ServerMessage| send_to(state, client, answer);
        if !*hello_done && !matches!(message.request, Request::Hello { .. }) {
            if let Some(id) = id {
                reply(
                    &self.lock(),
                    ServerMessage::error(id, "hello_required", "el primer mensaje debe ser hello"),
                );
            }
            return;
        }
        match message.request {
            Request::Hello {
                protocol,
                client: name,
            } => {
                let mut state = self.lock();
                if protocol != PROTOCOL_VERSION {
                    if let Some(id) = id {
                        reply(
                            &state,
                            ServerMessage::error(
                                id,
                                "protocol_mismatch",
                                format!(
                                    "titan-agentd habla la versión {PROTOCOL_VERSION} del protocolo"
                                ),
                            ),
                        );
                    }
                    return;
                }
                *hello_done = true;
                // A hook is not a window (the updater's safe condition).
                if name != HOOK_CLIENT
                    && let Some(c) = state.clients.get_mut(&client)
                {
                    c.hello = true;
                }
                if let Some(id) = id {
                    reply(
                        &state,
                        ServerMessage::result(
                            id,
                            &HelloResult {
                                protocol: PROTOCOL_VERSION,
                                daemon: env!("CARGO_PKG_VERSION").into(),
                                claude_settings: self
                                    .config
                                    .hook_command
                                    .as_deref()
                                    .map(titan_agent_core::chat::claude::hooks::hook_settings),
                            },
                        ),
                    );
                }
            }
            Request::Subscribe => {
                let mut state = self.lock();
                if let Some(c) = state.clients.get_mut(&client) {
                    c.subscribed = true;
                }
                if let Some(id) = id {
                    reply(&state, ServerMessage::result(id, &serde_json::json!({})));
                }
                let line = encode_line(&snapshot(&state));
                if let Some(c) = state.clients.get(&client) {
                    let _ = c.tx.send(line);
                }
                inbox::send_to_new(&mut state, client);
            }
            Request::Attach {
                session,
                cols,
                rows,
            } => {
                let answer = self.attach(client, &session, cols, rows, id);
                if let (Some(id), Err((code, text))) = (id, answer) {
                    reply(&self.lock(), ServerMessage::error(id, code, text));
                }
            }
            Request::Input { terminal, data } => {
                let state = self.lock();
                if let (Some(t), Some(bytes)) = (
                    state.terminals.get(&terminal),
                    titan_agent_core::protocol::decode_bytes(&data),
                ) {
                    let _ = t.input.send(bytes);
                }
            }
            Request::Resize {
                terminal,
                cols,
                rows,
            } => {
                let mut state = self.lock();
                if let Some(t) = state.terminals.get_mut(&terminal) {
                    terminals::resize(t, cols, rows);
                }
            }
            Request::Detach { terminal } => {
                let mut state = self.lock();
                if let Some(t) = state.terminals.get_mut(&terminal) {
                    t.viewers.remove(&client);
                }
                if let Some(id) = id {
                    reply(&state, ServerMessage::result(id, &serde_json::json!({})));
                }
            }
            Request::CloseTerminal { terminal } => {
                let mut state = self.lock();
                if let Some(t) = state.terminals.get_mut(&terminal) {
                    let _ = t.killer.kill();
                }
                if let Some(id) = id {
                    reply(&state, ServerMessage::result(id, &serde_json::json!({})));
                }
            }
            Request::Stop { session } => {
                let hub = Arc::clone(self);
                std::thread::spawn(move || {
                    let answer = hub.stop(&session);
                    let state = hub.lock();
                    if let Some(id) = id {
                        let message = match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err(text) => ServerMessage::error(id, "stop_failed", text),
                        };
                        send_to(&state, client, message);
                    }
                });
            }
            Request::SessionRename { session, name } => {
                let hub = Arc::clone(self);
                std::thread::spawn(move || {
                    let answer = hub.rename(&session, &name);
                    if let Some(id) = id {
                        let message = match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err((code, text)) => ServerMessage::error(id, code, text),
                        };
                        send_to(&hub.lock(), client, message);
                    }
                });
            }
            request @ (Request::SessionArchive { .. }
            | Request::SessionRestore { .. }
            | Request::SessionResume { .. }) => {
                let hub = Arc::clone(self);
                std::thread::spawn(move || {
                    let answer = match request {
                        Request::SessionArchive { session, stop } => hub.archive(&session, stop),
                        Request::SessionRestore { session } => hub.restore(&session),
                        Request::SessionResume { session } => hub.resume(&session),
                        _ => return,
                    };
                    if let Some(id) = id {
                        let message = match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err((code, text)) => ServerMessage::error(id, code, text),
                        };
                        send_to(&hub.lock(), client, message);
                    }
                });
            }
            Request::SessionHistory => {
                let hub = Arc::clone(self);
                std::thread::spawn(move || {
                    let history = hub.history();
                    if let Some(id) = id {
                        send_to(&hub.lock(), client, ServerMessage::result(id, &history));
                    }
                });
            }
            Request::OpenFolder { session } => {
                let cwd = self
                    .lock()
                    .sessions
                    .iter()
                    .find(|s| s.key == session)
                    .map(|s| s.cwd.clone());
                let answer = match cwd {
                    Some(cwd) if Path::new(&cwd).is_dir() => open_folder(&cwd),
                    Some(_) => Err("la carpeta ya no existe".to_string()),
                    None => Err("sesión desconocida".to_string()),
                };
                if let Some(id) = id {
                    let state = self.lock();
                    reply(
                        &state,
                        match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err(text) => ServerMessage::error(id, "open_failed", text),
                        },
                    );
                }
            }
            Request::Launch {
                token,
                spec,
                command,
            } => self.launch(client, id, token, spec, command),
            Request::Transcript { session } => self.transcript(client, id, session),
            request @ (Request::UpdateStatus
            | Request::UpdateCheck
            | Request::UpdateApply { .. }
            | Request::UpdateSettings { .. }
            | Request::UpdateDismiss) => self.update_request(client, id, request),
            Request::ProjectAdd { path } => {
                let mut state = self.lock();
                let answer = state.projects.add(&path, now_ms());
                if answer.is_ok() {
                    self.refresh_projects(&mut state);
                }
                if let Some(id) = id {
                    reply(
                        &state,
                        match answer {
                            Ok(root) => ServerMessage::result(id, &ProjectAddResult { root }),
                            Err((code, text)) => ServerMessage::error(id, code, text),
                        },
                    );
                }
            }
            request @ (Request::ChatOpen { .. }
            | Request::ChatClose { .. }
            | Request::ChatSend { .. }
            | Request::ChatUnqueue { .. }
            | Request::ChatInterrupt { .. }
            | Request::ChatAnswer { .. }
            | Request::ChatMenu { .. }
            | Request::ChatCommand { .. }
            | Request::ChatFiles { .. }) => self.chat_request(client, id, request),
            request @ (Request::ImageAdd { .. } | Request::ImageGet { .. }) => {
                self.image_request(client, id, request);
            }
            Request::Hook { input } => self.hook(client, id, input),
            Request::ClaudeHook { enable } => self.claude_hook(client, id, enable),
            Request::ProjectRemove { root } => {
                let mut state = self.lock();
                let answer = state.projects.remove(&root);
                if answer.is_ok() {
                    self.refresh_projects(&mut state);
                }
                if let Some(id) = id {
                    reply(
                        &state,
                        match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err((code, text)) => ServerMessage::error(id, code, text),
                        },
                    );
                }
            }
            Request::ProjectOpen { root } => {
                let state = self.lock();
                // Only a folder it already knows, never any path.
                let known = state.projects.roots().contains(&root)
                    || state.sessions.iter().any(|s| s.project_root == root);
                let answer = if !known {
                    Err(("unknown_project", format!("{root} no es un proyecto")))
                } else if !Path::new(&root).is_dir() {
                    Err(("open_failed", "la carpeta ya no existe".into()))
                } else {
                    open_folder(&root).map_err(|e| ("open_failed", e))
                };
                if let Some(id) = id {
                    reply(
                        &state,
                        match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err((code, text)) => ServerMessage::error(id, code, text),
                        },
                    );
                }
            }
            Request::ProjectMove { root, before } => {
                let mut state = self.lock();
                let answer = state.projects.reorder(&root, before.as_deref());
                if answer.is_ok() {
                    broadcast_snapshot(&mut state, false);
                }
                if let Some(id) = id {
                    reply(
                        &state,
                        match answer {
                            Ok(()) => ServerMessage::result(id, &serde_json::json!({})),
                            Err((code, text)) => ServerMessage::error(id, code, text),
                        },
                    );
                }
            }
        }
    }

    /// After the list of projects changed: their team tasks and the
    /// snapshot (only sent if it changed).
    fn refresh_projects(&self, state: &mut State) {
        let folders = team_folders(state);
        state.teams = self.scan_teams(&folders);
        broadcast_snapshot(state, false);
    }

    fn stop(&self, key: &str) -> Result<(), String> {
        let session = self
            .lock()
            .sessions
            .iter()
            .find(|s| s.key == key)
            .cloned()
            .ok_or("sesión desconocida")?;
        if !session.stoppable {
            return Err("el CLI no ofrece un comando para detener esta sesión".into());
        }
        match session.agent {
            AgentCli::ClaudeCode => {
                run_with_timeout(
                    Command::new(&self.config.claude).args(["stop", &session.cli_id]),
                    Duration::from_secs(30),
                )?;
                Ok(())
            }
            AgentCli::Codex => {
                let path = codex_socket_path(&self.config.codex)?;
                let mut client = CodexClient::connect(&path)?;
                client.interrupt(&session.cli_id).map(|_| ())
            }
        }
    }
}

/// Merges both sources, links parents and stamps how long each session has
/// been in its state.
fn rebuild(state: &mut State) {
    let now = now_ms();
    let mut sessions = state.claude.clone();
    sessions.extend(state.codex.iter().cloned());
    state.archive.settle(&mut sessions);
    let mut sessions = link_sessions(sessions);
    for session in &mut sessions {
        if let Some(context) = state.contexts.get(&session.key) {
            session.facts.context = Some(*context);
        }
    }
    let mut since = HashMap::new();
    for session in &mut sessions {
        let stamp = match state.since.get(&session.key) {
            Some((previous, at)) if *previous == session.state => *at,
            Some(_) => now,
            // First time seen: trust the CLI's own timestamp if it has one.
            None => session
                .state_since_ms
                .or(session.started_at_ms)
                .unwrap_or(now),
        };
        session.state_since_ms = Some(stamp);
        since.insert(session.key.clone(), (session.state, stamp));
    }
    state.since = since;
    launch::resolve_launches(state, &mut sessions);
    state.sessions = sessions;
}

/// Sends an answer to one client; an error answer also goes to the log.
fn send_to(state: &State, client: u64, message: ServerMessage) {
    if let Some(text) = requests::describe_answer(&message) {
        requests::log(client, &text);
    }
    if let Some(c) = state.clients.get(&client) {
        let _ = c.tx.send(encode_line(&message));
    }
}

fn snapshot(state: &State) -> ServerMessage {
    let mut terminals: Vec<TerminalRef> = state
        .terminals
        .iter()
        .map(|(terminal, t)| TerminalRef {
            session: t.session.clone(),
            terminal: terminal.clone(),
        })
        .collect();
    terminals.sort_by(|a, b| a.terminal.cmp(&b.terminal));
    let launches = state
        .launches
        .iter()
        .map(|l| LaunchRef {
            launch: l.key.clone(),
            session: l.session.clone(),
        })
        .collect();
    ServerMessage::Event(Event::Sessions {
        sessions: state.sessions.clone(),
        sources: state.sources.to_vec(),
        terminals,
        launches,
        teams: state.teams.clone(),
        quotas: AgentCli::ALL
            .iter()
            .filter_map(|agent| state.quotas.get(agent))
            .flatten()
            .cloned()
            .collect(),
        projects: Some(state.projects.infos()),
        projects_error: state.projects.error(),
        archived: state.archive.list(),
    })
}

/// Folders where a team may work: the folder and the project of every
/// known session.
/// Folders where team tasks are looked for: those of the sessions and the
/// imported projects (ADR-0014, which extends ADR-0010 §4.2).
fn team_folders(state: &State) -> Vec<String> {
    let mut folders: Vec<String> = state
        .sessions
        .iter()
        .flat_map(|s| [s.cwd.clone(), s.project_root.clone()])
        .collect();
    folders.extend(state.projects.roots());
    folders
}

fn broadcast_snapshot(state: &mut State, force: bool) {
    let line = encode_line(&snapshot(state));
    if !force && line == state.last_snapshot {
        return;
    }
    for c in state.clients.values().filter(|c| c.subscribed) {
        let _ = c.tx.send(line.clone());
    }
    state.last_snapshot = line;
}

fn open_folder(cwd: &str) -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(program)
        .arg(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|mut child| {
            std::thread::spawn(move || child.wait());
        })
        .map_err(|error| error.to_string())
}
