//! The chat of a Claude Code session in the daemon (docs/Decisiones/
//! ADR-0012 §3): the transcript, `claude --resume` in a PTY, the hooks
//! and `titan-agentd hook`. A fake `claude` and a hand-written transcript.
#![cfg(unix)]

mod support;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use support::{Client, Fake, WAIT};

const ID: &str = "s-claude-1";

struct Claude {
    fake: Fake,
    transcript: std::path::PathBuf,
}

/// The session as `claude agents --json` lists it, with `fields` on top.
fn entry(fake: &Fake, fields: Value) {
    let mut session = json!({"id": "abcd1234", "pid": 1, "sessionId": ID,
                             "cwd": fake.root.join("project"), "kind": "background",
                             "name": "prueba"});
    for (key, value) in fields.as_object().unwrap() {
        session[key] = value.clone();
    }
    // With a rename: the daemon never reads half a list.
    let next = fake.root.join("agents.next");
    fs::write(&next, json!([session]).to_string()).unwrap();
    fs::rename(&next, fake.root.join("agents.json")).unwrap();
}

fn start() -> Claude {
    let fake = Fake::start("th-unused");
    let project = fake.root.join("project");
    let dir = fake
        .root
        .join(".claude/projects")
        .join(project.to_str().unwrap().replace(['/', '.'], "-"));
    fs::create_dir_all(&dir).unwrap();
    let transcript = dir.join(format!("{ID}.jsonl"));
    fs::write(
        &transcript,
        concat!(
            r#"{"type":"user","uuid":"u1","message":{"content":"Primera"}}"#,
            "\n",
            r#"{"type":"assistant","uuid":"a1","message":{"model":"claude-sample","content":[{"type":"text","text":"Respuesta"}]}}"#,
            "\n",
            r#"{"type":"system","subtype":"turn_duration"}"#,
            "\n"
        ),
    )
    .unwrap();
    fs::write(fake.root.join("tpath"), transcript.to_str().unwrap()).unwrap();
    entry(&fake, json!({"status": "idle"}));
    // `--resume <id> <text>` writes the prompt as Claude Code would and
    // waits, like the attached TUI, until Ctrl+Z.
    let script = r#"#!/bin/sh
# A text inside a JSON string.
escaped() { printf '%s\n' "$1" | sed 's/"/\\"/g' | awk '{printf "%s%s", gap, $0; gap="\\n"}'; }
if [ "$1" = agents ]; then cat "$FIXTURE_ROOT/agents.json"; exit 0; fi
if [ "$1" = --bg ]; then
    printf '%s\n' "$*" >> "$FIXTURE_ROOT/resume-calls"
    printf '{"type":"user","uuid":"woken-%s","message":{"content":"%s"}}\n' "$$" "$(escaped "$5")" >> "$(cat "$FIXTURE_ROOT/tpath")"
    echo 'backgrounded · abcd1234 · prueba'
    exit 0
fi
if [ "$1" = attach ]; then
    printf '%s\n' "$*" >> "$FIXTURE_ROOT/resume-calls"
    stty raw -echo
    key=$(dd bs=1 count=1 2>/dev/null | od -An -tx1 | tr -d ' ')
    [ "$key" = 1b ] && printf '{"type":"user","uuid":"stop","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}\n' >> "$(cat "$FIXTURE_ROOT/tpath")"
    if [ "$key" = 15 ]; then
        stty -raw icrnl -echo
        read -r line
        printf '%s\n' "$line" >> "$FIXTURE_ROOT/resume-calls"
        sed "s|prueba|${line#/rename }|" "$FIXTURE_ROOT/agents.json" > "$FIXTURE_ROOT/agents.new"
        mv "$FIXTURE_ROOT/agents.new" "$FIXTURE_ROOT/agents.json"
    fi
    exit 0
fi
if [ "$1" = --resume ]; then
    printf '%s\n' "$*" >> "$FIXTURE_ROOT/resume-calls"
    printf '{"type":"user","uuid":"sent-%s","message":{"content":"%s"}}\n' "$$" "$(escaped "$3")" >> "$(cat "$FIXTURE_ROOT/tpath")"
    trap 'exit 0' TSTP
    sleep 30 &
    wait
fi
"#;
    // Replaced with a rename: the daemon may be running the old one (writing
    // over it fails with «text file busy»).
    let next = fake.root.join("claude.next");
    fs::write(&next, script).unwrap();
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755)).unwrap();
    fs::rename(&next, fake.root.join("claude")).unwrap();
    Claude { fake, transcript }
}

/// `chat_open` once the daemon knows the session.
fn open(client: &mut Client) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        let answer = client.request("chat_open", json!({"session": format!("cl:{ID}")}));
        if answer.get("result").is_some() {
            return answer["result"].clone();
        }
        assert!(Instant::now() < deadline, "{answer}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// `chat_open` once the daemon knows that the session has no process: it may
/// have read the list before the test took the process out of it.
fn open_asleep(client: &mut Client) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        let snapshot = open(client);
        let detail = snapshot["state"]["detail"].as_str().unwrap_or_default();
        if detail.starts_with("en pausa") {
            return snapshot;
        }
        assert!(Instant::now() < deadline, "{snapshot}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A raw hook client: sends `input` as `titan-agentd hook` does.
fn hook(fake: &Fake, input: Value) -> BufReader<UnixStream> {
    let mut stream = UnixStream::connect(fake.root.join("agentd.sock")).unwrap();
    stream.set_read_timeout(Some(WAIT)).unwrap();
    let hello = json!({"id": 1, "method": "hello",
                       "params": {"protocol": 1, "client": "titan-agentd hook"}});
    let call = json!({"id": 2, "method": "hook", "params": {"input": input}});
    writeln!(stream, "{hello}\n{call}").unwrap();
    BufReader::new(stream)
}

fn hook_answer(reader: &mut BufReader<UnixStream>) -> Value {
    loop {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0, "hook closed");
        let message: Value = serde_json::from_str(&line).unwrap();
        if message["id"] == 2 {
            return message["result"]["output"].clone();
        }
    }
}

fn permission(tool: &str, input: Value) -> Value {
    json!({"session_id": ID, "cwd": "/w", "hook_event_name": "PermissionRequest",
           "tool_name": tool, "tool_input": input, "permission_suggestions": []})
}

#[test]
fn the_transcript_is_the_chat_and_a_message_goes_by_resume() {
    let c = start();
    let mut client = c.fake.connect();
    let snapshot = open(&mut client);
    let items = snapshot["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{snapshot}");
    assert_eq!(items[0]["kind"], "user");
    assert_eq!(items[1]["text"], "Respuesta");
    assert_eq!(snapshot["state"]["status"], "idle");

    let sent = client.request(
        "chat_send",
        json!({"session": format!("cl:{ID}"), "text": "Di hola"}),
    );
    assert_eq!(sent["result"]["outcome"], "started", "{sent}");
    let calls = fs::read_to_string(c.fake.root.join("resume-calls")).unwrap();
    assert_eq!(calls.trim(), format!("--resume {ID} Di hola"));
    let item = client.event("chat_item");
    assert_eq!(item["item"]["text"], "Di hola");

    // A slash command goes to the terminal, never by `--resume`.
    let slash = client.request(
        "chat_send",
        json!({"session": format!("cl:{ID}"), "text": "/compact"}),
    );
    assert_eq!(slash["error"]["code"], "unsupported", "{slash}");

    // New lines of the transcript reach the chat.
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&c.transcript)
        .unwrap();
    writeln!(
        file,
        r#"{{"type":"assistant","uuid":"a2","message":{{"content":[{{"type":"text","text":"Hola"}}]}}}}"#
    )
    .unwrap();
    loop {
        let item = client.event("chat_item");
        if item["item"]["text"] == "Hola" {
            break;
        }
    }
}

/// `chat_send` of `text`.
fn send(client: &mut Client, text: &str) -> Value {
    client.request(
        "chat_send",
        json!({"session": format!("cl:{ID}"), "text": text}),
    )
}

fn calls(c: &Claude) -> Vec<String> {
    fs::read_to_string(c.fake.root.join("resume-calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_chat_goes_on_after_every_turn() {
    // A live session is `done` or `blocked` once its turn ends.
    for state in ["done", "blocked", "working"] {
        let c = start();
        entry(&c.fake, json!({"status": "idle", "state": state}));
        let mut client = c.fake.connect();
        let snapshot = open(&mut client);
        assert_eq!(snapshot["state"]["status"], "idle", "{state}: {snapshot}");
        assert!(snapshot["state"]["detail"].is_null(), "{state}: {snapshot}");
        let sent = send(&mut client, "Sigue");
        assert_eq!(sent["result"]["outcome"], "started", "{state}: {sent}");
        assert_eq!(calls(&c), [format!("--resume {ID} Sigue")]);
    }
}

#[test]
fn a_message_goes_in_while_claude_works_but_not_in_a_dialog() {
    let c = start();
    let mut client = c.fake.connect();
    open(&mut client);
    entry(&c.fake, json!({"status": "busy", "state": "working"}));
    client.state_with("working");
    let sent = send(&mut client, "Otra cosa");
    assert_eq!(sent["result"]["outcome"], "queued", "{sent}");
    assert_eq!(calls(&c).len(), 1);

    entry(
        &c.fake,
        json!({"status": "waiting", "state": "blocked", "waitingFor": "input needed"}),
    );
    client.state_with("waiting");
    let sent = send(&mut client, "Y otra");
    assert_eq!(sent["error"]["code"], "busy", "{sent}");
    assert_eq!(calls(&c).len(), 1);
}

#[test]
fn a_message_wakes_a_session_without_a_process() {
    let c = start();
    entry(
        &c.fake,
        json!({"pid": null, "status": null, "state": "blocked"}),
    );
    let mut client = c.fake.connect();
    let snapshot = open_asleep(&mut client);
    assert_eq!(snapshot["state"]["status"], "idle", "{snapshot}");
    let sent = send(&mut client, "-Despierta");
    assert_eq!(sent["result"]["outcome"], "started", "{sent}");
    assert_eq!(calls(&c), [format!("--bg --resume {ID} -- -Despierta")]);
    let item = client.event("chat_item");
    assert_eq!(item["item"]["text"], "-Despierta");
}

fn rename(client: &mut Client, name: &str) -> Value {
    client.request(
        "session_rename",
        json!({"session": format!("cl:{ID}"), "name": name}),
    )
}

#[test]
fn a_running_session_is_renamed_in_its_terminal() {
    let c = start();
    let mut client = c.fake.connect();
    open(&mut client);
    let renamed = rename(&mut client, " Otro\nnombre ");
    assert!(renamed.get("result").is_some(), "{renamed}");
    assert_eq!(calls(&c), ["attach abcd1234", "/rename Otro nombre"]);
    assert_eq!(rename(&mut client, " ")["error"]["code"], "bad_name");

    // In a dialog the keys would answer it.
    entry(
        &c.fake,
        json!({"status": "waiting", "state": "blocked", "waitingFor": "input needed"}),
    );
    client.state_with("waiting");
    assert_eq!(rename(&mut client, "Más")["error"]["code"], "busy");
    assert_eq!(calls(&c).len(), 2);
}

#[test]
fn a_session_without_a_process_is_renamed_as_it_wakes() {
    let c = start();
    entry(
        &c.fake,
        json!({"pid": null, "status": null, "state": "blocked"}),
    );
    let mut client = c.fake.connect();
    open_asleep(&mut client);
    let renamed = rename(&mut client, "Dormida");
    assert!(renamed.get("result").is_some(), "{renamed}");
    assert_eq!(
        calls(&c),
        [format!("--bg --resume {ID} -- /rename Dormida")]
    );
}

#[test]
fn esc_stops_the_turn() {
    let c = start();
    entry(&c.fake, json!({"status": "busy", "state": "working"}));
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(&c.transcript)
        .unwrap();
    writeln!(
        file,
        r#"{{"type":"user","uuid":"u2","message":{{"content":"Larga"}}}}"#
    )
    .unwrap();
    let mut client = c.fake.connect();
    open(&mut client);
    client.state_with("working");
    let stopped = client.request("chat_interrupt", json!({"session": format!("cl:{ID}")}));
    assert!(stopped.get("result").is_some(), "{stopped}");
    assert_eq!(calls(&c), ["attach abcd1234"]);
    let note = client.event("chat_item");
    assert_eq!(note["item"]["text"], "turno detenido");
}

#[test]
fn a_transcript_that_moves_is_followed() {
    let c = start();
    let mut client = c.fake.connect();
    open(&mut client);
    let moved = c.fake.root.join(".claude/projects/-otra-carpeta");
    fs::create_dir_all(&moved).unwrap();
    let path = moved.join(format!("{ID}.jsonl"));
    fs::rename(&c.transcript, &path).unwrap();
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(
        file,
        r#"{{"type":"assistant","uuid":"a9","message":{{"content":[{{"type":"text","text":"Desde la worktree"}}]}}}}"#
    )
    .unwrap();
    let item = client.event("chat_item");
    assert_eq!(item["item"]["text"], "Desde la worktree");
}

#[test]
fn hooks_wait_for_the_chat_and_carry_the_answer() {
    let c = start();
    let mut client = c.fake.connect();
    open(&mut client);

    let mut bash = hook(&c.fake, permission("Bash", json!({"command": "rm a.txt"})));
    let request = client.event("chat_request");
    assert_eq!(request["request"]["kind"], "command");
    assert_eq!(request["request"]["command"], "rm a.txt");
    client.state_with("waiting");
    let id = request["request"]["id"].as_str().unwrap().to_string();
    let answered = client.request(
        "chat_answer",
        json!({"session": format!("cl:{ID}"), "request": id, "answer": {"kind": "allow"}}),
    );
    assert!(answered.get("result").is_some(), "{answered}");
    let output = hook_answer(&mut bash);
    assert_eq!(
        output["hookSpecificOutput"]["decision"]["behavior"],
        "allow"
    );

    let plan = json!({"session_id": ID, "hook_event_name": "PermissionRequest",
                      "tool_name": "ExitPlanMode", "tool_input": {"plan": "1. Paso"}});
    let mut waiting = hook(&c.fake, plan);
    let request = client.event("chat_request");
    assert_eq!(request["request"]["kind"], "plan");
    let id = request["request"]["id"].as_str().unwrap().to_string();
    client.request(
        "chat_answer",
        json!({"session": format!("cl:{ID}"), "request": id,
               "answer": {"kind": "reject", "reason": "Más corto"}}),
    );
    let output = hook_answer(&mut waiting);
    assert_eq!(
        output["hookSpecificOutput"]["decision"]["message"],
        "Más corto"
    );
}

#[test]
fn a_request_waits_with_its_chat_closed() {
    let c = start();
    entry(&c.fake, json!({"status": "waiting", "state": "blocked"}));
    let mut client = c.fake.connect();
    open(&mut client);
    let key = format!("cl:{ID}");
    let mut bash = hook(&c.fake, permission("Bash", json!({"command": "ls"})));
    let id = client.event("chat_request")["request"]["id"].clone();
    client.request("chat_close", json!({"session": key}));
    // Longer than the list is given to show the dialog.
    std::thread::sleep(Duration::from_secs(7));
    let snapshot = open(&mut client);
    assert_eq!(snapshot["state"]["status"], "waiting");
    assert_eq!(snapshot["state"]["requests"][0]["id"], id);
    let answered = client.request(
        "chat_answer",
        json!({"session": key, "request": id, "answer": {"kind": "deny"}}),
    );
    assert!(answered.get("result").is_some(), "{answered}");
    assert_eq!(
        hook_answer(&mut bash)["hookSpecificOutput"]["decision"]["behavior"],
        "deny"
    );
}

#[test]
fn a_request_answered_in_the_terminal_goes_away() {
    let c = start();
    entry(&c.fake, json!({"status": "waiting", "state": "blocked"}));
    let mut client = c.fake.connect();
    open(&mut client);
    let mut bash = hook(&c.fake, permission("Bash", json!({"command": "ls"})));
    client.state_with("waiting");
    entry(&c.fake, json!({"status": "idle", "state": "done"}));
    assert_eq!(hook_answer(&mut bash), Value::Null);
    client.state_with("idle");
}

#[test]
fn the_hook_command_decides_nothing_without_a_daemon() {
    let c = start();
    let mut child = Command::new(env!("CARGO_BIN_EXE_titan-agentd"))
        .args(["hook", "--socket"])
        .arg(c.fake.root.join("no-daemon.sock"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let input = permission("Bash", json!({"command": "ls"}));
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(
        out.stdout.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// Keeps an image in the daemon; `(name, path)`.
fn keep(client: &mut Client, bytes: &[u8]) -> (String, String) {
    let added = client.request("image_add", json!({"data": STANDARD.encode(bytes)}));
    let text = |key: &str| added["result"][key].as_str().unwrap().to_string();
    (text("name"), text("path"))
}

#[test]
fn images_are_kept_and_go_mentioned_in_the_message() {
    let claude = start();
    let mut client = claude.fake.connect();
    open(&mut client);
    let session = format!("cl:{ID}");
    let bytes = b"\x89PNG\r\n\x1a\nsample";
    let (name, path) = keep(&mut client, bytes);
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let file = std::path::Path::new(&path);
    assert_eq!((mode(file), mode(file.parent().unwrap())), (0o600, 0o700));
    // The same image is the same file.
    assert_eq!(keep(&mut client, bytes), (name.clone(), path.clone()));
    let got = client.request("image_get", json!({"name": name}));
    assert_eq!(got["result"]["data"], STANDARD.encode(bytes));

    let bad = client.request("image_add", json!({"data": STANDARD.encode("<svg/>")}));
    assert_eq!(bad["error"]["code"], "bad_image");
    for name in ["../projects.json", "projects.json"] {
        let refused = client.request("image_get", json!({"name": name}));
        assert_eq!(refused["error"]["code"], "not_found");
    }
    let unknown = client.request(
        "chat_send",
        json!({"session": session, "text": "x", "images": ["../projects.json"]}),
    );
    assert_eq!(unknown["error"]["code"], "not_found");

    let calls = claude.fake.root.join("resume-calls");
    let sent = client.request(
        "chat_send",
        json!({"session": session, "text": "mira", "images": [name]}),
    );
    assert_eq!(sent["result"]["outcome"], "started", "{sent}");
    let call = fs::read_to_string(&calls).unwrap();
    assert_eq!(call, format!("--resume {ID} mira\n\n@\"{path}\"\n"));
    let item = client.event("chat_item")["item"].clone();
    assert_eq!(
        (item["text"].clone(), item["images"].clone()),
        (json!("mira"), json!([name]))
    );
    // Without text, and to a session that has no process.
    entry(&claude.fake, json!({"status": "idle", "pid": null}));
    // The turn ends: while it is open, a sent message counts as work for as
    // long as `WAIT`.
    let mut transcript = fs::OpenOptions::new()
        .append(true)
        .open(&claude.transcript)
        .unwrap();
    writeln!(
        transcript,
        r#"{{"type":"system","subtype":"turn_duration"}}"#
    )
    .unwrap();
    open_asleep(&mut client);
    let woken = client.request(
        "chat_send",
        json!({"session": session, "text": "", "images": [name]}),
    );
    assert!(woken.get("result").is_some(), "{woken}");
    let call = fs::read_to_string(&calls).unwrap();
    assert!(
        call.ends_with(&format!("--bg --resume {ID} -- @\"{path}\"\n")),
        "{call}"
    );
}

#[test]
fn the_same_dialog_through_two_hooks_is_one_request_with_one_answer() {
    let c = start();
    let mut client = c.fake.connect();
    open(&mut client);
    let input = permission("Bash", json!({"command": "rm b.txt"}));
    // The session's own hook and the one of the user's settings.
    let mut own = hook(&c.fake, input.clone());
    let request = client.event("chat_request");
    let mut global = hook(&c.fake, input);
    std::thread::sleep(Duration::from_millis(300));
    let snapshot = open(&mut client);
    assert_eq!(snapshot["state"]["requests"].as_array().unwrap().len(), 1);
    let id = request["request"]["id"].clone();
    client.request(
        "chat_answer",
        json!({"session": format!("cl:{ID}"), "request": id, "answer": {"kind": "deny"}}),
    );
    for reader in [&mut own, &mut global] {
        assert_eq!(
            hook_answer(reader)["hookSpecificOutput"]["decision"]["behavior"],
            "deny"
        );
    }
}

#[test]
fn a_session_launched_by_another_hangs_from_it() {
    let c = start();
    let project = c.fake.root.join("project");
    let sessions = json!([
        {"id": "aaaa0001", "pid": 1, "sessionId": "mother-1", "cwd": project,
         "kind": "background", "name": "madre", "status": "idle"},
        {"id": "bbbb0002", "pid": 2, "sessionId": "child-2", "cwd": project,
         "kind": "background", "name": "hija", "status": "busy"}]);
    let next = c.fake.root.join("agents.next");
    fs::write(&next, sessions.to_string()).unwrap();
    fs::rename(&next, c.fake.root.join("agents.json")).unwrap();
    let daemon = c.fake.root.join(".claude/daemon");
    fs::create_dir_all(&daemon).unwrap();
    fs::write(
        daemon.join("roster.json"),
        json!({"proto": 1, "workers": {
            "bbbb0002": {"sessionId": "child-2", "rvAuth": "fixture-key",
                "dispatch": {"env": {"CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS": "mother-1"}}},
            "aaaa0001": {"sessionId": "mother-1",
                "dispatch": {"env": {"CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS": ","}}}}})
        .to_string(),
    )
    .unwrap();
    let mut client = c.fake.connect();
    client.request("subscribe", json!(null));
    let deadline = Instant::now() + WAIT;
    loop {
        let event = client.event("sessions");
        let list = event["sessions"].as_array().unwrap();
        let parent = |key: &str| {
            list.iter()
                .find(|s| s["key"] == key)
                .map(|s| s["parent"].clone())
        };
        if parent("cl:child-2") == Some(json!("cl:mother-1")) {
            assert_eq!(parent("cl:mother-1"), Some(Value::Null));
            break;
        }
        assert!(Instant::now() < deadline, "{event}");
    }
}

#[test]
fn the_hook_for_every_session_goes_into_the_settings_and_out_again() {
    let c = start();
    let path = c.fake.root.join(".claude/settings.json");
    fs::write(
        &path,
        json!({"model": "opus", "hooks": {"Stop": [{"hooks": [
            {"type": "command", "command": "notify"}]}]}})
        .to_string(),
    )
    .unwrap();
    let mut client = c.fake.connect();
    let state = |answer: Value| answer["result"]["state"].clone();
    assert_eq!(state(client.request("claude_hook", json!({}))), "off");
    assert_eq!(
        state(client.request("claude_hook", json!({"enable": true}))),
        "ours"
    );
    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.find("model") < text.find("hooks"),
        "the order stays: {text}"
    );
    let settings: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(settings["model"], "opus");
    assert_eq!(
        settings["hooks"]["Stop"][0]["hooks"][0]["command"],
        "notify"
    );
    let command = settings["hooks"]["PermissionRequest"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(command.contains("titan-agentd") && command.contains(" hook --socket "));
    assert_eq!(
        state(client.request("claude_hook", json!({"enable": false}))),
        "off"
    );
    let settings: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        settings,
        json!({"model": "opus", "hooks": {"Stop": [{"hooks": [
            {"type": "command", "command": "notify"}]}]}})
    );
}
