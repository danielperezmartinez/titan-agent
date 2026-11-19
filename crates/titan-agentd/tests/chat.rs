//! Own tests of the chat in the daemon (the acceptance tests are in
//! `chat_acceptance.rs`). Fake Codex app-server of `support/`.
#![cfg(unix)]

mod support;

use serde_json::json;
use support::Fake;

#[test]
fn the_fake_thread_is_a_known_session() {
    let fake = Fake::start("t-chat");
    let mut client = fake.connect();
    client.request("subscribe", json!(null));
    let deadline = std::time::Instant::now() + support::WAIT;
    loop {
        let sessions = client.event("sessions");
        let keys: Vec<String> = sessions["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["key"].as_str().map(str::to_string))
            .collect();
        if keys.contains(&fake.session()) {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{keys:?}");
    }
}

#[test]
fn a_client_that_leaves_closes_its_chat() {
    let fake = Fake::start("t-leave");
    let mut client = fake.connect();
    let open = client.request("chat_open", json!({"session": fake.session()}));
    assert!(open.get("error").is_none(), "{open}");
    drop(client);
    assert_eq!(
        fake.wait_calls("thread/unsubscribe", 1),
        vec![json!({"threadId": "t-leave"})]
    );
}

#[test]
fn an_unknown_codex_thread_is_not_found_after_asking_codex() {
    let fake = Fake::start("t-known");
    let mut client = fake.connect();
    // Codex answers thread/read with another thread: it does not know it.
    let answer = client.request("chat_open", json!({"session": "cx:t-other"}));
    assert_eq!(answer["error"]["code"], "not_found", "{answer}");
    assert!(
        fake.calls("thread/read")
            .iter()
            .any(|p| p["threadId"] == "t-other")
    );
    assert!(fake.calls("thread/resume").is_empty());
}
