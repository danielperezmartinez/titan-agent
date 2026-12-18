use super::*;
use serde_json::json;

fn note(method: &str, params: Value) -> Value {
    json!({"method": method, "params": params})
}

#[test]
fn a_turn_streams_asks_and_ends_with_its_diff() {
    let mut chat = CodexChat::new("cx:t", "t");
    let p = |extra: Value| {
        let mut base = json!({"threadId": "t", "turnId": "u"});
        base.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        base
    };
    let updates = chat.apply(&note(
        "turn/started",
        json!({"threadId": "t", "turn": {"id": "u"}}),
    ));
    assert_eq!(updates, [ChatUpdate::State]);
    assert_eq!(chat.state().status, ChatStatus::Working);
    chat.apply(&note(
        "item/started",
        p(json!({"item": {"type": "agentMessage", "id": "a", "text": ""}})),
    ));
    chat.apply(&note(
        "item/agentMessage/delta",
        p(json!({"itemId": "a", "delta": "Ho"})),
    ));
    let up = chat.apply(&note(
        "item/agentMessage/delta",
        p(json!({"itemId": "a", "delta": "la"})),
    ));
    assert!(
        matches!(&up[0], ChatUpdate::Item(i) if i.kind == ChatItemKind::Agent { text: "Hola".into() } && !i.done)
    );
    chat.apply(&note("item/started", p(json!({"item": {"type": "fileChange", "id": "f", "changes": [{"path": "a.rs", "diff": "+x"}]}}))));
    let up = chat.apply(&json!({"id": 4, "method": "item/fileChange/requestApproval", "params": p(json!({"itemId": "f"}))}));
    assert!(
        matches!(&up[0], ChatUpdate::Request(r) if r.id == "4" && r.kind == RequestKind::Files { paths: vec!["a.rs".into()], diff: "+x".into(), reason: None })
    );
    assert_eq!(up[1], ChatUpdate::State);
    assert_eq!(chat.state().status, ChatStatus::Waiting);
    let (rpc, result, note_item) = chat
        .answer("4", &ChatAnswer::Allow { session: true })
        .unwrap();
    assert_eq!(
        (rpc, result),
        (json!(4), json!({"decision": "acceptForSession"}))
    );
    assert_eq!(
        note_item.kind,
        ChatItemKind::Note {
            text: "respondiste «permitir en esta sesión»".into()
        }
    );
    assert!(
        chat.answer("4", &ChatAnswer::Deny).is_err(),
        "answered once"
    );
    chat.apply(&note(
        "turn/diff/updated",
        p(json!({"diff": "diff --git a b"})),
    ));
    chat.apply(&note(
        "turn/completed",
        json!({"threadId": "t", "turn": {"id": "u", "status": "completed"}}),
    ));
    let last = chat.items().last().unwrap();
    assert_eq!((last.id.as_str(), last.done), ("diff-u", true));
    assert_eq!(chat.state().status, ChatStatus::Idle);
    assert!(
        chat.apply(&note(
            "turn/started",
            json!({"threadId": "other", "turn": {"id": "z"}})
        ))
        .is_empty()
    );
}

#[test]
fn history_is_oldest_first_and_resolved_requests_leave_a_note() {
    let mut chat = CodexChat::new("cx:t", "t");
    chat.load_turns(&json!([
        {"id": "u2", "items": [{"type": "agentMessage", "id": "b", "text": "dos"}]},
        {"id": "u1", "items": [{"type": "userMessage", "id": "a", "content": [{"type": "text", "text": "uno"}]}, {"type": "plan", "id": "p"}]}
    ]));
    let ids: Vec<&str> = chat.items().iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["a", "b"]);
    chat.apply(&json!({"id": "q", "method": "item/tool/requestUserInput", "params": {"threadId": "t", "turnId": "u3", "questions": [{"id": "c", "header": "C", "question": "¿?", "isOther": true, "options": [{"label": "Rojo", "description": "r"}]}]}}));
    let up = chat.apply(&note(
        "serverRequest/resolved",
        json!({"threadId": "t", "requestId": "q"}),
    ));
    assert!(matches!(&up[0], ChatUpdate::Item(i) if i.id == "note-q"));
    assert!(chat.state().requests.is_empty());
    chat.set_queue(&json!({"data": [{"id": "m", "input": [{"type": "text", "text": "luego"}]}]}));
    assert_eq!(chat.state().queue[0].text, "luego");
}

#[test]
fn menu_answers_and_skills() {
    let menu = codex_menu(
        &json!({"data": [{"id": "m1", "displayName": "M1"}, {"id": "h", "hidden": true}]}),
        &json!({"data": [{"name": "Plan", "mode": "plan"}]}),
        &json!({"data": [{"id": ":workspace", "allowed": true}, {"id": ":x", "allowed": false}]}),
        &json!({"data": [{"cwd": "/p", "skills": [{"name": "equipo", "description": "d", "path": "/s/equipo"}]}]}),
    );
    let labels: Vec<&str> = menu.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "/compact",
            "/plan",
            "/model m1",
            "/permisos workspace",
            "$equipo"
        ]
    );
    let skills = json!({"data": [{"skills": [{"name": "equipo", "path": "/s/equipo"}]}]});
    assert_eq!(
        skill_inputs("usa $equipo y $nada y $equipo", &skills),
        [json!({"type": "skill", "name": "equipo", "path": "/s/equipo"})]
    );
    let question = RequestKind::Question { questions: vec![] };
    assert!(codex_answer(&question, &ChatAnswer::Deny).is_err());
    let answers = ChatAnswer::Answers {
        answers: [
            ("b".to_string(), "dos".to_string()),
            ("a".to_string(), "uno".to_string()),
        ]
        .into(),
    };
    assert_eq!(answer_note(&answers), "respondiste «uno, dos»");
    assert_eq!(unwrap_shell("/bin/zsh -c \"ls -la\""), "ls -la");
    assert_eq!(unwrap_shell("cargo test"), "cargo test");
}

fn asks(id: &str) -> Value {
    json!({"type": "agentMessage", "id": id, "text": "¿Color?\n- Rojo\n- Azul", "delivery": "async",
        "questions": [{"title": "¿Color?", "options": ["Rojo", "Azul"]}]})
}

fn says(id: &str, text: &str) -> Value {
    json!({"type": "userMessage", "id": id, "content": [{"type": "text", "text": text}]})
}

#[test]
fn a_question_without_waiting_is_answered_with_a_message() {
    let mut chat = CodexChat::new("cx:t", "t");
    let item = |method: &str, item: Value| {
        note(
            method,
            json!({"threadId": "t", "turnId": "u", "item": item}),
        )
    };
    chat.apply(&note(
        "turn/started",
        json!({"threadId": "t", "turn": {"id": "u", "startedAt": 50}}),
    ));
    assert_eq!(chat.state().since, Some(50));
    chat.apply(&item("item/started", asks("a")));
    assert!(chat.state().requests.is_empty(), "not finished yet");
    let up = chat.apply(&item("item/completed", asks("a")));
    assert!(matches!(&up[1], ChatUpdate::Request(r) if r.id == "asked-a"));
    // The turn goes on: nothing is stopped.
    assert_eq!(chat.state().status, ChatStatus::Working);
    chat.apply(&item("item/completed", asks("a")));
    assert_eq!(chat.state().requests.len(), 1, "asked once");
    let answer = |text: &str| ChatAnswer::Answers {
        answers: [("0".to_string(), text.to_string())].into(),
    };
    assert_eq!(
        chat.asked_message("asked-a", &answer(" Rojo ")),
        Some(Ok("Rojo".into()))
    );
    assert!(matches!(
        chat.asked_message("asked-a", &ChatAnswer::Deny),
        Some(Err(_))
    ));
    assert_eq!(chat.asked_message("4", &answer("x")), None);
    // Anything the user writes answers it too.
    chat.apply(&item("item/completed", says("m", "Verde")));
    assert!(chat.state().requests.is_empty());
    assert!(matches!(
        chat.asked_message("asked-a", &answer("x")),
        Some(Err(_))
    ));
}

#[test]
fn the_history_keeps_only_the_questions_nobody_answered() {
    let mut chat = CodexChat::new("cx:t", "t");
    chat.load_turns(&json!([
        {"id": "u2", "status": "completed", "durationMs": 9000, "completedAt": 70, "items": [says("m2", "Rojo"), asks("b")]},
        {"id": "u1", "status": "interrupted", "items": [says("m1", "hola"), asks("a")]}
    ]));
    let ids: Vec<&str> = chat
        .state()
        .requests
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(ids, ["asked-b"]);
    assert_eq!(chat.state().status, ChatStatus::Idle);
    let ends: Vec<&ChatItemKind> = chat
        .items()
        .iter()
        .filter(|i| i.id.starts_with("end-"))
        .map(|i| &i.kind)
        .collect();
    assert_eq!(
        ends,
        [
            &ChatItemKind::TurnEnd {
                duration_ms: None,
                at: None,
                error: Some("interrumpido".into())
            },
            &ChatItemKind::TurnEnd {
                duration_ms: Some(9000),
                at: Some(70),
                error: None
            }
        ]
    );
    chat.set_queue(&json!({"data": [{"id": "q", "input": [{"type": "text", "text": "Azul"}]}]}));
    chat.settle_asked();
    assert!(chat.state().requests.is_empty(), "its answer is queued");
}

#[test]
fn several_answers_go_with_their_questions() {
    let question = |id: &str, text: &str| Question {
        id: id.into(),
        header: String::new(),
        question: text.into(),
        options: vec![],
        other: true,
        multi: false,
    };
    let questions = [question("0", "¿A?"), question("1", "¿B?")];
    let mut answers = BTreeMap::from([("0".to_string(), "sí".to_string())]);
    assert!(asked_text(&questions, &answers).is_err());
    answers.insert("1".into(), "no".into());
    assert_eq!(
        asked_text(&questions, &answers).unwrap(),
        "¿A?\nsí\n\n¿B?\nno"
    );
}

#[test]
fn every_kind_of_activity_has_its_line() {
    let shown = |item: Value| match item_kind(&item) {
        Some(ChatItemKind::Activity {
            label,
            what,
            output,
            failed,
        }) => (format!("{label} {what}"), output, failed),
        other => panic!("{other:?}"),
    };
    let line = |item: Value| shown(item).0;
    let read = json!({"type": "read", "command": "cat a.rs", "name": "a.rs", "path": "/p/a.rs"});
    let search = json!({"type": "search", "command": "rg x src", "query": "x", "path": "src"});
    let run = |actions: Value, code: i64, out: &str| {
        json!({"type": "commandExecution", "command": "rg x src", "commandActions": actions,
            "exitCode": code, "aggregatedOutput": out})
    };
    assert_eq!(
        shown(run(json!([read, search]), 0, "fn a() {}\n")),
        (
            "Leyó a.rs, buscó «x» en src".into(),
            Some("fn a() {}".into()),
            false
        )
    );
    assert!(!shown(run(json!([search]), 1, "")).2, "nothing found");
    assert!(shown(run(json!([search]), 2, "")).2);
    // One action it does not know: a plain command.
    assert!(matches!(
        item_kind(&run(
            json!([read, {"type": "unknown", "command": "make"}]),
            0,
            ""
        )),
        Some(ChatItemKind::Command { .. })
    ));
    assert_eq!(
        shown(
            json!({"type": "webSearch", "query": "q", "action": {"type": "search", "queries": ["uno", "dos"]},
            "results": [{"title": "T", "url": "https://e.x"}]})
        ),
        (
            "Buscó en la web uno, dos".into(),
            Some("T · https://e.x".into()),
            false
        )
    );
    assert_eq!(
        line(
            json!({"type": "webSearch", "query": "", "action": {"type": "openPage", "url": "https://e.x"}})
        ),
        "Abrió https://e.x"
    );
    assert_eq!(
        shown(
            json!({"type": "mcpToolCall", "server": "docs", "tool": "find", "arguments": {"q": 1},
            "status": "failed", "error": {"message": "sin red"}})
        ),
        (
            "Usó docs.find({\"q\":1})".into(),
            Some("sin red".into()),
            true
        )
    );
    assert_eq!(
        shown(
            json!({"type": "collabAgentToolCall", "tool": "wait", "status": "completed",
            "agentsStates": {"t2": {"status": "completed", "message": "listo"}}})
        ),
        (
            "Esperó a sus subagentes ".into(),
            Some("listo".into()),
            false
        )
    );
    assert_eq!(
        line(json!({"type": "subAgentActivity", "agentPath": "/root/tests", "kind": "completed"})),
        "Subagente /root/tests terminó"
    );
    assert_eq!(
        line(json!({"type": "imageView", "path": "/p/a.png"})),
        "Vio la imagen /p/a.png"
    );
    assert_eq!(item_kind(&json!({"type": "sleep", "durationMs": 5})), None);
    assert_eq!(item_kind(&json!({"type": "plan"})), None);
    assert!(
        matches!(item_kind(&json!({"type": "plan", "text": "1. x"})), Some(ChatItemKind::Agent { text }) if text.ends_with("1. x"))
    );
}
