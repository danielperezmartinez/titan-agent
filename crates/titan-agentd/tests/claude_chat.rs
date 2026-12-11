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

use serde_json::{Value, json};
use support::{Client, Fake, WAIT};

const ID: &str = "s-claude-1";

struct Claude {
    fake: Fake,
    transcript: std::path::PathBuf,
}

fn agents(fake: &Fake, status: &str) {
    let project = fake.root.join("project");
    let list = json!([{"id": "abcd1234", "sessionId": ID, "cwd": project, "kind": "background",
                       "status": status, "name": "prueba"}]);
    fs::write(fake.root.join("agents.json"), list.to_string()).unwrap();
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
    agents(&fake, "idle");
    // `--resume <id> <text>` writes the prompt as Claude Code would and
    // waits, like the attached TUI, until Ctrl+Z.
    let script = r#"#!/bin/sh
if [ "$1" = agents ]; then cat "$FIXTURE_ROOT/agents.json"; exit 0; fi
if [ "$1" = --resume ]; then
    printf '%s\n' "$*" >> "$FIXTURE_ROOT/resume-calls"
    printf '{"type":"user","uuid":"sent-%s","message":{"content":"%s"}}\n' "$$" "$3" >> "$(cat "$FIXTURE_ROOT/tpath")"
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

#[test]
fn nothing_is_sent_while_claude_works() {
    let c = start();
    let mut client = c.fake.connect();
    open(&mut client);
    agents(&c.fake, "busy");
    client.state_with("working");
    let sent = client.request(
        "chat_send",
        json!({"session": format!("cl:{ID}"), "text": "Otra cosa"}),
    );
    assert_eq!(sent["error"]["code"], "busy", "{sent}");
    assert!(!c.fake.root.join("resume-calls").exists());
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

    let plan = json!({"session_id": ID, "hook_event_name": "PreToolUse",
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
        output["hookSpecificOutput"]["permissionDecisionReason"],
        "Más corto"
    );

    // A hook left waiting gets no decision when the chat closes.
    let mut left = hook(&c.fake, permission("Bash", json!({"command": "ls"})));
    client.event("chat_request");
    client.request("chat_close", json!({"session": format!("cl:{ID}")}));
    assert_eq!(hook_answer(&mut left), Value::Null);
}

#[test]
fn the_hook_command_decides_nothing_without_a_chat() {
    let c = start();
    let _client = c.fake.connect();
    let mut child = Command::new(env!("CARGO_BIN_EXE_titan-agentd"))
        .args(["hook", "--socket"])
        .arg(c.fake.root.join("agentd.sock"))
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
