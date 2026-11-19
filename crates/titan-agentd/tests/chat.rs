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
