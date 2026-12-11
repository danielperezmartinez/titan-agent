//! The worker of one open Claude Code chat (docs/Decisiones/ADR-0012 §3):
//! follows the session's local transcript, sends what the user writes with
//! `claude --resume <id> "<text>"` in a PTY of its own (only to background
//! sessions, and never while Claude works), and holds the requests of the
//! hooks (`titan-agentd hook`) until the user answers them in the chat.
//! Without an answer the hook ends with no decision, and Claude Code shows
//! its own dialog in the terminal.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde_json::{Value, json};
use titan_agent_core::chat::claude::ClaudeChat;
use titan_agent_core::chat::claude::hooks::{claude_menu, hook_output, hook_request, skill_front};
use titan_agent_core::chat::codex::answer_note;
use titan_agent_core::chat::{
    ChatAnswer, ChatItem, ChatItemKind, ChatRequest, ChatState, ChatStatus, clip_text,
};
use titan_agent_core::protocol::{ChatSendResult, ChatSnapshot, Event, SendOutcome};
use titan_agent_core::session::{SessionKind, SessionState};

use super::super::Hub;
use super::{Command, Failure, files_result, menu_result};

/// Bytes of the transcript read when the chat opens (its end).
const OPEN_TAIL: u64 = 4 * 1024 * 1024;
/// How often the transcript is looked at.
const FOLLOW: Duration = Duration::from_millis(250);
/// How long `claude --resume` may take until the message is in the
/// transcript.
const SEND_LIMIT: Duration = Duration::from_secs(30);
/// After a send, the chat counts as working this long even before the
/// session list says so.
const SENT_GRACE: Duration = Duration::from_secs(10);
/// Files given for `@`, at most.
const FILES_LIMIT: usize = 20;

/// A hook waiting for the user.
struct Waiting {
    request: ChatRequest,
    input: Value,
    client: u64,
    reply: Sender<Option<Value>>,
}

struct Worker {
    hub: Arc<Hub>,
    session: String,
    /// The full session id (`claude --resume` needs it).
    id: String,
    cwd: String,
    transcript: PathBuf,
    /// Bytes of the transcript read so far, and an unfinished last line.
    offset: u64,
    partial: String,
    found: bool,
    chat: ClaudeChat,
    state: ChatState,
    waiting: Vec<Waiting>,
    next_request: u64,
    sent: Option<Instant>,
}

/// Opens the chat (answering `ready` with its snapshot) and serves it
/// until it is closed.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    hub: Arc<Hub>,
    session: String,
    generation: u64,
    id: String,
    cwd: String,
    transcript: PathBuf,
    commands: Receiver<Command>,
    ready: Sender<Result<Value, Failure>>,
) {
    let mut worker = Worker {
        state: ChatState {
            session: session.clone(),
            ..Default::default()
        },
        hub: Arc::clone(&hub),
        session: session.clone(),
        id,
        cwd,
        transcript,
        offset: 0,
        partial: String::new(),
        found: false,
        chat: ClaudeChat::new(),
        waiting: Vec::new(),
        next_request: 1,
        sent: None,
    };
    worker.open();
    let _ = ready.send(Ok(worker.snapshot()));
    let mut looked = Instant::now();
    loop {
        match commands.recv_timeout(Duration::from_millis(30)) {
            Ok(Command::Close) => break,
            Ok(command) => worker.command(command),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if looked.elapsed() >= FOLLOW {
            looked = Instant::now();
            worker.follow();
        }
    }
    // The hooks still waiting end without a decision.
    worker.waiting.clear();
    hub.chat_worker_gone(&session, generation, None);
}

impl Worker {
    fn open(&mut self) {
        let length = std::fs::metadata(&self.transcript)
            .map(|m| m.len())
            .unwrap_or(0);
        let start = length.saturating_sub(OPEN_TAIL);
        self.offset = start;
        let skip_first = start > 0;
        let lines = self.read_new();
        for (n, line) in lines.iter().enumerate() {
            if skip_first && n == 0 {
                continue;
            }
            self.chat.feed(line);
        }
        self.restate();
    }

    /// The complete lines added to the transcript since the last read.
    fn read_new(&mut self) -> Vec<String> {
        let Ok(mut file) = File::open(&self.transcript) else {
            self.found = false;
            return Vec::new();
        };
        self.found = true;
        let length = file.metadata().map(|m| m.len()).unwrap_or(0);
        if length < self.offset {
            // Rewritten: read it again from the start.
            self.offset = 0;
            self.partial.clear();
            self.chat = ClaudeChat::new();
        }
        if length == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            return Vec::new();
        }
        self.offset += bytes.len() as u64;
        self.partial.push_str(&String::from_utf8_lossy(&bytes));
        let Some(end) = self.partial.rfind('\n') else {
            return Vec::new();
        };
        let rest = self.partial.split_off(end + 1);
        let done = std::mem::replace(&mut self.partial, rest);
        done.lines().map(str::to_string).collect()
    }

    /// New lines of the transcript and the state of the session.
    fn follow(&mut self) {
        for line in self.read_new() {
            for item in self.chat.feed(&line) {
                self.publish_item(item);
            }
        }
        self.restate();
    }

    fn publish_item(&self, item: ChatItem) {
        self.hub.chat_broadcast(
            &self.session,
            Event::ChatItem {
                session: self.session.clone(),
                item,
            },
        );
    }

    /// The state from the session list, the transcript and the hooks; sent
    /// when it changes.
    fn restate(&mut self) {
        let known = self
            .hub
            .lock()
            .sessions
            .iter()
            .find(|s| s.key == self.session)
            .map(|s| (s.kind, s.state));
        let sending = self.sent.is_some_and(|at| at.elapsed() < SENT_GRACE);
        let (status, detail) = if !self.found {
            (
                ChatStatus::Unreadable,
                Some("no se encuentra la transcripción de la sesión".to_string()),
            )
        } else if !self.chat.recognized() {
            (
                ChatStatus::Unreadable,
                Some("no se reconoce la transcripción de esta versión de Claude Code".into()),
            )
        } else if !self.waiting.is_empty() {
            (ChatStatus::Waiting, None)
        } else {
            match known {
                None => (
                    ChatStatus::ReadOnly,
                    Some("la sesión no está en marcha".into()),
                ),
                Some((kind, _)) if kind != SessionKind::Background => (
                    ChatStatus::ReadOnly,
                    Some("sesión interactiva en otro terminal".into()),
                ),
                Some((_, SessionState::Finished { .. })) => {
                    (ChatStatus::ReadOnly, Some("la sesión ha terminado".into()))
                }
                Some((_, SessionState::NeedsYou)) => {
                    (ChatStatus::Waiting, Some("responde en el terminal".into()))
                }
                Some((_, SessionState::Working)) => (ChatStatus::Working, None),
                Some(_) if sending && self.chat.turn_open() => (ChatStatus::Working, None),
                Some(_) => (ChatStatus::Idle, None),
            }
        };
        let state = ChatState {
            session: self.session.clone(),
            status,
            queue: Vec::new(),
            requests: self.waiting.iter().map(|w| w.request.clone()).collect(),
            detail,
        };
        if state != self.state {
            self.state = state.clone();
            self.hub
                .chat_broadcast(&self.session, Event::ChatState(state));
        }
    }

    fn snapshot(&self) -> Value {
        serde_json::to_value(ChatSnapshot {
            session: self.session.clone(),
            items: self.chat.items().to_vec(),
            state: self.state.clone(),
        })
        .unwrap_or(Value::Null)
    }

    fn command(&mut self, command: Command) {
        let unsupported = |text: &str| Err(("unsupported", text.to_string()));
        match command {
            Command::Snapshot(reply) => {
                let _ = reply.send(Ok(self.snapshot()));
            }
            Command::Send(text, reply) => {
                let _ = reply.send(self.send(&text));
            }
            Command::Unqueue(_, reply) => {
                let _ = reply.send(unsupported("Claude Code no tiene cola"));
            }
            Command::Interrupt(reply) => {
                let _ = reply.send(unsupported(
                    "Claude Code se detiene en el terminal ([t] y Esc)",
                ));
            }
            Command::Answer(request, answer, reply) => {
                let _ = reply.send(self.answer(&request, &answer));
            }
            Command::Menu(reply) => {
                let _ = reply.send(Ok(menu_result(claude_menu(&self.skills()))));
            }
            Command::Run(_, _, reply) => {
                let _ = reply.send(unsupported("los comandos de Claude Code van al terminal"));
            }
            Command::Files(query, reply) => {
                let _ = reply.send(Ok(files_result(files(&self.cwd, &query))));
            }
            Command::Hook(input, client, reply) => self.hook(input, client, reply),
            Command::HookGone(client) => {
                let before = self.waiting.len();
                self.waiting.retain(|w| w.client != client);
                if self.waiting.len() != before {
                    self.restate();
                }
            }
            Command::Close => {}
        }
    }

    fn hook(&mut self, input: Value, client: u64, reply: Sender<Option<Value>>) {
        let Some((_, kind)) = hook_request(&input) else {
            let _ = reply.send(None);
            return;
        };
        let request = ChatRequest {
            id: format!("hook-{}", self.next_request),
            turn: String::new(),
            kind,
        };
        self.next_request += 1;
        self.hub.chat_broadcast(
            &self.session,
            Event::ChatRequest {
                session: self.session.clone(),
                request: request.clone(),
            },
        );
        self.waiting.push(Waiting {
            request,
            input,
            client,
            reply,
        });
        self.restate();
    }

    fn answer(&mut self, request: &str, answer: &ChatAnswer) -> Result<Value, Failure> {
        let index = self
            .waiting
            .iter()
            .position(|w| w.request.id == request)
            .ok_or_else(|| {
                (
                    "request_gone",
                    format!("la petición {request} ya no espera"),
                )
            })?;
        let output =
            hook_output(&self.waiting[index].input, answer).map_err(|e| ("bad_request", e))?;
        let waiting = self.waiting.remove(index);
        let _ = waiting.reply.send(output);
        let note = ChatItem {
            id: format!("note-{request}"),
            turn: String::new(),
            done: true,
            kind: ChatItemKind::Note {
                text: clip_text(&answer_note(answer)),
            },
        };
        self.publish_item(note);
        self.restate();
        Ok(json!({}))
    }

    /// `claude --resume <id> "<text>"` in a PTY, only with the session
    /// free; the PTY is left as soon as the message is in the transcript
    /// (the session goes on in the background).
    fn send(&mut self, text: &str) -> Result<Value, Failure> {
        self.follow();
        let trimmed = text.trim_start();
        if trimmed.starts_with('/') || trimmed.starts_with('!') {
            return Err((
                "unsupported",
                "los comandos / y ! se escriben en el terminal ([t])".into(),
            ));
        }
        match self.state.status {
            ChatStatus::Idle => {}
            ChatStatus::Working => {
                return Err(("busy", "Claude está trabajando: espera a que acabe".into()));
            }
            ChatStatus::Waiting => {
                return Err(("busy", "Claude espera una respuesta".into()));
            }
            _ => {
                let why = self.state.detail.clone().unwrap_or_default();
                return Err(("read_only", format!("no se puede escribir: {why}")));
            }
        }
        // The same text may already be in the history: wait for one more.
        let before = self.chat.prompts(text);
        let program = self.hub.config.claude.clone();
        let args = ["--resume".to_string(), self.id.clone(), text.to_string()];
        let (mut child, master, mut writer) = spawn_pty(&program, &args, Path::new(&self.cwd))
            .map_err(|error| ("send_failed", error))?;
        let start = Instant::now();
        let mut arrived = false;
        while start.elapsed() < SEND_LIMIT {
            std::thread::sleep(Duration::from_millis(150));
            for line in self.read_new() {
                for item in self.chat.feed(&line) {
                    self.publish_item(item);
                }
            }
            if self.chat.prompts(text) > before {
                arrived = true;
                break;
            }
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
        }
        // Leave it as the spike did (Ctrl+Z detaches and exits with 0); the
        // session goes on in the background.
        let _ = writer.write_all(b"\x1a").and_then(|_| writer.flush());
        let detached = Instant::now();
        while detached.elapsed() < Duration::from_secs(3) {
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
        drop(master);
        if !arrived {
            return Err((
                "send_failed",
                "Claude Code no recibió el mensaje: mira el terminal".into(),
            ));
        }
        self.sent = Some(Instant::now());
        self.restate();
        serde_json::to_value(ChatSendResult {
            outcome: SendOutcome::Started,
            id: String::new(),
        })
        .map_err(|e| ("send_failed", e.to_string()))
    }

    /// The skills of the session's folder and of the user.
    fn skills(&self) -> Vec<(String, String)> {
        let mut dirs = vec![Path::new(&self.cwd).join(".claude").join("skills")];
        if let Some(home) = &self.hub.config.home {
            dirs.push(home.join(".claude").join("skills"));
        }
        let mut skills = Vec::new();
        for dir in dirs {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut found: Vec<(String, String)> = entries
                .flatten()
                .filter_map(|e| std::fs::read_to_string(e.path().join("SKILL.md")).ok())
                .filter_map(|text| skill_front(&text))
                .collect();
            found.sort();
            skills.extend(found);
        }
        skills
    }
}

type Child = Box<dyn portable_pty::Child + Send + Sync>;
type Master = Box<dyn portable_pty::MasterPty + Send>;
type Writer = Box<dyn std::io::Write + Send>;

fn spawn_pty(
    program: &str,
    args: &[String],
    cwd: &Path,
) -> Result<(Child, Master, Writer), String> {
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
            while matches!(reader.read(&mut buffer), Ok(n) if n > 0) {}
        });
    }
    let writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    Ok((child, pair.master, writer))
}

/// Files of `cwd` that git knows (tracked or not ignored) whose path holds
/// the letters of `query` in order.
fn files(cwd: &str, query: &str) -> Vec<String> {
    let listed = crate::claude::run_with_timeout(
        std::process::Command::new("git")
            .args(["ls-files", "-co", "--exclude-standard"])
            .current_dir(cwd),
        Duration::from_secs(5),
    )
    .unwrap_or_default();
    let query = query.to_lowercase();
    listed
        .lines()
        .filter(|path| {
            let mut letters = query.chars();
            let mut next = letters.next();
            for c in path.to_lowercase().chars() {
                if Some(c) == next {
                    next = letters.next();
                }
            }
            next.is_none()
        })
        .take(FILES_LIMIT)
        .map(str::to_string)
        .collect()
}
