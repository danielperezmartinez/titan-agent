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
