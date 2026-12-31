//! The chats of the sessions (docs/Decisiones/ADR-0012): one worker per
//! open chat, whatever the number of clients that opened it. For Codex, a
//! subscribed connection to the shared app-server ([`worker`]); for Claude
//! Code, the session's transcript, `claude --resume` and what its hooks
//! ask ([`claude`], [`super::hooks`]). This side routes the `chat_*`
//! requests to it and sends its events to the clients that have the chat
//! open.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use serde_json::{Value, json};
use titan_agent_core::chat::{ChatAnswer, ChatRequest};
use titan_agent_core::protocol::{ChatFilesResult, ChatMenuResult, Event, Request, ServerMessage};
use titan_agent_core::session::AgentCli;

use super::{Hub, send_to};

#[cfg(unix)]
pub(super) mod claude;
#[cfg(unix)]
pub(super) mod claude_send;
#[cfg(unix)]
mod worker;

/// How long a request waits for the chat's connection to answer.
const ANSWER_LIMIT: Duration = Duration::from_secs(60);

/// An error answer: `(code, message)`.
pub(super) type Failure = (&'static str, String);
type Reply<T> = Sender<Result<T, Failure>>;

/// What a chat's worker is asked to do.
pub(super) enum Command {
    Snapshot(Reply<Value>),
    /// The text and the files of its images.
    Send(String, Vec<String>, Reply<Value>),
    Unqueue(String, Reply<Value>),
    Interrupt(Reply<Value>),
    Answer(String, ChatAnswer, Reply<Value>),
    Menu(Reply<Value>),
    Run(String, BTreeMap<String, String>, Reply<Value>),
    Files(String, Reply<Value>),
    Close,
}

/// An open chat: who has it open and its worker.
pub(super) struct ChatEntry {
    viewers: HashSet<u64>,
    tx: Sender<Command>,
    /// Which worker it is, so that a worker that ends only removes its own.
    generation: u64,
}

static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Hub {
    /// Every `chat_*` request.
    pub(super) fn chat_request(self: &Arc<Self>, client: u64, id: Option<u64>, request: Request) {
        let answer = match request {
            Request::ChatOpen { session } => self.chat_open(client, &session),
            Request::ChatClose { session } => {
                self.chat_close(client, &session);
                Ok(json!({}))
            }
            Request::ChatSend {
                session,
                text,
                images,
            } => {
                if text.trim().is_empty() && images.is_empty() {
                    Err(("bad_request", "el mensaje está vacío".into()))
                } else {
                    self.image_paths(&images).and_then(|images| {
                        self.ask(client, &session, |reply| Command::Send(text, images, reply))
                    })
                }
            }
            Request::ChatUnqueue { session, id } => {
                self.ask(client, &session, |reply| Command::Unqueue(id, reply))
            }
            Request::ChatInterrupt { session } => self.ask(client, &session, Command::Interrupt),
            Request::ChatAnswer {
                session,
                request,
                answer,
            } => self.answer_anywhere(client, &session, request, answer),
            Request::ChatMenu { session } => self.ask(client, &session, Command::Menu),
            Request::ChatCommand {
                session,
                command,
                args,
            } => self.ask(client, &session, |reply| Command::Run(command, args, reply)),
            Request::ChatFiles { session, query } => {
                self.ask(client, &session, |reply| Command::Files(query, reply))
            }
            _ => return,
        };
        if let Some(id) = id {
            let state = self.lock();
            send_to(
                &state,
                client,
                match answer {
                    Ok(result) => ServerMessage::result(id, &result),
                    Err((code, message)) => ServerMessage::error(id, code, message),
                },
            );
        }
    }

    fn chat_open(self: &Arc<Self>, client: u64, session: &str) -> Result<Value, Failure> {
        let known = {
            let state = self.lock();
            // Active, or in the history (ADR-0025), maybe without its
            // worktree: it goes on in its project's folder.
            state
                .sessions
                .iter()
                .find(|s| s.key == session)
                .cloned()
                .or_else(|| super::history::past_session(&state, session))
                .map(|s| {
                    let cwd = if std::path::Path::new(&s.cwd).is_dir() {
                        s.cwd
                    } else {
                        s.project_root
                    };
                    (s.agent, s.cli_id, cwd)
                })
        };
        let (agent, thread, cwd) = match known {
            Some(found) => found,
            // A Codex thread that is not listed (not loaded and older than
            // the recent window, like a role's thread in the monitor):
            // Codex says whether it exists.
            None => match session.strip_prefix("cx:") {
                Some(id) => (
                    AgentCli::Codex,
                    id.to_string(),
                    self.codex_cwd(id, session)?,
                ),
                None => return Err(("not_found", format!("no existe la sesión {session}"))),
            },
        };
        #[cfg(not(unix))]
        {
            let _ = (client, thread, cwd, agent);
            Err(("unsupported", "el chat necesita sockets Unix".into()))
        }
        #[cfg(unix)]
        match agent {
            AgentCli::Codex => {
                let socket =
                    crate::codex::socket_path(&self.config.codex).map_err(|e| ("codex", e))?;
                self.open_or_join(client, session, move |hub, key, generation, rx, ready| {
                    worker::run(hub, key, generation, thread, cwd, socket, rx, ready);
                })
            }
            AgentCli::ClaudeCode => {
                let target = claude::Target {
                    id: session.strip_prefix("cl:").unwrap_or(session).to_string(),
                    short_id: thread,
                    cwd,
                };
                self.open_or_join(client, session, move |hub, key, generation, rx, ready| {
                    claude::run(hub, key, generation, target, rx, ready);
                })
            }
        }
    }

    /// Joins the chat if it is open (or opening), or reserves it and starts
    /// its worker, in one step: two clients never start two workers.
    #[cfg(unix)]
    fn open_or_join(
        self: &Arc<Self>,
        client: u64,
        session: &str,
        start: impl FnOnce(
            Arc<Hub>,
            String,
            u64,
            mpsc::Receiver<Command>,
            Sender<Result<Value, Failure>>,
        ) + Send
        + 'static,
    ) -> Result<Value, Failure> {
        let (tx, rx) = mpsc::channel();
        let generation = GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let joined = {
            let mut state = self.lock();
            match state.chats.entry(session.to_string()) {
                std::collections::hash_map::Entry::Occupied(mut entry) => {
                    entry.get_mut().viewers.insert(client);
                    Some(entry.get().tx.clone())
                }
                std::collections::hash_map::Entry::Vacant(entry) => {
                    entry.insert(ChatEntry {
                        viewers: HashSet::from([client]),
                        tx,
                        generation,
                    });
                    None
                }
            }
        };
        if let Some(tx) = joined {
            // Answered once it is open (the worker reads its commands then).
            return call(&tx, Command::Snapshot);
        }
        let (ready_tx, ready_rx) = mpsc::channel();
        let hub = Arc::clone(self);
        let key = session.to_string();
        std::thread::spawn(move || start(hub, key, generation, rx, ready_tx));
        let snapshot = ready_rx
            .recv_timeout(ANSWER_LIMIT)
            .unwrap_or_else(|_| Err(("chat", "la sesión no respondió".into())))?;
        self.snapshot_requests(session, &snapshot);
        Ok(snapshot)
    }

    /// The requests of the first state of a chat (a Codex history may
    /// rebuild a question that still waits) go to the inbox, as those of
    /// every later state do.
    fn snapshot_requests(&self, session: &str, snapshot: &Value) {
        let Some(requests) = snapshot
            .pointer("/state/requests")
            .and_then(|r| serde_json::from_value::<Vec<ChatRequest>>(r.clone()).ok())
        else {
            return;
        };
        let mut state = self.lock();
        if state.chats.contains_key(session) {
            state.inbox.chat_state(session, &requests);
            super::inbox::broadcast(&mut state);
        }
    }

    /// A worker ended: its chat goes away (if it is still its own) and
    /// the clients that had it open learn why.
    pub(super) fn chat_worker_gone(&self, session: &str, generation: u64, reason: Option<String>) {
        let mut state = self.lock();
        if state
            .chats
            .get(session)
            .is_none_or(|entry| entry.generation != generation)
        {
            return;
        }
        let removed = state.chats.remove(session);
        super::inbox::broadcast(&mut state);
        if let Some(entry) = removed
            && let Some(reason) = reason
        {
            let event = Event::ChatState(titan_agent_core::chat::ChatState {
                session: session.to_string(),
                status: titan_agent_core::chat::ChatStatus::Unreadable,
                detail: Some(reason),
                ..Default::default()
            });
            let message = ServerMessage::Event(event);
            for viewer in &entry.viewers {
                send_to(&state, *viewer, message.clone());
            }
        }
    }

    /// The folder of the Codex thread `id`, if Codex knows that thread.
    fn codex_cwd(&self, id: &str, session: &str) -> Result<String, Failure> {
        #[cfg(unix)]
        {
            let socket = crate::codex::socket_path(&self.config.codex).map_err(|e| ("codex", e))?;
            let mut client =
                crate::codex::CodexClient::connect(&socket).map_err(|e| ("codex", e))?;
            match client.thread(id) {
                Ok(thread) if thread.get("id").and_then(Value::as_str) == Some(id) => {
                    return Ok(thread
                        .get("cwd")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string());
                }
                // Codex could not be asked: that is not «it does not exist».
                Err(crate::codex::ReadError::Transport(error)) => return Err(("codex", error)),
                _ => {}
            }
        }
        let _ = id;
        Err(("not_found", format!("no existe la sesión {session}")))
    }

    fn chat_close(&self, client: u64, session: &str) {
        let mut state = self.lock();
        let last = state.chats.get_mut(session).is_some_and(|entry| {
            entry.viewers.remove(&client);
            entry.viewers.is_empty()
        });
        if last && let Some(entry) = state.chats.remove(session) {
            let _ = entry.tx.send(Command::Close);
            super::inbox::broadcast(&mut state);
        }
    }

    /// Closes the chats a client that left had open.
    pub(super) fn chat_client_gone(&self, client: u64) {
        let sessions: Vec<String> = self.lock().chats.keys().cloned().collect();
        for session in sessions {
            self.chat_close(client, &session);
        }
    }

    /// Hands a request to the chat's worker and waits for its answer.
    fn ask(
        &self,
        client: u64,
        session: &str,
        command: impl FnOnce(Reply<Value>) -> Command,
    ) -> Result<Value, Failure> {
        let tx = {
            let state = self.lock();
            match state.chats.get(session) {
                Some(entry) if entry.viewers.contains(&client) => entry.tx.clone(),
                _ => {
                    return Err((
                        "chat_closed",
                        format!("el chat de {session} no está abierto"),
                    ));
                }
            }
        };
        call(&tx, command)
    }

    /// `chat_answer`: by the chat of this client or, from the inbox, by
    /// the chat another client has open, or straight to the waiting hook
    /// when no chat is open.
    fn answer_anywhere(
        &self,
        client: u64,
        session: &str,
        request: String,
        answer: ChatAnswer,
    ) -> Result<Value, Failure> {
        let tx = {
            let state = self.lock();
            match state.chats.get(session) {
                Some(entry) if entry.viewers.contains(&client) => None,
                Some(entry) => Some(entry.tx.clone()),
                None => {
                    let waits = state
                        .hooks
                        .iter()
                        .any(|w| w.session() == session && w.request().id == request);
                    drop(state);
                    if waits {
                        self.answer_hook(session, &request, &answer)?;
                        return Ok(json!({}));
                    }
                    None
                }
            }
        };
        match tx {
            Some(tx) => call(&tx, |reply| Command::Answer(request, answer, reply)),
            None => self.ask(client, session, |reply| {
                Command::Answer(request, answer, reply)
            }),
        }
    }

    /// Sends `event` to every client that has the chat of `session` open.
    pub(super) fn chat_broadcast(&self, session: &str, event: Event) {
        let mut state = self.lock();
        if !state.chats.contains_key(session) {
            return;
        }
        if let Event::ChatState(chat) = &event {
            state.inbox.chat_state(session, &chat.requests);
            super::inbox::broadcast(&mut state);
        }
        let Some(entry) = state.chats.get(session) else {
            return;
        };
        let message = ServerMessage::Event(event);
        for viewer in &entry.viewers {
            send_to(&state, *viewer, message.clone());
        }
    }
}

fn call(
    tx: &Sender<Command>,
    command: impl FnOnce(Reply<Value>) -> Command,
) -> Result<Value, Failure> {
    let (reply, answer) = mpsc::channel();
    tx.send(command(reply))
        .map_err(|_| ("chat", "el chat se cerró".to_string()))?;
    answer
        .recv_timeout(ANSWER_LIMIT)
        .unwrap_or_else(|_| Err(("chat", "la sesión no respondió".into())))
}

/// The answers of the worker as JSON, for [`call`].
pub(super) fn menu_result(entries: Vec<titan_agent_core::chat::MenuEntry>) -> Value {
    serde_json::to_value(ChatMenuResult { entries }).unwrap_or(Value::Null)
}

pub(super) fn files_result(files: Vec<String>) -> Value {
    serde_json::to_value(ChatFilesResult { files }).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Config;
    use titan_agent_core::chat::RequestKind;

    fn hub() -> Arc<Hub> {
        Hub::new(Config {
            claude: "claude".into(),
            codex: "codex".into(),
            poll: Duration::from_secs(1),
            home: None,
            config_dir: None,
            hook_command: None,
        })
    }

    #[test]
    fn the_requests_of_a_chat_s_first_state_reach_the_inbox() {
        let hub = hub();
        let request = ChatRequest {
            id: "q1".into(),
            turn: "t1".into(),
            kind: RequestKind::Command {
                command: "ls".into(),
                cwd: None,
                reason: None,
            },
        };
        let snapshot = json!({"session": "cx:t", "items": [], "state": {"requests": [request]}});
        // A chat that is not open (any more) adds nothing.
        hub.snapshot_requests("cx:t", &snapshot);
        assert!(!hub.lock().inbox_line().contains("\"q1\""));
        hub.lock().chats.insert(
            "cx:t".into(),
            ChatEntry {
                viewers: HashSet::new(),
                tx: mpsc::channel().0,
                generation: 0,
            },
        );
        hub.snapshot_requests("cx:t", &snapshot);
        let line = hub.lock().inbox_line();
        assert!(line.contains("\"requests\""), "{line}");
        assert!(line.contains("\"q1\"") && line.contains("cx:t"), "{line}");
    }
}
