use std::collections::BTreeMap;
use titan_agent::chat::{ChatView, DiffLine, diff_lines, plan_marker, prefix, status_line};
use titan_agent::composer_menu::{Accept, Selection, TriggerKind, accept, filter, trigger};
use titan_agent::conversation::{SessionBody, default_body, toggle_monitor, toggle_terminal};
use titan_agent_core::chat::*;
use titan_agent_core::monitor::TaskId;
use titan_agent_core::protocol::{ChatSnapshot, Event};
use titan_agent_core::session::AgentCli;

fn item(id: &str, text: &str) -> ChatItem {
    ChatItem {
        id: id.into(),
        turn: "turn".into(),
        done: true,
        kind: ChatItemKind::Agent { text: text.into() },
    }
}

#[test]
fn chat_view_updates_in_place_isolates_sessions_and_formats_blocks() {
    let mut view = ChatView::from_snapshot(ChatSnapshot {
        session: "cx:T".into(),
        items: vec![item("a", "first"), item("b", "second")],
        state: ChatState {
            session: "cx:T".into(),
            ..ChatState::default()
        },
    });
    assert_eq!(view.session, "cx:T");
    assert_eq!(view.items.len(), 2);
    assert_eq!(view.state.session, "cx:T");
    assert!(view.apply(&Event::ChatItem {
        session: "cx:T".into(),
        item: item("a", "updated")
    }));
    assert_eq!(view.items, vec![item("a", "updated"), item("b", "second")]);
    assert!(view.apply(&Event::ChatItem {
        session: "cx:T".into(),
        item: item("c", "third")
    }));
    let request = ChatRequest {
        id: "r".into(),
        turn: "turn".into(),
        kind: RequestKind::Elicitation {
            server: "fixture".into(),
            message: "Choose".into(),
        },
    };
    let event = Event::ChatRequest {
        session: "cx:T".into(),
        request: request.clone(),
    };
    assert!(view.apply(&event));
    assert!(view.apply(&event));
    assert_eq!(view.state.requests, vec![request]);
    let state = ChatState {
        session: "cx:T".into(),
        status: ChatStatus::Working,
        queue: vec![QueuedMessage {
            id: "q".into(),
            text: "later".into(),
        }],
        ..ChatState::default()
    };
    assert!(view.apply(&Event::ChatState(state.clone())));
    assert_eq!(view.state, state);
    let before = view.items.clone();
    for foreign in [
        Event::ChatItem {
            session: "cx:OTHER".into(),
            item: item("a", "wrong"),
        },
        Event::ChatState(ChatState {
            session: "cx:OTHER".into(),
            ..ChatState::default()
        }),
        Event::ChatRequest {
            session: "cx:OTHER".into(),
            request: ChatRequest {
                id: "foreign".into(),
                turn: "t".into(),
                kind: RequestKind::Question { questions: vec![] },
            },
        },
    ] {
        assert!(!view.apply(&foreign));
        assert_eq!(view.items, before);
        assert_eq!(view.state, state);
    }
    for (status, line) in [
        (ChatStatus::Idle, "libre · se envía ya"),
        (ChatStatus::Working, "trabajando · irá a la cola"),
        (ChatStatus::Waiting, "te necesita · responde arriba"),
        (
            ChatStatus::ReadOnly,
            "solo lectura: sesión interactiva en otro terminal",
        ),
        (
            ChatStatus::Unreadable,
            "no se puede leer la conversación con esta versión: usa el terminal",
        ),
    ] {
        assert_eq!(
            status_line(&ChatState {
                status,
                ..ChatState::default()
            }),
            line
        );
    }
    assert_eq!(
        prefix(
            &ChatItemKind::User { text: "hi".into() },
            AgentCli::Codex,
            "sample"
        ),
        Some("tú ›".into())
    );
    assert_eq!(
        prefix(&item("a", "hi").kind, AgentCli::Codex, "sample"),
        Some("cx sample ›".into())
    );
    assert_eq!(
        prefix(&item("a", "hi").kind, AgentCli::ClaudeCode, "sample"),
        Some("cl sample ›".into())
    );
    assert_eq!(
        prefix(
            &ChatItemKind::Reasoning {
                text: "think".into()
            },
            AgentCli::Codex,
            "sample"
        ),
        None
    );
    assert_eq!(
        diff_lines(
            "diff --git a/f b/f\nindex abc..def\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n-old\n+new\n same"
        ),
        vec![
            (DiffLine::Header, "diff --git a/f b/f"),
            (DiffLine::Header, "index abc..def"),
            (DiffLine::Header, "--- a/f"),
            (DiffLine::Header, "+++ b/f"),
            (DiffLine::Hunk, "@@ -1 +1 @@"),
            (DiffLine::Removed, "-old"),
            (DiffLine::Added, "+new"),
            (DiffLine::Context, " same")
        ]
    );
    for (status, marker) in [
        (PlanStatus::Pending, "[ ]"),
        (PlanStatus::InProgress, "[>]"),
        (PlanStatus::Completed, "[ok]"),
    ] {
        assert_eq!(plan_marker(status), marker);
    }
}

#[test]
fn composer_byte_triggers_ranking_selection_and_acceptance() {
    let slash = trigger("/mo tail", 3).unwrap();
    assert!(matches!(slash.kind, TriggerKind::Slash));
    assert_eq!(slash.start, 0);
    assert_eq!(slash.query, "mo");
    let text = "é \t@rés rest";
    let cursor = "é \t@rés".len();
    let at = trigger(text, cursor).unwrap();
    assert!(matches!(at.kind, TriggerKind::At));
    assert_eq!(at.start, "é \t".len());
    assert_eq!(at.query, "rés");
    for (text, cursor) in [
        ("/", 0),
        ("/model ", 7),
        ("/mo\n", 4),
        ("hello /mo", 9),
        ("hello", 5),
    ] {
        assert!(trigger(text, cursor).is_none(), "{text:?}");
    }
    assert_eq!(trigger("/", 1).unwrap().query, "");
    assert_eq!(trigger("line\n@file", 10).unwrap().start, 5);
    let labels = ["/remote", "$MODEL", "@mode", "/other", "/aModel"];
    assert_eq!(filter(&labels, "MO"), vec![1, 2, 0, 4]);
    assert_eq!(filter(&labels, ""), vec![0, 1, 2, 3, 4]);
    let mut selection = Selection::new(3);
    assert_eq!(selection.index, 0);
    selection.up();
    assert_eq!(selection.index, 2);
    selection.down();
    assert_eq!(selection.index, 0);
    selection.down();
    assert_eq!(selection.index, 1);
    selection.down();
    selection.down();
    assert_eq!(selection.index, 0);
    let mut empty = Selection::new(0);
    empty.up();
    empty.down();
    assert_eq!(empty.index, 0);
    match accept(
        &at,
        cursor,
        &MenuAction::Insert {
            text: "src/sample.rs".into(),
        },
    ) {
        Accept::Replace { range, text } => {
            assert_eq!(range, at.start..cursor);
            assert_eq!(text, "src/sample.rs");
        }
        _ => panic!("expected replacement"),
    }
    let args = BTreeMap::from([("model".into(), "fixture".into())]);
    match accept(
        &slash,
        3,
        &MenuAction::Command {
            command: "model".into(),
            args: args.clone(),
        },
    ) {
        Accept::Command {
            command,
            args: actual,
            range,
        } => {
            assert_eq!(command, "model");
            assert_eq!(actual, args);
            assert_eq!(range, 0..3);
        }
        _ => panic!("expected command"),
    }
    match accept(
        &slash,
        3,
        &MenuAction::Terminal {
            text: "/fixture".into(),
        },
    ) {
        Accept::Terminal { text, range } => {
            assert_eq!(text, "/fixture");
            assert_eq!(range, 0..3);
        }
        _ => panic!("expected terminal action"),
    }
}

#[test]
fn session_body_defaults_and_terminal_monitor_transitions() {
    assert!(matches!(default_body(AgentCli::Codex), SessionBody::Chat));
    // PR 3 (0.8.4): Claude Code has its chat too.
    assert!(matches!(
        default_body(AgentCli::ClaudeCode),
        SessionBody::Chat
    ));
    assert!(matches!(
        toggle_terminal(&SessionBody::Chat, AgentCli::Codex),
        SessionBody::Terminal
    ));
    assert!(matches!(
        toggle_terminal(&SessionBody::Terminal, AgentCli::Codex),
        SessionBody::Chat
    ));
    assert!(matches!(
        toggle_terminal(&SessionBody::Terminal, AgentCli::ClaudeCode),
        SessionBody::Chat
    ));
    let older = TaskId {
        folder: "/fixture/project".into(),
        task: "old".into(),
    };
    let recent = TaskId {
        folder: "/fixture/project".into(),
        task: "recent".into(),
    };
    assert!(matches!(
        toggle_terminal(
            &SessionBody::Monitor {
                task: older.clone()
            },
            AgentCli::Codex
        ),
        SessionBody::Terminal
    ));
    // The existing monitor convention supplies tasks newest first.
    match toggle_monitor(&SessionBody::Chat, &[recent.clone(), older]) {
        SessionBody::Monitor { task } => {
            assert_eq!(task.folder, recent.folder);
            assert_eq!(task.task, recent.task);
        }
        _ => panic!("expected latest task monitor"),
    }
}
