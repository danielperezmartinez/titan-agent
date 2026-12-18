//! The worker of one open Codex chat: its own connection to the shared
//! app-server, subscribed to the thread (`thread/resume`) while the chat is
//! open. Every message of the server goes through [`CodexChat`] and its
//! changes reach the clients; the requests of the clients are answered
//! here. Messages are always sent with `thread/queue/add`: never
//! `turn/start`, so the app never steers a turn in progress.

use std::collections::{BTreeMap, VecDeque};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use titan_agent_core::chat::ChatAnswer;
use titan_agent_core::chat::codex::{ChatUpdate, CodexChat, codex_menu, skill_inputs};
use titan_agent_core::facts::codex_context;
use titan_agent_core::protocol::{ChatSendResult, ChatSnapshot, Event, SendOutcome};

use super::super::Hub;
use super::{Command, Failure, files_result, menu_result};

/// How long one request to Codex may take.
const REQUEST_LIMIT: Duration = Duration::from_secs(30);
/// Items of the history asked when the chat opens.
const HISTORY_TURNS: u64 = 20;
/// Files given for `@`, at most.
const FILES_LIMIT: usize = 20;
/// Messages handled between two looks at the commands.
const BATCH: usize = 200;

type Socket = tungstenite::WebSocket<UnixStream>;

struct Worker {
    hub: Arc<Hub>,
    session: String,
    thread: String,
    cwd: String,
    /// The thread's model, for `mode` (Codex wants one with the mode).
    model: String,
    socket: Socket,
    next_id: u64,
    /// Messages read while waiting for an answer, not handled yet.
    pending: VecDeque<Value>,
    chat: CodexChat,
    /// `skills/list` of the session's folder, once asked.
    skills: Option<Value>,
}

/// A random version-4 UUID, for `clientUserMessageId`.
fn uuid() -> String {
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default(),
        );
        chunk.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// Opens the chat (answering `ready` with its snapshot or the error) and
/// then serves it until it is closed.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    hub: Arc<Hub>,
    session: String,
    generation: u64,
    thread: String,
    cwd: String,
    socket: PathBuf,
    commands: Receiver<Command>,
    ready: Sender<Result<Value, Failure>>,
) {
    let opened = Worker::open(Arc::clone(&hub), session.clone(), thread, cwd, &socket);
    let mut worker = match opened {
        Ok(worker) => worker,
        Err(error) => {
            let _ = ready.send(Err(("codex", error)));
            hub.chat_worker_gone(&session, generation, None);
            return;
        }
    };
    let _ = ready.send(Ok(worker.snapshot()));
    let mut lost = None;
    loop {
        match commands.recv_timeout(Duration::from_millis(30)) {
            Ok(Command::Close) => break,
            Ok(command) => worker.command(command),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if let Err(error) = worker.pump() {
            lost = Some(format!("se perdió la conexión con Codex: {error}"));
            break;
        }
    }
    if lost.is_none() {
        worker.close();
    }
    hub.chat_worker_gone(&session, generation, lost);
}

impl Worker {
    fn open(
        hub: Arc<Hub>,
        session: String,
        thread: String,
        cwd: String,
        socket: &std::path::Path,
    ) -> Result<Worker, String> {
        let stream = UnixStream::connect(socket).map_err(|e| format!("Codex: {e}"))?;
        // The short wait between two looks at the commands is only for
        // after the handshake, which fails if it is not answered in time.
        stream
            .set_read_timeout(Some(REQUEST_LIMIT))
            .map_err(|e| e.to_string())?;
        let (socket, _) = tungstenite::client::client("ws://localhost/", stream)
            .map_err(|e| format!("handshake con Codex: {e}"))?;
        socket
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(10)))
            .map_err(|e| e.to_string())?;
        let mut worker = Worker {
            chat: CodexChat::new(&session, &thread),
            hub,
            session,
            thread,
            cwd,
            model: String::new(),
            socket,
            next_id: 1,
            pending: VecDeque::new(),
            skills: None,
        };
        worker.request(
            "initialize",
            json!({
                "clientInfo": {"name": "titan-agentd", "version": env!("CARGO_PKG_VERSION")},
                "capabilities": {"experimentalApi": true},
            }),
        )?;
        worker.send(&json!({"method": "initialized"}))?;
        let thread = worker.thread.clone();
        let resumed = worker.request("thread/resume", json!({"threadId": thread}))?;
        worker.model = resumed
            .get("model")
            .or_else(|| resumed.pointer("/thread/model"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let turns = worker.request(
            "thread/turns/list",
            json!({"threadId": thread, "limit": HISTORY_TURNS}),
        )?;
        let data = turns.get("data").cloned().unwrap_or(Value::Null);
        worker.chat.load_turns(&data);
        if let Some(status) = resumed.pointer("/thread/status") {
            worker.chat.set_status(status);
            // A turn in progress: its id, so that it can be stopped.
            if status.get("type").and_then(Value::as_str) == Some("active")
                && let Some(turn) = data
                    .get(0)
                    .filter(|t| t.get("status").and_then(Value::as_str) == Some("inProgress"))
            {
                worker.chat.apply(&json!({"method": "turn/started",
                    "params": {"threadId": thread, "turn": {"id": turn.get("id"), "startedAt": turn.get("startedAt")}}}));
            }
        }
        let queue = worker.request("thread/queue/list", json!({"threadId": thread}))?;
        worker.chat.set_queue(&queue);
        worker.chat.settle_asked();
        Ok(worker)
    }

    fn snapshot(&self) -> Value {
        serde_json::to_value(ChatSnapshot {
            session: self.session.clone(),
            items: self.chat.items().to_vec(),
            state: self.chat.state().clone(),
        })
        .unwrap_or(Value::Null)
    }

    fn send(&mut self, value: &Value) -> Result<(), String> {
        self.socket
            .send(tungstenite::Message::text(value.to_string()))
            .map_err(|e| format!("Codex cerró la conexión: {e}"))
    }

    /// The next message from Codex, if one arrives in a short while.
    fn read(&mut self) -> Result<Option<Value>, String> {
        match self.socket.read() {
            Ok(tungstenite::Message::Text(text)) => Ok(serde_json::from_str(&text).ok()),
            Ok(tungstenite::Message::Binary(bytes)) => Ok(serde_json::from_slice(&bytes).ok()),
            Ok(tungstenite::Message::Close(_)) => Err("Codex cerró la conexión".into()),
            Ok(_) => Ok(None),
            Err(tungstenite::Error::Io(io))
                if matches!(
                    io.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error.to_string()),
        }
    }

    /// A request to Codex and its result; what arrives meanwhile is kept
    /// for [`Worker::pump`].
    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"id": id, "method": method, "params": params}))?;
        let deadline = Instant::now() + REQUEST_LIMIT;
        while Instant::now() < deadline {
            let Some(message) = self.read()? else {
                continue;
            };
            if message.get("method").is_none()
                && message.get("id").and_then(Value::as_u64) == Some(id)
            {
                if let Some(error) = message.get("error") {
                    let text = error
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("error de Codex");
                    return Err(format!("{method}: {text}"));
                }
                return Ok(message.get("result").cloned().unwrap_or(Value::Null));
            }
            self.pending.push_back(message);
        }
        Err(format!("Codex no respondió a {method}"))
    }

    /// Handles what Codex sent: what was kept and what is waiting.
    /// In batches, so that the commands are served even if Codex never
    /// stops writing.
    fn pump(&mut self) -> Result<(), String> {
        for _ in 0..BATCH {
            let message = match self.pending.pop_front() {
                Some(message) => message,
                None => match self.read()? {
                    Some(message) => message,
                    None => return Ok(()),
                },
            };
            self.message(&message);
        }
        Ok(())
    }

    fn message(&mut self, message: &Value) {
        let thread = message.pointer("/params/threadId").and_then(Value::as_str);
        if message.get("method").and_then(Value::as_str) == Some("thread/queue/changed")
            && thread == Some(self.thread.as_str())
        {
            let _ = self.refresh_queue();
            return;
        }
        if message.get("method").and_then(Value::as_str) == Some("thread/tokenUsage/updated")
            && thread == Some(self.thread.as_str())
        {
            if let Some(context) = message.get("params").and_then(codex_context) {
                self.hub.set_context(&self.session, context);
            }
            return;
        }
        for update in self.chat.apply(message) {
            self.publish(update);
        }
    }

    fn publish(&self, update: ChatUpdate) {
        let session = self.session.clone();
        let event = match update {
            ChatUpdate::Item(item) => Event::ChatItem { session, item },
            ChatUpdate::State => Event::ChatState(self.chat.state().clone()),
            ChatUpdate::Request(request) => Event::ChatRequest { session, request },
        };
        self.hub.chat_broadcast(&self.session, event);
    }

    /// Asks for the queue again and sends the state if it changed.
    fn refresh_queue(&mut self) -> Result<(), String> {
        let thread = self.thread.clone();
        let result = self.request("thread/queue/list", json!({"threadId": thread}))?;
        let before = self.chat.state().clone();
        self.chat.set_queue(&result);
        if *self.chat.state() != before {
            self.publish(ChatUpdate::State);
        }
        Ok(())
    }

    fn command(&mut self, command: Command) {
        let codex = |error: String| ("codex", error);
        match command {
            Command::Snapshot(reply) => {
                let _ = reply.send(Ok(self.snapshot()));
            }
            Command::Send(text, images, reply) => {
                let _ = reply.send(self.send_message(&text, &images).map_err(codex));
            }
            Command::Unqueue(id, reply) => {
                let thread = self.thread.clone();
                let done = self
                    .request(
                        "thread/queue/delete",
                        json!({"threadId": thread, "queuedSubmissionId": id}),
                    )
                    .and_then(|_| self.refresh_queue())
                    .map(|()| json!({}));
                let _ = reply.send(done.map_err(codex));
            }
            Command::Interrupt(reply) => {
                let turn = self
                    .chat
                    .active_turn()
                    .filter(|t| !t.is_empty())
                    .map(str::to_string);
                let thread = self.thread.clone();
                let done = match turn {
                    Some(turn) => self
                        .request(
                            "turn/interrupt",
                            json!({"threadId": thread, "turnId": turn}),
                        )
                        .map(|_| json!({})),
                    None => Ok(json!({})),
                };
                let _ = reply.send(done.map_err(codex));
            }
            Command::Answer(request, answer, reply) => {
                let _ = reply.send(self.answer(&request, &answer));
            }
            Command::Menu(reply) => {
                let _ = reply.send(self.menu().map_err(codex));
            }
            Command::Run(command, args, reply) => {
                let _ = reply.send(self.run_command(&command, &args));
            }
            Command::Files(query, reply) => {
                let cwd = self.cwd.clone();
                let files = self
                    .request("fuzzyFileSearch", json!({"query": query, "roots": [cwd]}))
                    .map(|result| {
                        files_result(
                            result
                                .get("files")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .filter_map(|f| f.get("path").and_then(Value::as_str))
                                .take(FILES_LIMIT)
                                .map(str::to_string)
                                .collect(),
                        )
                    });
                let _ = reply.send(files.map_err(codex));
            }
            // Claude Code's only.
            Command::Close => {}
        }
    }

    fn skills(&mut self) -> Result<Value, String> {
        if let Some(skills) = &self.skills {
            return Ok(skills.clone());
        }
        let cwd = self.cwd.clone();
        let skills = self.request("skills/list", json!({"cwds": [cwd]}))?;
        self.skills = Some(skills.clone());
        Ok(skills)
    }

    /// Always through the official queue: it starts at once when the
    /// thread is free, and waits for the turn in progress otherwise.
    fn send_message(&mut self, text: &str, images: &[String]) -> Result<Value, String> {
        // Without the skills, a `$skill` would go without its input.
        let skills = self.skills()?;
        let mut input = Vec::new();
        if !text.trim().is_empty() {
            input.push(json!({"type": "text", "text": text}));
        }
        // Codex reads the files now and keeps the images with the message.
        input.extend(
            images
                .iter()
                .map(|path| json!({"type": "localImage", "path": path})),
        );
        input.extend(skill_inputs(text, &skills));
        let thread = self.thread.clone();
        let added = self.request(
            "thread/queue/add",
            json!({"threadId": thread, "clientUserMessageId": uuid(), "input": input}),
        )?;
        let id = added
            .pointer("/queuedSubmission/id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let queue = self.request("thread/queue/list", json!({"threadId": thread}))?;
        self.chat.set_queue(&queue);
        let queued = self.chat.state().queue.iter().any(|m| m.id == id);
        self.publish(ChatUpdate::State);
        serde_json::to_value(ChatSendResult {
            outcome: if queued {
                SendOutcome::Queued
            } else {
                SendOutcome::Started
            },
            id,
        })
        .map_err(|e| e.to_string())
    }

    fn answer(&mut self, request: &str, answer: &ChatAnswer) -> Result<Value, Failure> {
        // A question asked without waiting takes the user's next message as
        // its answer: it goes like any other, through the queue.
        if let Some(message) = self.chat.asked_message(request, answer) {
            let text = message.map_err(|error| ("request_gone", error))?;
            self.send_message(&text, &[])
                .map_err(|error| ("codex", error))?;
            self.chat.asked_answered(request);
            self.publish(ChatUpdate::State);
            return Ok(json!({}));
        }
        let (rpc, result, note) = self
            .chat
            .answer(request, answer)
            .map_err(|error| ("request_gone", error))?;
        self.send(&json!({"id": rpc, "result": result}))
            .map_err(|error| ("codex", error))?;
        self.publish(ChatUpdate::Item(note));
        self.publish(ChatUpdate::State);
        Ok(json!({}))
    }

    fn menu(&mut self) -> Result<Value, String> {
        let cwd = self.cwd.clone();
        let models = self.request("model/list", json!({}))?;
        let modes = self.request("collaborationMode/list", json!({}))?;
        let profiles = self.request("permissionProfile/list", json!({"cwd": cwd}))?;
        let skills = self.request("skills/list", json!({"cwds": [cwd]}))?;
        self.skills = Some(skills.clone());
        Ok(menu_result(codex_menu(&models, &modes, &profiles, &skills)))
    }

    fn run_command(
        &mut self,
        command: &str,
        args: &BTreeMap<String, String>,
    ) -> Result<Value, Failure> {
        let thread = self.thread.clone();
        let arg = |key: &str| args.get(key).cloned().unwrap_or_default();
        let (method, params) = match command {
            "compact" => ("thread/compact/start", json!({"threadId": thread})),
            "model" => (
                "thread/settings/update",
                json!({"threadId": thread, "model": arg("model")}),
            ),
            "mode" => (
                "thread/settings/update",
                json!({"threadId": thread, "collaborationMode": {
                    "mode": arg("mode"), "settings": {"model": self.model}}}),
            ),
            "permissions" => (
                "thread/settings/update",
                json!({"threadId": thread, "permissions": arg("profile")}),
            ),
            other => return Err(("bad_request", format!("comando desconocido: {other}"))),
        };
        let done = self.request(method, params);
        // Only once Codex took it: `mode` needs the thread's model.
        if done.is_ok() && command == "model" {
            self.model = arg("model");
        }
        done.map(|_| json!({})).map_err(|error| ("codex", error))
    }

    fn close(mut self) {
        let thread = self.thread.clone();
        let _ = self.request("thread/unsubscribe", json!({"threadId": thread}));
        let _ = self.socket.close(None);
        let _ = self.socket.flush();
    }
}
