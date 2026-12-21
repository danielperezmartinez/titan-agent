#![cfg(unix)]
mod support;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use support::{Client, Fake, WAIT};
use titan_agent_core::protocol::PendingRequest;
const ID: &str = "s-claude-1";

struct Claude {
    fake: Fake,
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
    Claude { fake }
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
fn subscribed_inbox_answers_hooks_without_opening_the_chat() {
    let c = start();
    let mut client = c.fake.connect();
    let subscribed = client.request("subscribe", json!(null));
    assert!(subscribed.get("result").is_some(), "{subscribed}");
    client.event("sessions");
    assert_eq!(client.event("requests")["requests"], json!([]));
    let before = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let mut reader = hook(&c.fake, permission("Bash", json!({"command":"ls"})));
    let event = client.event("requests");
    let requests: Vec<PendingRequest> = serde_json::from_value(event["requests"].clone()).unwrap();
    assert_eq!(requests.len(), 1);
    let item = &requests[0];
    assert_eq!(item.session, format!("cl:{ID}"));
    assert_eq!(event["requests"][0]["request"]["kind"], "command");
    assert_eq!(event["requests"][0]["request"]["command"], "ls");
    let after = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    assert!((before..=after).contains(&item.since_ms));
    // A second subscriber receives the same first-seen timestamp.
    let mut observer = c.fake.connect();
    observer.request("subscribe", json!(null));
    observer.event("sessions");
    assert_eq!(observer.event("requests"), event);
    let answer = client.request(
        "chat_answer",
        json!({"session":item.session,"request":item.request.id,"answer":{"kind":"allow"}}),
    );
    assert_eq!(answer["result"], json!({}), "{answer}");
    assert_eq!(
        hook_answer(&mut reader)["hookSpecificOutput"]["decision"]["behavior"],
        "allow"
    );
    assert_eq!(client.event("requests")["requests"], json!([]));
    assert_eq!(observer.event("requests")["requests"], json!([]));
    let missing = client.request(
        "chat_answer",
        json!({"session":format!("cl:{ID}"),"request":"missing-fixture","answer":{"kind":"deny"}}),
    );
    assert_eq!(missing["error"]["code"], "chat_closed");

    // Another client owns the chat; the inbox client can still answer.
    open(&mut observer);
    let mut reader = hook(
        &c.fake,
        permission("Bash", json!({"command":"echo fixture"})),
    );
    let event = client.event("requests");
    let id = &event["requests"][0]["request"]["id"];
    let answer = client.request(
        "chat_answer",
        json!({"session":format!("cl:{ID}"),"request":id,"answer":{"kind":"deny"}}),
    );
    assert_eq!(answer["result"], json!({}), "{answer}");
    assert_eq!(
        hook_answer(&mut reader)["hookSpecificOutput"]["decision"]["behavior"],
        "deny"
    );
    assert_eq!(client.event("requests")["requests"], json!([]));
}
