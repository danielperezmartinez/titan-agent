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

#[test]
fn two_clients_opening_at_once_share_one_connection() {
    let fake = Fake::start("t-race");
    let session = fake.session();
    let mut clients: Vec<_> = (0..2).map(|_| fake.connect()).collect();
    let opened: Vec<serde_json::Value> = std::thread::scope(|scope| {
        let handles: Vec<_> = clients
            .iter_mut()
            .map(|client| {
                let session = session.clone();
                scope.spawn(move || client.request("chat_open", json!({"session": session})))
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for answer in &opened {
        assert!(answer.get("error").is_none(), "{answer}");
    }
    assert_eq!(fake.calls("thread/resume").len(), 1, "one worker for both");
    // Both get the events of the one connection.
    fake.push(
        json!({"method": "item/completed", "params": {"threadId": "t-race", "turnId": "u",
        "item": {"type": "agentMessage", "id": "a", "text": "hola"}}}),
    );
    for client in &mut clients {
        assert_eq!(client.event("chat_item")["item"]["text"], "hola");
    }
}

#[test]
fn the_answer_of_a_question_without_waiting_goes_through_the_queue() {
    let fake = Fake::start("t-asked");
    let session = fake.session();
    let mut client = fake.connect();
    fake.answer(
        "thread/queue/add",
        json!({"queuedSubmission": {"id": "q1"}}),
    );
    client.request("chat_open", json!({"session": session}));
    fake.push(
        json!({"method": "item/completed", "params": {"threadId": "t-asked", "turnId": "u",
        "item": {"type": "agentMessage", "id": "a", "text": "¿Color?", "delivery": "async",
            "questions": [{"title": "¿Color?", "options": ["Rojo", "Azul"]}]}}}),
    );
    let request = client.event("chat_request")["request"].clone();
    assert_eq!(request["id"], "asked-a", "{request}");
    assert_eq!(request["questions"][0]["options"][1]["label"], "Azul");
    let answered = client.request(
        "chat_answer",
        json!({"session": session, "request": "asked-a",
            "answer": {"kind": "answers", "answers": {"0": "Azul"}}}),
    );
    assert!(answered.get("error").is_none(), "{answered}");
    assert_eq!(
        fake.wait_calls("thread/queue/add", 1)[0]["input"],
        json!([{"type": "text", "text": "Azul"}])
    );
    assert!(fake.responses().is_empty(), "Codex made no request");
    let again = client.request(
        "chat_answer",
        json!({"session": session, "request": "asked-a",
            "answer": {"kind": "answers", "answers": {"0": "Rojo"}}}),
    );
    assert_eq!(again["error"]["code"], "request_gone", "{again}");
}
