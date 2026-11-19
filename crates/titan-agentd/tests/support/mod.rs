//! A daemon with a programmable fake Codex app-server, for the chat tests.
//!
//! [`Fake::start`] runs `titan-agentd` on its own socket with fake CLIs: the
//! fake `codex` says the shared daemon runs on `<root>/codex.sock`, where a
//! WebSocket server answers every request with a canned result (see
//! [`Fake::answer`]) and records it. One Codex thread exists: `thread`, in
//! the folder `<root>/project`, so the session `cx:<thread>` is known.
//! [`Fake::push`] sends a message (a notification or a request of the
//! server) to every connection that resumed a thread.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tungstenite::{Message, accept};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// How long the helpers wait for something before failing.
pub const WAIT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Shared {
    /// Every request received: `{"conn", "id", "method", "params"}`.
    calls: Mutex<Vec<Value>>,
    /// Canned results by method.
    results: Mutex<HashMap<String, Value>>,
    /// Canned error messages by method.
    errors: Mutex<HashMap<String, String>>,
    /// Messages to send, per connection.
    outbox: Mutex<HashMap<usize, VecDeque<Value>>>,
    /// Connections that called `thread/resume`.
    subscribed: Mutex<Vec<usize>>,
    /// Answers of the daemon to requests of the server: `{"id", "result" |
    /// "error"}`.
    responses: Mutex<Vec<Value>>,
}

pub struct Fake {
    pub root: PathBuf,
    pub thread: String,
    daemon: Child,
    stop: Arc<AtomicBool>,
    server: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
}

fn executable(path: &Path, contents: &str) {
    fs::write(path, contents).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The thread object of the fixture, as `thread/list` and `thread/read`
/// give it.
pub fn thread_object(id: &str, cwd: &Path, status: &str) -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    json!({
        "id": id, "cwd": cwd, "preview": "Chat fixture", "name": "chat fixture",
        "createdAt": now, "updatedAt": now, "source": "appServer",
        "status": {"type": status}, "modelProvider": "fixture", "model": "fixture-model",
        "cliVersion": "0.170.0", "path": null, "turns": []
    })
}

fn serve(stream: UnixStream, conn: usize, shared: Arc<Shared>, stop: Arc<AtomicBool>) {
    stream
        .set_read_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    let Ok(mut ws) = accept(stream) else { return };
    while !stop.load(Ordering::SeqCst) {
        let pending: Vec<Value> = shared
            .outbox
            .lock()
            .unwrap()
            .get_mut(&conn)
            .map(|queue| queue.drain(..).collect())
            .unwrap_or_default();
        for message in pending {
            if ws.send(Message::text(message.to_string())).is_err() {
                return;
            }
        }
        let text = match ws.read() {
            Ok(Message::Text(text)) => text.to_string(),
            Ok(Message::Close(_)) => return,
            Ok(_) => continue,
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => return,
        };
        let Ok(message) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // An answer to a request of the server.
            shared.responses.lock().unwrap().push(message);
            continue;
        };
        shared.calls.lock().unwrap().push(json!({
            "conn": conn, "id": message.get("id"), "method": method,
            "params": message.get("params").cloned().unwrap_or(Value::Null),
        }));
        if method == "thread/resume" {
            shared.subscribed.lock().unwrap().push(conn);
        }
        if method == "thread/unsubscribe" {
            shared.subscribed.lock().unwrap().retain(|c| *c != conn);
        }
        let Some(id) = message.get("id") else { continue };
        let answer = match shared.errors.lock().unwrap().get(method) {
            Some(error) => json!({"id": id, "error": {"code": -32600, "message": error}}),
            None => {
                let result = shared
                    .results
                    .lock()
                    .unwrap()
                    .get(method)
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                json!({"id": id, "result": result})
            }
        };
        if ws.send(Message::text(answer.to_string())).is_err() {
            return;
        }
    }
}

impl Fake {
    /// The daemon and the fake app-server, with the idle thread `thread`.
    pub fn start(thread: &str) -> Fake {
        let serial = NEXT.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("tta-chat-{}-{serial}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("project")).unwrap();
        let shared = Arc::new(Shared::default());
        let object = thread_object(thread, &root.join("project"), "idle");
        for (method, result) in [
            ("thread/loaded/list", json!({"data": [thread]})),
            ("thread/list", json!({"data": [object.clone()]})),
            ("thread/read", json!({"thread": object.clone()})),
            ("thread/resume", json!({"thread": object.clone()})),
            ("thread/turns/list", json!({"data": [], "nextCursor": null})),
            ("thread/queue/list", json!({"data": [], "nextCursor": null})),
        ] {
            shared
                .results
                .lock()
                .unwrap()
                .insert(method.into(), result);
        }
        let listener = UnixListener::bind(root.join("codex.sock")).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let (server_shared, server_stop) = (shared.clone(), stop.clone());
        let server = thread::spawn(move || {
            let mut workers = Vec::new();
            let mut conn = 0;
            while !server_stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        conn += 1;
                        let (shared, stop) = (server_shared.clone(), server_stop.clone());
                        let id = conn;
                        workers.push(thread::spawn(move || serve(stream, id, shared, stop)));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(e) => panic!("fake listener: {e}"),
                }
            }
            for worker in workers {
                let _ = worker.join();
            }
        });
        fs::write(
            root.join("version.json"),
            json!({"status": "running", "socketPath": root.join("codex.sock")}).to_string(),
        )
        .unwrap();
        executable(
            &root.join("claude"),
            "#!/bin/sh\nif [ \"$1\" = agents ]; then echo '[]'; fi\n",
        );
        executable(
            &root.join("codex"),
            r#"#!/bin/sh
if [ "$1" = app-server ] && [ "$2" = daemon ] && [ "$3" = version ]; then
    cat "$FIXTURE_ROOT/version.json"
else
    printf '%s\n' "$*" >> "$FIXTURE_ROOT/unexpected-cli"
    exit 1
fi
"#,
        );
        let daemon = Command::new(env!("CARGO_BIN_EXE_titan-agentd"))
            .env("TITAN_AGENTD_SOCKET", root.join("agentd.sock"))
            .env("TITAN_AGENTD_CLAUDE", root.join("claude"))
            .env("TITAN_AGENTD_CODEX", root.join("codex"))
            .env("TITAN_AGENTD_POLL_MS", "100")
            .env("FIXTURE_ROOT", &root)
            .env("HOME", &root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        Fake {
            root,
            thread: thread.to_string(),
            daemon,
            stop,
            server: Some(server),
            shared,
        }
    }

    /// The session key of the fixture's thread: `cx:<thread>`.
    pub fn session(&self) -> String {
        format!("cx:{}", self.thread)
    }

    /// From now on, `method` answers `result`.
    pub fn answer(&self, method: &str, result: Value) {
        self.shared
            .errors
            .lock()
            .unwrap()
            .remove(method);
        self.shared
            .results
            .lock()
            .unwrap()
            .insert(method.into(), result);
    }

    /// From now on, `method` answers a JSON-RPC error with `message`.
    pub fn fail(&self, method: &str, message: &str) {
        self.shared
            .errors
            .lock()
            .unwrap()
            .insert(method.into(), message.into());
    }

    /// Sends `message` to every connection that resumed a thread (and has
    /// not unsubscribed). Panics if there is none within [`WAIT`].
    pub fn push(&self, message: Value) {
        let deadline = Instant::now() + WAIT;
        loop {
            let subscribed = self.shared.subscribed.lock().unwrap().clone();
            if !subscribed.is_empty() {
                let mut outbox = self.shared.outbox.lock().unwrap();
                for conn in subscribed {
                    outbox.entry(conn).or_default().push_back(message.clone());
                }
                return;
            }
            assert!(Instant::now() < deadline, "nobody resumed a thread");
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// The `params` of every call of `method` so far, in order.
    pub fn calls(&self, method: &str) -> Vec<Value> {
        self.shared
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| call["method"] == method)
            .map(|call| call["params"].clone())
            .collect()
    }

    /// Waits (≤ [`WAIT`]) until `method` was called at least `n` times and
    /// returns the params of those calls. Panics on timeout.
    pub fn wait_calls(&self, method: &str, n: usize) -> Vec<Value> {
        let deadline = Instant::now() + WAIT;
        loop {
            let calls = self.calls(method);
            if calls.len() >= n {
                return calls;
            }
            assert!(
                Instant::now() < deadline,
                "{method} called {} times, expected {n}",
                calls.len()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits (≤ [`WAIT`]) for the daemon's answer to the server's request
    /// `id` (`{"id", "result" | "error"}`). Panics on timeout.
    pub fn wait_response(&self, id: Value) -> Value {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(found) = self
                .shared
                .responses
                .lock()
                .unwrap()
                .iter()
                .find(|r| r["id"] == id)
            {
                return found.clone();
            }
            assert!(Instant::now() < deadline, "no answer to request {id}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Every answer of the daemon to requests of the server so far.
    pub fn responses(&self) -> Vec<Value> {
        self.shared.responses.lock().unwrap().clone()
    }

    /// A client of the daemon, past `hello`.
    pub fn connect(&self) -> Client {
        let deadline = Instant::now() + WAIT;
        let stream = loop {
            if let Ok(stream) = UnixStream::connect(self.root.join("agentd.sock")) {
                break stream;
            }
            assert!(Instant::now() < deadline, "daemon socket deadline exceeded");
            thread::sleep(Duration::from_millis(20));
        };
        stream.set_read_timeout(Some(WAIT)).unwrap();
        let mut client = Client {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
            next_id: 1,
            kept: VecDeque::new(),
        };
        let hello = client.request("hello", json!({"protocol": 1, "client": "chat-test"}));
        assert_eq!(hello["result"]["protocol"], 1, "{hello}");
        client
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
        self.stop.store(true, Ordering::SeqCst);
        if let Some(server) = self.server.take() {
            let _ = server.join();
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// A client of the daemon (NDJSON over its socket).
pub struct Client {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    /// Events read while waiting for an answer.
    kept: VecDeque<Value>,
}

impl Client {
    fn read(&mut self) -> Value {
        let mut line = String::new();
        let read = self.reader.read_line(&mut line).expect("daemon line");
        assert!(read > 0, "the daemon closed the connection");
        serde_json::from_str(&line).unwrap()
    }

    /// Sends a request and returns the whole answer line (`{"id", "result"}`
    /// or `{"id", "error": {"code", "message"}}`). Events that arrive
    /// meanwhile are kept for [`Client::event`].
    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({"id": id, "method": method, "params": params}).to_string();
        writeln!(self.writer, "{line}").unwrap();
        loop {
            let message = self.read();
            if message.get("event").is_some() {
                self.kept.push_back(message);
            } else if message["id"] == id {
                return message;
            }
        }
    }

    /// The `params` of the next event called `name` (≤ [`WAIT`]); other
    /// events before it are dropped. Panics on timeout.
    pub fn event(&mut self, name: &str) -> Value {
        while let Some(message) = self.kept.pop_front() {
            if message["event"] == name {
                return message["params"].clone();
            }
        }
        let deadline = Instant::now() + WAIT;
        loop {
            assert!(Instant::now() < deadline, "no {name} event");
            let message = self.read();
            if message["event"] == name {
                return message["params"].clone();
            }
        }
    }

    /// The next `chat_state` (params) whose `status` is `status`.
    pub fn state_with(&mut self, status: &str) -> Value {
        loop {
            let state = self.event("chat_state");
            if state["status"] == status {
                return state;
            }
        }
    }
}
