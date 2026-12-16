//! The worker of one open Claude Code chat (docs/Decisiones/ADR-0012 §3):
//! follows the session's local transcript, sends what the user writes at
//! any moment of the session (ADR-0018, [`super::claude_send`]; only to
//! background sessions), and holds the requests of the
//! hooks (`titan-agentd hook`) until the user answers them in the chat.
//! Without an answer the hook ends with no decision, and Claude Code shows
//! its own dialog in the terminal.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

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
use super::claude_send::{self, Attached};
use super::{Command, Failure, files_result, menu_result};

/// Bytes of the transcript read when the chat opens (its end).
const OPEN_TAIL: u64 = 4 * 1024 * 1024;
/// How often the transcript is looked at.
const FOLLOW: Duration = Duration::from_millis(250);
/// How long `claude --resume` may take until the message is in the
/// transcript.
const SEND_LIMIT: Duration = Duration::from_secs(30);
/// How long a turn may take to stop after Esc.
const STOP_LIMIT: Duration = Duration::from_secs(8);
/// How often a transcript that is not where it was is looked for.
const LOCATE: Duration = Duration::from_secs(2);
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

/// The session a chat is of.
pub(in crate::hub) struct Target {
    /// The full session id (`claude --resume` needs it).
    pub id: String,
    /// The one `claude attach` takes.
    pub short_id: String,
    /// Its folder; it changes when the session enters a worktree.
    pub cwd: String,
}

/// What can be done with the session now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// Its process runs: a message goes in at once.
    Live,
    /// A background session without a process: a message wakes it.
    Asleep,
    /// It belongs to another terminal, or is gone.
    Closed,
}

struct Worker {
    hub: Arc<Hub>,
    session: String,
    target: Target,
    transcript: PathBuf,
    located: Instant,
    reach: Reach,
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
pub(super) fn run(
    hub: Arc<Hub>,
    session: String,
    generation: u64,
    target: Target,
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
        transcript: locate(hub.config.home.as_deref(), &target),
        located: Instant::now(),
        reach: Reach::Closed,
        target,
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
        let mut opened = File::open(&self.transcript);
        if opened.is_err() && self.located.elapsed() >= LOCATE {
            // The session entered or left a worktree: Claude Code moves the
            // transcript, with what was already read, to the new folder.
            self.located = Instant::now();
            self.transcript = locate(self.hub.config.home.as_deref(), &self.target);
            opened = File::open(&self.transcript);
        }
        let Ok(mut file) = opened else {
            // Only said when it is not found again.
            self.found = self.found && self.located.elapsed() < LOCATE;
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
            .map(|s| (s.kind, s.state, s.dialog, s.pid.is_some(), s.cwd.clone()));
        if let Some((.., cwd)) = &known
            && *cwd != self.target.cwd
        {
            self.target.cwd = cwd.clone();
        }
        self.reach = match &known {
            Some((SessionKind::Background, SessionState::Working, ..)) => Reach::Live,
            Some((SessionKind::Background, _, _, pid, _)) if *pid => Reach::Live,
            Some((SessionKind::Background, ..)) => Reach::Asleep,
            Some(_) => Reach::Closed,
            // A background session that was stopped leaves the list, but
            // it can still be woken.
            None if self.reach != Reach::Closed => Reach::Asleep,
            None => Reach::Closed,
        };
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
            // `done` and `blocked` are how the last turn ended, not the end
            // of the session: it takes messages all the same.
            match (self.reach, known) {
                (Reach::Closed, None) => (
                    ChatStatus::ReadOnly,
                    Some("la sesión no está en marcha".into()),
                ),
                (Reach::Closed, Some(_)) => (
                    ChatStatus::ReadOnly,
                    Some("sesión interactiva en otro terminal".into()),
                ),
                (Reach::Live, Some((_, _, true, ..))) => {
                    (ChatStatus::Waiting, Some("responde en el terminal".into()))
                }
                (Reach::Live, Some((_, SessionState::Working, ..))) => (ChatStatus::Working, None),
                _ if sending && self.chat.turn_open() => (ChatStatus::Working, None),
                (Reach::Asleep, _) => (
                    ChatStatus::Idle,
                    Some("en pausa: un mensaje la despierta".into()),
                ),
                _ => (ChatStatus::Idle, None),
            }
        };
        let state = ChatState {
            session: self.session.clone(),
            status,
            queue: self.chat.queue(),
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
                let _ = reply.send(unsupported(
                    "Claude Code no deja quitar un mensaje que ya tiene",
                ));
            }
            Command::Interrupt(reply) => {
                let _ = reply.send(self.interrupt());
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
                let _ = reply.send(Ok(files_result(files(&self.target.cwd, &query))));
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

    /// Hands `text` to Claude Code as the user's message, whatever the
    /// session is doing: free, it starts a turn; working, Claude takes it
    /// with the next tool result, as when it is typed in the terminal;
    /// without a process, it wakes the session. Only an open dialog or
    /// another terminal's session refuses it.
    fn send(&mut self, text: &str) -> Result<Value, Failure> {
        self.follow();
        let trimmed = text.trim_start();
        if trimmed.starts_with('/') || trimmed.starts_with('!') {
            return Err((
                "unsupported",
                "los comandos / y ! se escriben en el terminal ([t])".into(),
            ));
        }
        let working = match self.state.status {
            ChatStatus::Idle => false,
            ChatStatus::Working => true,
            ChatStatus::Waiting => {
                return Err(("busy", "Claude espera una respuesta".into()));
            }
            _ => {
                let why = self.state.detail.clone().unwrap_or_default();
                return Err(("read_only", format!("no se puede escribir: {why}")));
            }
        };
        if self.reach == Reach::Asleep {
            claude_send::wake(&self.hub.config.claude, &self.target, text)?;
        } else {
            // The same text may already be in the history: wait for one more.
            let before = self.chat.prompts(text);
            let args = ["--resume".to_string(), self.target.id.clone(), text.into()];
            let mut attached = Attached::start(&self.hub.config.claude, &args, &self.target.cwd)?;
            let start = Instant::now();
            let mut arrived = false;
            while start.elapsed() < SEND_LIMIT {
                std::thread::sleep(Duration::from_millis(150));
                // Looked at before reading: what it wrote last is read too.
                let ended = attached.ended();
                self.follow();
                if self.chat.prompts(text) > before {
                    arrived = true;
                    break;
                }
                if ended {
                    break;
                }
            }
            attached.leave();
            if !arrived {
                return Err((
                    "send_failed",
                    "Claude Code no recibió el mensaje: mira el terminal".into(),
                ));
            }
        }
        self.sent = Some(Instant::now());
        self.restate();
        serde_json::to_value(ChatSendResult {
            outcome: if working {
                SendOutcome::Queued
            } else {
                SendOutcome::Started
            },
            id: String::new(),
        })
        .map_err(|e| ("send_failed", e.to_string()))
    }

    /// Stops the turn with the key Claude Code has for it: Esc, once, in a
    /// `claude attach` of its own. Only while it works: in a dialog, Esc
    /// would answer it.
    fn interrupt(&mut self) -> Result<Value, Failure> {
        self.follow();
        if self.state.status != ChatStatus::Working || self.reach != Reach::Live {
            return Err(("busy", "no hay ningún turno en marcha".into()));
        }
        let args = ["attach".to_string(), self.target.short_id.clone()];
        let mut attached = Attached::start(&self.hub.config.claude, &args, &self.target.cwd)?;
        // The keys count once the terminal is drawn.
        let start = Instant::now();
        while start.elapsed() < claude_send::DRAWN && !attached.ended() {
            std::thread::sleep(Duration::from_millis(100));
            self.follow();
        }
        let mut stopped = !self.chat.turn_open();
        if !stopped && self.state.status == ChatStatus::Working {
            attached.key(b"\x1b");
            let start = Instant::now();
            while start.elapsed() < STOP_LIMIT && !stopped && !attached.ended() {
                std::thread::sleep(Duration::from_millis(100));
                self.follow();
                stopped = !self.chat.turn_open() || self.state.status == ChatStatus::Idle;
            }
        }
        attached.leave();
        if !stopped {
            return Err((
                "stop_failed",
                "el turno sigue en marcha: deténlo en el terminal ([t] y Esc)".into(),
            ));
        }
        self.sent = None;
        self.restate();
        Ok(json!({}))
    }

    /// The skills of the session's folder and of the user.
    fn skills(&self) -> Vec<(String, String)> {
        let mut dirs = vec![Path::new(&self.target.cwd).join(".claude").join("skills")];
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

/// The transcript of the session: in the folder Claude Code gives its
/// project or, when it moved, in the one that has it.
fn locate(home: Option<&Path>, target: &Target) -> PathBuf {
    let projects = home
        .unwrap_or(Path::new(""))
        .join(".claude")
        .join("projects");
    let name = format!("{}.jsonl", target.id);
    let expected = projects
        .join(titan_agent_core::discovery::claude_project_dir(&target.cwd))
        .join(&name);
    if expected.exists() {
        return expected;
    }
    std::fs::read_dir(&projects)
        .into_iter()
        .flatten()
        .flatten()
        .map(|dir| dir.path().join(&name))
        .find(|path| path.exists())
        .unwrap_or(expected)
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
