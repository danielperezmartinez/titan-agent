//! Archiving, restoring and resuming sessions (docs/Decisiones/ADR-0021 and
//! ADR-0025) with fake CLIs: what each one is asked and what the window is
//! told.
#![cfg(unix)]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

use serde_json::{Value, json};
use support::{Client, Fake, WAIT};

const KEY: &str = "cl:s-1";

/// The fake `claude`, which lists like `claude agents --json --all`: `rm`
/// takes the session out of the list or, if `<root>/dirty` exists, leaves it
/// there stopped and without a process, as Claude Code does with a session
/// it stops and keeps. `--bg --resume` puts it back.
fn claude(fake: &Fake, status: &str) {
    let session = json!([{"id": "abcd1234", "pid": 1, "sessionId": "s-1",
        "cwd": fake.root.join("gone"), "kind": "background", "name": "prueba",
        "state": "working", "status": status}]);
    let stopped = json!([{"id": "abcd1234", "sessionId": "s-1",
        "cwd": fake.root.join("gone"), "kind": "background", "name": "prueba",
        "state": "stopped", "startedAt": 1_000}]);
    fs::write(fake.root.join("full.json"), session.to_string()).unwrap();
    fs::write(fake.root.join("stopped.json"), stopped.to_string()).unwrap();
    fs::write(fake.root.join("agents.json"), session.to_string()).unwrap();
    let script = r#"#!/bin/sh
cd "$FIXTURE_ROOT"
if [ "$1" = agents ]; then
    [ "$3" = --all ] || exit 3
    cat agents.json
    exit 0
fi
printf '%s\n' "$*" >> cli-calls
if [ "$1" = rm ]; then
    if [ -e dirty ]; then
        cp stopped.json next.json && mv next.json agents.json
        echo "kept $2 — its worktree is still at “/p/w”" >&2
        echo "  The worktree has uncommitted changes. Deleting it would lose them." >&2
        exit 1
    fi
    echo '[]' > next.json && mv next.json agents.json
    echo "removed $2"
fi
if [ "$1" = --bg ]; then
    cp full.json next.json && mv next.json agents.json
    echo 'backgrounded · abcd1234 (idle — send a prompt to start)'
fi
"#;
    let next = fake.root.join("claude.next");
    fs::write(&next, script).unwrap();
    fs::set_permissions(&next, fs::Permissions::from_mode(0o755)).unwrap();
    fs::rename(&next, fake.root.join("claude")).unwrap();
}

/// The keys and states of `session_history`.
fn history(client: &mut Client) -> Vec<(String, String)> {
    let answer = client.request("session_history", Value::Null);
    answer["result"]["sessions"]
        .as_array()
        .unwrap_or_else(|| panic!("{answer}"))
        .iter()
        .map(|p| {
            let key = p["session"]["key"].as_str().unwrap_or_default();
            (
                key.to_string(),
                p["state"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// The next snapshot that meets `wanted`.
fn snapshot(client: &mut Client, wanted: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + WAIT;
    loop {
        let event = client.event("sessions");
        if wanted(&event) {
            return event;
        }
        assert!(Instant::now() < deadline, "last snapshot: {event}");
    }
}

fn lists(event: &Value, key: &str) -> bool {
    event["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["key"] == key)
}

fn calls(fake: &Fake) -> Vec<String> {
    fs::read_to_string(fake.root.join("cli-calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_claude_session_is_archived_and_restored() {
    let fake = Fake::start("th-archive-1");
    claude(&fake, "idle");
    let mut client = fake.connect();
    client.request("subscribe", Value::Null);
    snapshot(&mut client, |e| lists(e, KEY));

    let done = client.request("session_archive", json!({"session": KEY}));
    assert!(done.get("result").is_some(), "{done}");
    let after = snapshot(&mut client, |e| !lists(e, KEY));
    assert_eq!(after["archived"][0]["key"], KEY);
    assert_eq!(after["archived"][0]["name"], "prueba");
    let file = find(&fake, "archived.json").expect("the archive is on disk");
    assert!(fs::read_to_string(file).unwrap().contains(KEY));

    // Its folder is gone: it comes back in the project's. Here that is also
    // gone, so it is refused and stays archived.
    let refused = client.request("session_restore", json!({"session": KEY}));
    assert_eq!(refused["error"]["code"], "restore_failed", "{refused}");
    fs::create_dir_all(fake.root.join("gone")).unwrap();
    let back = client.request("session_restore", json!({"session": KEY}));
    assert!(back.get("result").is_some(), "{back}");
    let after = snapshot(&mut client, |e| lists(e, KEY));
    assert!(after.get("archived").is_none(), "{after}");
    assert_eq!(calls(&fake), ["rm abcd1234", "--bg --resume s-1"]);
    let again = client.request("session_restore", json!({"session": KEY}));
    assert_eq!(again["error"]["code"], "unknown_session");
}

fn find(fake: &Fake, name: &str) -> Option<std::path::PathBuf> {
    let mut folders = vec![fake.root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).ok()?.flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
            } else if entry.file_name() == name {
                return Some(entry.path());
            }
        }
    }
    None
}

#[test]
fn a_session_that_works_or_has_unsaved_work_stays() {
    let fake = Fake::start("th-archive-2");
    claude(&fake, "busy");
    let mut client = fake.connect();
    client.request("subscribe", Value::Null);
    snapshot(&mut client, |e| lists(e, KEY));
    let busy = client.request("session_archive", json!({"session": KEY}));
    assert_eq!(busy["error"]["code"], "busy");
    assert!(calls(&fake).is_empty());

    fs::write(fake.root.join("dirty"), "").unwrap();
    let kept = client.request("session_archive", json!({"session": KEY, "stop": true}));
    assert_eq!(kept["error"]["code"], "archive_failed");
    let text = kept["error"]["message"].as_str().unwrap();
    assert!(text.contains("sin commit"), "{text}");
    assert!(
        find(&fake, "archived.json")
            .is_none_or(|f| { archive_of(&f)["sessions"].as_array().unwrap().is_empty() })
    );

    // Claude Code stopped it and keeps it: it is in the history, stopped,
    // and is archived from there once its work is safe.
    snapshot(&mut client, |e| !lists(e, KEY));
    let deadline = Instant::now() + WAIT;
    while history(&mut client) != [(KEY.to_string(), "stopped".to_string())] {
        assert!(Instant::now() < deadline, "{:?}", history(&mut client));
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    fs::remove_file(fake.root.join("dirty")).unwrap();
    let done = client.request("session_archive", json!({"session": KEY}));
    assert!(done.get("result").is_some(), "{done}");
    let after = snapshot(&mut client, |e| e["archived"][0]["key"] == KEY);
    assert!(!lists(&after, KEY));
    assert!(history(&mut client).is_empty());
    assert_eq!(calls(&fake), ["rm abcd1234", "rm abcd1234"]);
}

#[test]
fn a_stopped_session_is_resumed_from_the_history() {
    let fake = Fake::start("th-archive-4");
    claude(&fake, "idle");
    fs::copy(
        fake.root.join("stopped.json"),
        fake.root.join("agents.json"),
    )
    .unwrap();
    let mut client = fake.connect();
    client.request("subscribe", Value::Null);
    let deadline = Instant::now() + WAIT;
    while history(&mut client).is_empty() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // A Codex thread is resumed by writing to it.
    let codex = client.request("session_resume", json!({"session": "cx:th-archive-4"}));
    assert_ne!(codex["error"]["code"], Value::Null, "{codex}");
    // Its folder is gone, and so is its project's.
    let refused = client.request("session_resume", json!({"session": KEY}));
    assert_eq!(refused["error"]["code"], "resume_failed", "{refused}");
    fs::create_dir_all(fake.root.join("gone")).unwrap();
    let back = client.request("session_resume", json!({"session": KEY}));
    assert!(back.get("result").is_some(), "{back}");
    snapshot(&mut client, |e| lists(e, KEY));
    assert!(history(&mut client).iter().all(|(key, _)| key != KEY));
    assert_eq!(calls(&fake), ["--bg --resume s-1"]);
}

fn archive_of(file: &std::path::Path) -> Value {
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn a_codex_thread_is_archived_and_restored() {
    let fake = Fake::start("th-archive-3");
    let key = fake.session();
    let mut client = fake.connect();
    client.request("subscribe", Value::Null);
    snapshot(&mut client, |e| lists(e, &key));
    // Codex still lists it for a while: it is hidden all the same.
    let done = client.request("session_archive", json!({"session": key}));
    assert!(done.get("result").is_some(), "{done}");
    let after = snapshot(&mut client, |e| !lists(e, &key));
    assert_eq!(after["archived"][0]["agent"], "codex");
    assert_eq!(
        fake.calls("thread/archive"),
        [json!({"threadId": "th-archive-3"})]
    );
    let back = client.request("session_restore", json!({"session": key}));
    assert!(back.get("result").is_some(), "{back}");
    assert_eq!(fake.calls("thread/unarchive").len(), 1);
    snapshot(&mut client, |e| lists(e, &key));
}

#[test]
fn the_context_of_a_codex_thread_comes_with_its_chat() {
    let fake = Fake::start("th-context");
    let key = fake.session();
    let mut client = fake.connect();
    client.request("subscribe", Value::Null);
    snapshot(&mut client, |e| lists(e, &key));
    client.request("chat_open", json!({"session": key}));
    fake.push(json!({"method": "thread/tokenUsage/updated", "params": {
        "threadId": "th-context", "turnId": "t", "tokenUsage": {
            "last": {"totalTokens": 19_012}, "total": {"totalTokens": 90_000},
            "modelContextWindow": 258_400}}}));
    let has = |e: &Value| {
        e["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["facts"]["context"] == json!({"used": 19_012, "window": 258_400}))
    };
    snapshot(&mut client, has);
}
