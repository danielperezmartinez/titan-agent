use serde_json::{Value, json};
use std::collections::BTreeMap;
use titan_agent_core::chat::codex::{
    ChatUpdate, CodexChat, answer_note, codex_answer, codex_menu, skill_inputs, unwrap_shell,
};
use titan_agent_core::chat::*;
use titan_agent_core::protocol::{
    ChatFilesResult, ChatMenuResult, ChatSendResult, ChatSnapshot, Event, Request,
};
use titan_agent_core::team::{EventKind, TeamEvent, TeamInfo, TeamRun};

#[test]
fn wire_contract_and_unicode_limits() {
    let kinds = [
        json!({"kind":"user","text":"hello"}),
        json!({"kind":"agent","text":"hello"}),
        json!({"kind":"reasoning","text":"thinking"}),
        json!({"kind":"command","command":"pwd","exit_code":0}),
        json!({"kind":"file_change","paths":["sample.rs"],"diff":"+new"}),
        json!({"kind":"plan","steps":[{"text":"check","status":"in_progress"}]}),
        json!({"kind":"turn_diff","diff":"+new"}),
        json!({"kind":"note","text":"done"}),
    ];
    for kind in kinds {
        let mut wire = kind;
        wire["id"] = json!("i");
        wire["turn"] = json!("t");
        wire["done"] = json!(true);
        let item: ChatItem = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(item).unwrap(), wire);
    }
    for kind in [
        json!({"kind":"command","command":"pwd","cwd":"/fixture","reason":"check"}),
        json!({"kind":"files","paths":["sample.rs"],"diff":"+new","reason":"edit"}),
        json!({"kind":"question","questions":[{"id":"q","header":"Choice","question":"Which?","options":[{"label":"A","description":"first"}],"other":true}]}),
        json!({"kind":"elicitation","server":"fixture","message":"Choose"}),
    ] {
        let mut wire = kind;
        wire["id"] = json!("r");
        wire["turn"] = json!("t");
        let request: ChatRequest = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(request).unwrap(), wire);
    }
    for (method, params) in [
        ("chat_open", json!({"session":"cx:T"})),
        ("chat_close", json!({"session":"cx:T"})),
        ("chat_send", json!({"session":"cx:T","text":"hello"})),
        ("chat_unqueue", json!({"session":"cx:T","id":"q"})),
        ("chat_interrupt", json!({"session":"cx:T"})),
        (
            "chat_answer",
            json!({"session":"cx:T","request":"r","answer":{"kind":"deny"}}),
        ),
        ("chat_menu", json!({"session":"cx:T"})),
        (
            "chat_command",
            json!({"session":"cx:T","command":"compact","args":{}}),
        ),
        ("chat_files", json!({"session":"cx:T","query":"sample"})),
    ] {
        let wire = json!({"method":method,"params":params});
        let request: Request = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(request).unwrap(), wire);
    }
    let request: Request = serde_json::from_value(
        json!({"method":"chat_command","params":{"session":"cx:T","command":"compact"}}),
    )
    .unwrap();
    assert_eq!(
        serde_json::to_value(request).unwrap()["params"]["args"],
        json!({})
    );
    for outcome in ["started", "queued"] {
        let wire = json!({"outcome":outcome,"id":"q"});
        let result: ChatSendResult = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(result).unwrap(), wire);
    }
    let snapshot = json!({"session":"cx:T","items":[],"state":{"session":"cx:T","status":"idle","queue":[],"requests":[],"detail":"fixture"}});
    let decoded: ChatSnapshot = serde_json::from_value(snapshot.clone()).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), snapshot);
    let files: ChatFilesResult = serde_json::from_value(json!({"files":["sample.rs"]})).unwrap();
    assert_eq!(files.files, vec!["sample.rs"]);
    let menu: ChatMenuResult = serde_json::from_value(json!({"entries":[]})).unwrap();
    assert!(menu.entries.is_empty());
    for wire in [
        json!({"event":"chat_item","params":{"session":"cx:T","item":{"id":"a","turn":"t","done":true,"kind":"agent","text":"hello"}}}),
        json!({"event":"chat_request","params":{"session":"cx:T","request":{"id":"r","turn":"t","kind":"elicitation","server":"fixture","message":"Choose"}}}),
    ] {
        let event: Event = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(event).unwrap(), wire);
    }
    for status in ["idle", "working", "waiting", "read_only", "unreadable"] {
        let wire = json!({"event":"chat_state","params":{"session":"cx:T","status":status,"queue":[{"id":"q","text":"later"}],"requests":[],"detail":"fixture"}});
        let event: Event = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(event).unwrap(), wire);
    }
    assert_eq!(CHAT_ITEMS, 300);
    assert_eq!(CHAT_TEXT_MAX, 20_000);
    let exact = "é".repeat(CHAT_TEXT_MAX);
    assert_eq!(clip_text(&exact), exact);
    assert_eq!(
        clip_text(&(exact + "x")),
        format!("{}…", "é".repeat(19_999))
    );
}

#[test]
fn monitor_user_turns_become_feed_messages_from_the_user_to_each_role() {
    let mut events = vec![TeamEvent {
        v: 1,
        ts_ms: 1,
        task: "t".into(),
        director_session: None,
        kind: EventKind::TaskCreated {
            base: "main".into(),
            base_commit: "abc".into(),
            branch: "b".into(),
            worktree: "w".into(),
            team: TeamInfo::default(),
        },
    }];
    let messages = [
        ("reviewer", "Please check the proposed change"),
        ("builder", "Please update the sample"),
    ];
    for (index, (role, text)) in messages.iter().enumerate() {
        events.push(TeamEvent {
            v: 1,
            ts_ms: 2 + index as i64,
            task: "t".into(),
            director_session: None,
            kind: EventKind::UserTurn {
                role: (*role).into(),
                thread_id: None,
                turns: 1,
                text: (*text).into(),
                commit: None,
                changed_files: vec![],
            },
        });
    }
    let run = TeamRun::from_events(&events).expect("valid task_created starts a team run");
    for (role, text) in messages {
        assert_eq!(
            run.feed
                .iter()
                .filter(|item| {
                    item.from.as_deref() == Some("tú")
                        && item.to.as_deref() == Some(role)
                        && item.text == text
                })
                .count(),
            1,
            "each user turn must appear once with its author, recipient and original text"
        );
    }
}

fn notification(method: &str, params: Value) -> Value {
    json!({"method":method,"params":params})
}

#[test]
fn codex_history_streaming_requests_and_retention_form_one_conversation() {
    let mut chat = CodexChat::new("cx:T", "T");
    chat.load_turns(&json!([
        {"id":"new","items":[{"id":"a","type":"agentMessage","text":"recent"}]},
        {"id":"old","items":[{"id":"u","type":"userMessage","content":[{"type":"text","text":"one"},{"type":"image"},{"type":"text","text":"two"}]},{"id":"c","type":"commandExecution","command":"/bin/bash -lc 'echo hi'","exitCode":0},{"id":"ignored","type":"unknown"}]}
    ]));
    assert_eq!(chat.thread(), "T");
    assert_eq!(chat.state().session, "cx:T");
    assert_eq!(
        chat.items()
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        ["u", "c", "a"]
    );
    assert!(chat.items().iter().all(|i| i.done));
    assert_eq!(
        chat.items()[0].kind,
        ChatItemKind::User {
            text: "one\ntwo".into(),
            // An image without its data still counts.
            images: vec![String::new()],
        }
    );
    assert_eq!(
        chat.items()[1].kind,
        ChatItemKind::Command {
            command: "echo hi".into(),
            exit_code: Some(0),
            tool: None,
            output: None,
            duration_ms: None,
        }
    );
    let before = chat.items().to_vec();
    assert!(chat.apply(&notification("item/started",json!({"threadId":"OTHER","turnId":"x","item":{"id":"x","type":"agentMessage","text":"wrong"}}))).is_empty());
    assert_eq!(chat.items(), before);
    assert_eq!(
        chat.apply(&notification(
            "turn/started",
            json!({"threadId":"T","turn":{"id":"live"}})
        )),
        vec![ChatUpdate::State]
    );
    assert_eq!(chat.active_turn(), Some("live"));
    for (id, kind, fields, delta_method) in [
        (
            "stream",
            "agentMessage",
            json!({"text":"a"}),
            "item/agentMessage/delta",
        ),
        (
            "reason",
            "reasoning",
            json!({"summary":["a"]}),
            "item/reasoning/summaryTextDelta",
        ),
    ] {
        let mut item = fields;
        item["id"] = json!(id);
        item["type"] = json!(kind);
        let updates = chat.apply(&notification(
            "item/started",
            json!({"threadId":"T","turnId":"live","item":item}),
        ));
        assert!(matches!(&updates[..], [ChatUpdate::Item(i)] if i.id==id && !i.done));
        let updates = chat.apply(&notification(
            delta_method,
            json!({"threadId":"T","itemId":id,"delta":"b"}),
        ));
        assert!(matches!(&updates[..], [ChatUpdate::Item(i)] if !i.done));
        let wire = serde_json::to_value(chat.items().last().unwrap()).unwrap();
        assert_eq!(wire["text"], "ab");
    }
    let position = chat.items().iter().position(|i| i.id == "stream").unwrap();
    chat.apply(&notification("item/completed",json!({"threadId":"T","turnId":"live","item":{"id":"stream","type":"agentMessage","text":"final"}})));
    assert_eq!(chat.items()[position].id, "stream");
    assert!(chat.items()[position].done);
    chat.apply(&notification("turn/plan/updated",json!({"threadId":"T","turnId":"live","plan":[{"step":"edit","status":"inProgress"},{"step":"check","status":"pending"}]})));
    assert_eq!(
        chat.items().last().unwrap().kind,
        ChatItemKind::Plan {
            steps: vec![
                PlanStep {
                    text: "edit".into(),
                    status: PlanStatus::InProgress
                },
                PlanStep {
                    text: "check".into(),
                    status: PlanStatus::Pending
                }
            ]
        }
    );
    assert!(!chat.items().last().unwrap().done);
    chat.apply(&notification(
        "turn/plan/updated",
        json!({"threadId":"T","turnId":"live","plan":[{"step":"edit","status":"completed"}]}),
    ));
    assert!(chat.items().last().unwrap().done);
    chat.apply(&notification("item/completed",json!({"threadId":"T","turnId":"live","item":{"id":"files","type":"fileChange","changes":[{"path":"a.rs","diff":"+a"},{"path":"b.rs","diff":"+b"}]}})));
    let updates = chat.apply(&json!({"id":42,"method":"item/fileChange/requestApproval","params":{"threadId":"T","turnId":"live","itemId":"files","reason":"edit"}}));
    assert!(matches!(&updates[..], [ChatUpdate::Request(r),ChatUpdate::State] if r.id=="42"));
    assert_eq!(chat.state().status, ChatStatus::Waiting);
    assert_eq!(
        chat.state().requests[0].kind,
        RequestKind::Files {
            paths: vec!["a.rs".into(), "b.rs".into()],
            diff: "+a\n+b".into(),
            reason: Some("edit".into())
        }
    );
    assert!(
        chat.answer(
            "42",
            &ChatAnswer::Answers {
                answers: BTreeMap::new()
            }
        )
        .is_err()
    );
    assert_eq!(chat.state().requests.len(), 1);
    let updates = chat.apply(&notification(
        "serverRequest/resolved",
        json!({"threadId":"T","requestId":42}),
    ));
    assert!(
        matches!(&updates[..], [ChatUpdate::Item(i),ChatUpdate::State] if i.id=="note-42" && i.done)
    );
    assert_eq!(
        chat.items().last().unwrap().kind,
        ChatItemKind::Note {
            text: "respondida en otra pantalla".into()
        }
    );
    assert_eq!(chat.state().status, ChatStatus::Working);
    chat.apply(&notification(
        "turn/diff/updated",
        json!({"threadId":"T","turnId":"live","diff":"+whole"}),
    ));
    chat.apply(&notification(
        "turn/completed",
        json!({"threadId":"T","turn":{"id":"live"}}),
    ));
    assert_eq!(chat.items().last().unwrap().id, "diff-live");
    assert_eq!(
        chat.items().last().unwrap().kind,
        ChatItemKind::TurnDiff {
            diff: "+whole".into()
        }
    );
    assert_eq!(chat.active_turn(), None);
    assert_eq!(chat.state().status, ChatStatus::Idle);
    chat.set_status(&json!({"type":"active"}));
    assert_eq!(chat.active_turn(), Some(""));
    chat.set_status(&json!({"type":"idle"}));
    assert_eq!(chat.active_turn(), None);
    chat.set_queue(&json!({"data":[{"id":"q","input":[{"type":"text","text":"one"},{"type":"skill","name":"x"},{"type":"text","text":"two"}]}]}));
    assert_eq!(
        chat.state().queue,
        vec![QueuedMessage {
            id: "q".into(),
            text: "one\ntwo".into()
        }]
    );
    for n in 0..=CHAT_ITEMS {
        chat.apply(&notification("item/completed",json!({"threadId":"T","turnId":"bulk","item":{"id":format!("bulk-{n}"),"type":"agentMessage","text":"é".repeat(CHAT_TEXT_MAX+1)}})));
    }
    assert_eq!(chat.items().len(), CHAT_ITEMS);
    assert_eq!(chat.items()[0].id, "bulk-1");
    assert_eq!(
        serde_json::to_value(&chat.items()[0]).unwrap()["text"],
        format!("{}…", "é".repeat(CHAT_TEXT_MAX - 1))
    );
}

#[test]
fn answer_matrix_preserves_rpc_ids_and_rejects_incompatible_answers() {
    let kinds = [
        RequestKind::Command {
            command: "pwd".into(),
            cwd: None,
            reason: None,
        },
        RequestKind::Files {
            paths: vec![],
            diff: String::new(),
            reason: None,
        },
        RequestKind::Question { questions: vec![] },
        RequestKind::Elicitation {
            server: "fixture".into(),
            message: "choose".into(),
        },
    ];
    let answers = [
        ChatAnswer::Allow { session: false },
        ChatAnswer::Allow { session: true },
        ChatAnswer::Deny,
        ChatAnswer::Cancel,
        ChatAnswer::Answers {
            answers: BTreeMap::from([("z".into(), "last".into()), ("a".into(), "first".into())]),
        },
    ];
    for (k, kind) in kinds.iter().enumerate() {
        for (a, answer) in answers.iter().enumerate() {
            let expected = match (k, a) {
                (0 | 1, 0) => Some(json!({"decision":"accept"})),
                (0 | 1, 1) => Some(json!({"decision":"acceptForSession"})),
                (0 | 1, 2) => Some(json!({"decision":"decline"})),
                (0 | 1, 3) => Some(json!({"decision":"cancel"})),
                (2, 4) => {
                    Some(json!({"answers":{"a":{"answers":["first"]},"z":{"answers":["last"]}}}))
                }
                (3, 0 | 1) => Some(json!({"action":"accept","content":{}})),
                (3, 2) => Some(json!({"action":"decline"})),
                (3, 3) => Some(json!({"action":"cancel"})),
                _ => None,
            };
            match expected {
                Some(value) => assert_eq!(codex_answer(kind, answer).unwrap(), value),
                None => assert!(codex_answer(kind, answer).is_err()),
            }
        }
    }
    for (answer, note) in answers.iter().zip([
        "respondiste «permitir»",
        "respondiste «permitir en esta sesión»",
        "respondiste «denegar»",
        "respondiste «cancelar el turno»",
        "respondiste «first, last»",
    ]) {
        assert_eq!(answer_note(answer), note);
    }
    for id in [json!(73), json!("approval")] {
        let mut chat = CodexChat::new("cx:T", "T");
        chat.apply(&json!({"id":id,"method":"item/commandExecution/requestApproval","params":{"threadId":"T","turnId":"t","command":"sh -c 'pwd'"}}));
        let key = if let Some(s) = id.as_str() {
            s.to_owned()
        } else {
            id.to_string()
        };
        let (rpc, result, note) = chat.answer(&key, &ChatAnswer::Deny).unwrap();
        assert_eq!(rpc, id);
        assert_eq!(result, json!({"decision":"decline"}));
        assert_eq!(note.id, format!("note-{key}"));
        assert!(note.done);
        assert_eq!(
            note.kind,
            ChatItemKind::Note {
                text: answer_note(&ChatAnswer::Deny)
            }
        );
        assert!(chat.state().requests.is_empty());
        assert!(chat.answer(&key, &ChatAnswer::Deny).is_err());
    }
}

#[test]
fn codex_menu_skills_and_shell_unwrapping_follow_public_rules() {
    let skills = json!({"data":[{"skills":[{"name":"check","description":"Check files","path":"/fixture/check"},{"name":"edit","description":"Edit files","path":"/fixture/edit"}]},{"skills":[{"name":"check","description":"duplicate","path":"/fixture/duplicate"}]}]});
    let menu = codex_menu(
        &json!({"data":[{"id":"visible","displayName":"Visible"},{"id":"hidden","displayName":"Hidden","hidden":true}]}),
        &json!({"data":[{"mode":"plan","name":"Plan"}]}),
        &json!({"data":[{"id":":safe"},{"id":":blocked","allowed":false}]}),
        &skills,
    );
    assert_eq!(
        serde_json::to_value(menu).unwrap(),
        json!([
            {"label":"/compact","description":"resumir la conversación","group":"comandos","action":{"kind":"command","command":"compact","args":{}}},
            {"label":"/plan","description":"Plan","group":"modos","action":{"kind":"command","command":"mode","args":{"mode":"plan"}}},
            {"label":"/model visible","description":"Visible","group":"modelos","action":{"kind":"command","command":"model","args":{"model":"visible"}}},
            {"label":"/permisos safe","description":"","group":"permisos","action":{"kind":"command","command":"permissions","args":{"profile":":safe"}}},
            {"label":"$check","description":"Check files","group":"skills","action":{"kind":"insert","text":"$check "}},
            {"label":"$edit","description":"Edit files","group":"skills","action":{"kind":"insert","text":"$edit "}}
        ])
    );
    assert_eq!(
        skill_inputs("Use $edit $unknown $check $edit", &skills),
        vec![
            json!({"type":"skill","name":"edit","path":"/fixture/edit"}),
            json!({"type":"skill","name":"check","path":"/fixture/check"})
        ]
    );
    for (input, expected) in [
        ("/bin/bash -lc 'echo hi'", "echo hi"),
        ("zsh -c \"echo hi\"", "echo hi"),
        ("sh -c pwd", "pwd"),
        ("echo bash -c 'hi'", "echo bash -c 'hi'"),
        ("fish -c 'pwd'", "fish -c 'pwd'"),
    ] {
        assert_eq!(unwrap_shell(input), expected);
    }
}
