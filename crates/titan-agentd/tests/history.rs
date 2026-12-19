//! The history of the sessions (docs/Decisiones/ADR-0025) with fake CLIs:
//! the past ones of Claude Code come from `claude agents --json --all`,
//! Codex's from `thread/list` page by page, and the active ones are not in
//! it.
#![cfg(unix)]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::{Fake, WAIT, thread_object};

/// The answer of `session_history` once it has `count` sessions.
fn history(client: &mut support::Client, count: usize) -> Vec<Value> {
    let deadline = Instant::now() + WAIT;
    loop {
        let answer = client.request("session_history", Value::Null);
        let sessions = answer["result"]["sessions"].as_array().cloned();
        let sessions = sessions.unwrap_or_else(|| panic!("{answer}"));
        if sessions.len() == count {
            return sessions;
        }
        assert!(Instant::now() < deadline, "{answer}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_history_has_the_past_sessions_of_both_clis() {
    let fake = Fake::start("th-live");
    // Claude Code: one active, one stopped with its transcript, one done.
    let project = fake.root.join("project");
    let agents = json!([
        {"id": "a1", "sessionId": "s-live", "pid": 1, "cwd": project, "kind": "background",
         "name": "viva", "state": "working", "status": "busy"},
        {"id": "a2", "sessionId": "s-stop", "cwd": project, "kind": "background",
         "name": "detenida", "state": "stopped", "startedAt": 1_000},
        {"id": "a3", "sessionId": "s-done", "cwd": project, "kind": "background",
         "name": "hecha", "state": "done", "startedAt": 2_000}
    ]);
    fs::write(fake.root.join("agents.json"), agents.to_string()).unwrap();
    let folder = project.to_string_lossy().replace(['/', '.'], "-");
    let transcripts = fake.root.join(".claude/projects").join(folder);
    fs::create_dir_all(&transcripts).unwrap();
    let line = json!({"type": "user", "uuid": "u1", "timestamp": "2026-12-18T10:00:00Z",
        "message": {"role": "user", "content": "Arregla el parpadeo del mapa"}});
    fs::write(transcripts.join("s-stop.jsonl"), format!("{line}\n")).unwrap();
    let claude = fake.root.join("claude");
    fs::write(
        &claude,
        "#!/bin/sh\n[ \"$1 $2 $3\" = 'agents --json --all' ] && cat \"$FIXTURE_ROOT/agents.json\"\n",
    )
    .unwrap();
    fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    // Codex: the live thread and an old one at rest, in two pages.
    let mut old = thread_object("th-old", &project, "notLoaded");
    old["updatedAt"] = json!(1_700_000_000);
    old["preview"] = json!("Escribe los tests del importador");
    fake.answer(
        "thread/list",
        json!({"data": [thread_object("th-live", &project, "idle"), old], "nextCursor": null}),
    );

    let mut client = fake.connect();
    client.request("subscribe", Value::Null);
    let sessions = history(&mut client, 3);
    let keys: Vec<_> = sessions
        .iter()
        .map(|p| p["session"]["key"].clone())
        .collect();
    // The most recent first: the stopped one by its transcript (today).
    assert_eq!(
        keys,
        [json!("cl:s-stop"), json!("cx:th-old"), json!("cl:s-done")]
    );
    assert_eq!(sessions[0]["state"], "stopped");
    assert_eq!(sessions[0]["prompt"], "Arregla el parpadeo del mapa");
    assert_eq!(sessions[1]["state"], "finished");
    assert_eq!(sessions[1]["last_ms"], 1_700_000_000_000_i64);
    assert_eq!(sessions[1]["prompt"], "Escribe los tests del importador");
    assert_eq!(
        sessions[2]["session"]["state"],
        json!({"finished": {"failed": false}})
    );

    // A past session opens its chat, which a message wakes.
    let open = client.request("chat_open", json!({"session": "cl:s-stop"}));
    assert_eq!(
        open["result"]["items"][0]["text"], "Arregla el parpadeo del mapa",
        "{open}"
    );
    assert_eq!(open["result"]["state"]["status"], "idle", "{open}");
}
