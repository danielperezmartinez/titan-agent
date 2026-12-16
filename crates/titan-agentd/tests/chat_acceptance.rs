#![cfg(unix)]
mod support;
use serde_json::{Value, json};
use support::Fake;

fn ok(response: Value) -> Value {
    assert!(response.get("error").is_none(), "{response}");
    response.get("result").expect("result").clone()
}

#[test]
fn shared_chat_opens_history_broadcasts_and_unsubscribes_only_after_last_client() {
    let fake = Fake::start("history");
    let session = fake.session();
    fake.answer("thread/turns/list",json!({"data":[{"id":"new","items":[{"id":"a","type":"agentMessage","text":"newer"}]},{"id":"old","items":[{"id":"u","type":"userMessage","content":[{"type":"text","text":"older"}]}]}]}));
    fake.answer(
        "thread/queue/list",
        json!({"data":[{"id":"q","input":[{"type":"text","text":"later"}]}]}),
    );
    let mut first = fake.connect();
    let mut second = fake.connect();
    let snapshot = ok(first.request("chat_open", json!({"session":session})));
    assert_eq!(snapshot["session"], session);
    assert_eq!(snapshot["items"][0]["id"], "u");
    assert_eq!(snapshot["items"][1]["id"], "a");
    assert_eq!(snapshot["items"][0]["done"], true);
    assert_eq!(snapshot["state"]["status"], "idle");
    assert_eq!(snapshot["state"]["queue"][0]["text"], "later");
    ok(second.request("chat_open", json!({"session":session})));
    assert_eq!(
        fake.calls("thread/resume"),
        vec![json!({"threadId":"history"})]
    );
    assert!(
        fake.calls("initialize")
            .iter()
            .any(|p| p["capabilities"]["experimentalApi"] == true)
    );
    assert_eq!(
        fake.calls("thread/turns/list"),
        vec![json!({"threadId":"history","limit":20})]
    );
    fake.push(json!({"method":"item/completed","params":{"threadId":"history","turnId":"live","item":{"id":"broadcast","type":"agentMessage","text":"both"}}}));
    for client in [&mut first, &mut second] {
        let event = client.event("chat_item");
        assert_eq!(event["session"], session);
        assert_eq!(event["item"]["text"], "both");
    }
    assert_eq!(
        ok(first.request("chat_close", json!({"session":session}))),
        json!({})
    );
    assert!(fake.calls("thread/unsubscribe").is_empty());
    assert_eq!(
        first.request("chat_menu", json!({"session":session}))["error"]["code"],
        "chat_closed"
    );
    drop(second);
    assert_eq!(
        fake.wait_calls("thread/unsubscribe", 1),
        vec![json!({"threadId":"history"})]
    );
}

#[test]
fn sending_uses_official_queue_and_only_user_action_answers_approvals() {
    let fake = Fake::start("queue");
    let session = fake.session();
    let mut client = fake.connect();
    fake.answer("skills/list",json!({"data":[{"skills":[{"name":"check","description":"Check","path":"/fixture/check"}]}]}));
    ok(client.request("chat_open", json!({"session":session})));
    fake.answer("thread/queue/add", json!({"queuedSubmission":{"id":"q1"}}));
    assert_eq!(
        ok(client.request("chat_send", json!({"session":session,"text":"first"}))),
        json!({"outcome":"started","id":"q1"})
    );
    assert_eq!(client.event("chat_state")["queue"], json!([]));
    fake.push(
        json!({"method":"turn/started","params":{"threadId":"queue","turn":{"id":"active"}}}),
    );
    client.state_with("working");
    fake.answer("thread/queue/add", json!({"queuedSubmission":{"id":"q2"}}));
    fake.answer(
        "thread/queue/list",
        json!({"data":[{"id":"q2","input":[{"type":"text","text":"next $check"}]}]}),
    );
    assert_eq!(
        ok(client.request("chat_send", json!({"session":session,"text":"next $check"}))),
        json!({"outcome":"queued","id":"q2"})
    );
    assert_eq!(client.event("chat_state")["queue"][0]["id"], "q2");
    let adds = fake.calls("thread/queue/add");
    assert_eq!(adds.len(), 2);
    for add in &adds {
        assert_eq!(add["threadId"], "queue");
        let id = add["clientUserMessageId"].as_str().expect("UUID");
        assert_eq!(id.len(), 36);
        assert_eq!(id.chars().filter(|c| *c == '-').count(), 4);
    }
    assert_ne!(
        adds[0]["clientUserMessageId"],
        adds[1]["clientUserMessageId"]
    );
    assert_eq!(adds[0]["input"], json!([{"type":"text","text":"first"}]));
    assert_eq!(
        adds[1]["input"],
        json!([{"type":"text","text":"next $check"},{"type":"skill","name":"check","path":"/fixture/check"}])
    );
    fake.answer("thread/queue/list", json!({"data":[]}));
    ok(client.request("chat_unqueue", json!({"session":session,"id":"q2"})));
    assert_eq!(
        fake.calls("thread/queue/delete"),
        vec![json!({"threadId":"queue","queuedSubmissionId":"q2"})]
    );
    assert_eq!(client.event("chat_state")["queue"], json!([]));
    let lists = fake.calls("thread/queue/list").len();
    fake.answer(
        "thread/queue/list",
        json!({"data":[{"id":"external","input":[{"type":"text","text":"external message"}]}]}),
    );
    fake.push(json!({"method":"thread/queue/changed","params":{"threadId":"queue"}}));
    assert_eq!(client.event("chat_state")["queue"][0]["id"], "external");
    assert!(fake.calls("thread/queue/list").len() > lists);
    fake.push(json!({"id":91,"method":"item/commandExecution/requestApproval","params":{"threadId":"queue","turnId":"active","command":"sh -c 'pwd'"}}));
    assert_eq!(client.event("chat_request")["request"]["id"], "91");
    client.state_with("waiting");
    assert!(fake.responses().is_empty());
    assert_eq!(
        client.request(
            "chat_answer",
            json!({"session":session,"request":"91","answer":{"kind":"answers","answers":{}}})
        )["error"]["code"],
        "request_gone"
    );
    ok(client.request(
        "chat_answer",
        json!({"session":session,"request":"91","answer":{"kind":"allow","session":true}}),
    ));
    assert_eq!(
        fake.wait_response(json!(91)),
        json!({"id":91,"result":{"decision":"acceptForSession"}})
    );
    let note = client.event("chat_item");
    assert_eq!(note["item"]["id"], "note-91");
    assert_eq!(
        note["item"]["text"],
        "respondiste «permitir en esta sesión»"
    );
    assert_eq!(client.state_with("working")["requests"], json!([]));
    assert_eq!(
        client.request(
            "chat_answer",
            json!({"session":session,"request":"91","answer":{"kind":"deny"}})
        )["error"]["code"],
        "request_gone"
    );
    ok(client.request("chat_interrupt", json!({"session":session})));
    assert_eq!(
        fake.calls("turn/interrupt"),
        vec![json!({"threadId":"queue","turnId":"active"})]
    );
    fake.push(
        json!({"method":"turn/completed","params":{"threadId":"queue","turn":{"id":"active"}}}),
    );
    client.state_with("idle");
    ok(client.request("chat_interrupt", json!({"session":session})));
    assert_eq!(fake.calls("turn/interrupt").len(), 1);
    assert!(fake.calls("turn/start").is_empty());
    assert!(fake.calls("turn/steer").is_empty());
    assert_eq!(fake.calls("thread/queue/add").len(), 2);
}

#[test]
fn menu_commands_file_search_and_public_error_codes() {
    let fake = Fake::start("commands");
    let session = fake.session();
    let mut client = fake.connect();
    assert_eq!(
        client.request("chat_open", json!({"session":"cx:no-such-thread"}))["error"]["code"],
        "not_found"
    );
    let error = client.request("chat_open", json!({"session":"cl:fixture"}));
    assert!([json!("not_found"), json!("unsupported")].contains(&error["error"]["code"]));
    assert_eq!(
        client.request("chat_send", json!({"session":session,"text":"hello"}))["error"]["code"],
        "chat_closed"
    );
    ok(client.request("chat_open", json!({"session":session})));
    assert_eq!(
        client.request("chat_send", json!({"session":session,"text":" \n\t"}))["error"]["code"],
        "bad_request"
    );
    assert_eq!(
        client.request(
            "chat_command",
            json!({"session":session,"command":"unknown","args":{}})
        )["error"]["code"],
        "bad_request"
    );
    fake.answer(
        "model/list",
        json!({"data":[{"id":"example","displayName":"Example"}]}),
    );
    fake.answer(
        "collaborationMode/list",
        json!({"data":[{"mode":"plan","name":"Plan"}]}),
    );
    fake.answer("permissionProfile/list", json!({"data":[{"id":":safe"}]}));
    fake.answer("skills/list",json!({"data":[{"skills":[{"name":"check","description":"Check","path":"/fixture/check"}]}]}));
    let menu = ok(client.request("chat_menu", json!({"session":session})));
    assert_eq!(
        menu["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "/compact",
            "/plan",
            "/model example",
            "/permisos safe",
            "$check"
        ]
    );
    assert_eq!(fake.calls("model/list"), vec![json!({})]);
    assert_eq!(fake.calls("collaborationMode/list"), vec![json!({})]);
    assert_eq!(
        fake.calls("permissionProfile/list"),
        vec![json!({"cwd":fake.root.join("project")})]
    );
    assert_eq!(
        fake.calls("skills/list"),
        vec![json!({"cwds":[fake.root.join("project")]})]
    );
    // Mode uses the thread's initial model before any model update.
    for (command, args) in [
        ("compact", json!({})),
        ("mode", json!({"mode":"plan"})),
        ("model", json!({"model":"example"})),
        ("permissions", json!({"profile":":safe"})),
    ] {
        assert_eq!(
            ok(client.request(
                "chat_command",
                json!({"session":session,"command":command,"args":args})
            )),
            json!({})
        );
    }
    assert_eq!(
        fake.calls("thread/compact/start"),
        vec![json!({"threadId":"commands"})]
    );
    assert_eq!(
        fake.calls("thread/settings/update"),
        vec![
            json!({"threadId":"commands","collaborationMode":{"mode":"plan","settings":{"model":"fixture-model"}}}),
            json!({"threadId":"commands","model":"example"}),
            json!({"threadId":"commands","permissions":":safe"})
        ]
    );
    let paths: Vec<String> = (0..25).map(|n| format!("src/file-{n}.rs")).collect();
    fake.answer(
        "fuzzyFileSearch",
        json!({"files":paths.iter().map(|p|json!({"path":p})).collect::<Vec<_>>()}),
    );
    assert_eq!(
        ok(client.request("chat_files", json!({"session":session,"query":"file"})))["files"],
        json!(paths[..20])
    );
    assert_eq!(
        fake.calls("fuzzyFileSearch"),
        vec![json!({"query":"file","roots":[fake.root.join("project")]})]
    );
    fake.fail("fuzzyFileSearch", "fixture search failure");
    let error = client.request("chat_files", json!({"session":session,"query":"file"}));
    assert_eq!(error["error"]["code"], "codex");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("fixture search failure")
    );
}

#[test]
fn images_go_to_codex_as_files_with_or_without_text() {
    let fake = Fake::start("images");
    let session = fake.session();
    let mut client = fake.connect();
    ok(client.request("chat_open", json!({"session":session})));
    // «R0lGODlh» is the start of a GIF.
    let added = ok(client.request("image_add", json!({"data":"R0lGODlh"})));
    fake.answer("thread/queue/add", json!({"queuedSubmission":{"id":"q1"}}));
    ok(client.request(
        "chat_send",
        json!({"session":session,"text":"look","images":[added["name"]]}),
    ));
    ok(client.request(
        "chat_send",
        json!({"session":session,"text":"","images":[added["name"]]}),
    ));
    let image = json!({"type":"localImage","path":added["path"]});
    let adds = fake.calls("thread/queue/add");
    assert_eq!(
        adds[0]["input"],
        json!([{"type":"text","text":"look"},image])
    );
    assert_eq!(adds[1]["input"], json!([image]));
}
