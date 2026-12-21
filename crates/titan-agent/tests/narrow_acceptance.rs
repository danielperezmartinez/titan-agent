use gpui::{Keystroke, Modifiers};
use serde_json::json;
use titan_agent::composer::{EditKey, EnterMode, edit_key, edit_key_in};
use titan_agent::narrow::*;
use titan_agent_core::chat::{ChatAnswer, ChatRequest, Question, RequestKind};
use titan_agent_core::monitor::{
    MESSAGE_LIVE_MS, TaskId, board, director_of, run_of, team_project,
};
use titan_agent_core::protocol::{PendingRequest, TeamTask};
use titan_agent_core::session::{Session, SessionState};
use titan_agent_core::time::ago;

#[test]
fn layout_boundary_and_provisional_values() {
    assert_eq!(NARROW_BELOW, 700.0);
    for (width, expected) in [
        (699.9, Layout::Narrow),
        (700.0, Layout::Wide),
        (450.0, Layout::Narrow),
        (1440.0, Layout::Wide),
    ] {
        assert_eq!(layout_for(width), expected);
    }
    assert_eq!(
        (NARROW_CHAT_TEXT, NARROW_CHAT_LINE, TOUCH_MIN),
        (15.0, 22.0, 44.0)
    );
    assert_eq!(EDITOR_ENTER, EnterMode::Newline);
    assert_eq!(TEAMS_SCOPE, TeamsScope::All);
}

#[test]
fn navigation_and_escape_unwind_one_layer() {
    let mut nav = NarrowNav::default();
    assert_eq!(
        nav,
        NarrowNav {
            tab: Tab::Sessions,
            screen: Screen::Root,
            editor: None
        }
    );
    assert!(!nav.open_detail());
    nav.open_tab(Tab::Inbox);
    nav.open_editor("cl:overlay");
    assert_eq!(nav.session(), None);
    nav.open_session("cl:alpha");
    assert_eq!(nav.editor, None);
    assert_eq!(nav.tab, Tab::Inbox);
    assert_eq!(nav.session(), Some("cl:alpha"));
    assert!(nav.open_detail());
    assert_eq!(nav.screen, Screen::Detail("cl:alpha".into()));
    assert!(!nav.open_detail());
    nav.open_editor("cl:overlay");
    let before = nav.clone();
    assert_eq!(nav.escape(true), Back::Menu);
    assert_eq!(nav, before);
    assert_eq!(nav.escape(false), Back::Editor);
    assert_eq!(nav.editor, None);
    assert_eq!(nav.screen, before.screen);
    assert_eq!(nav.session(), Some("cl:alpha"));
    assert_eq!(nav.escape(false), Back::Detail);
    assert_eq!(nav.screen, Screen::Conversation("cl:alpha".into()));
    assert_eq!(nav.escape(false), Back::Conversation);
    assert_eq!(nav.screen, Screen::Root);
    assert_eq!(nav.tab, Tab::Inbox);
    assert_eq!(nav.escape(false), Back::Nothing);
    for tab in [Tab::Sessions, Tab::Inbox, Tab::Teams, Tab::New] {
        nav.open_tab(tab);
        nav.open_session("cl:alpha");
        nav.open_editor("cl:alpha");
        nav.open_tab(tab);
        assert_eq!(
            nav,
            NarrowNav {
                tab,
                screen: Screen::Root,
                editor: None
            }
        );
    }
}

#[test]
fn live_layout_targets_and_tab_visibility() {
    for new_open in [false, true] {
        let nav = NarrowNav::entering(Some("cl:alpha"), new_open);
        assert_eq!(
            nav,
            NarrowNav {
                tab: Tab::Sessions,
                screen: Screen::Conversation("cl:alpha".into()),
                editor: None
            }
        );
    }
    assert_eq!(NarrowNav::entering(None, false), NarrowNav::default());
    assert_eq!(
        NarrowNav::entering(None, true),
        NarrowNav {
            tab: Tab::New,
            screen: Screen::Root,
            editor: None
        }
    );
    let mut nav = NarrowNav::default();
    for tab in [Tab::Sessions, Tab::Inbox, Tab::Teams, Tab::New] {
        nav.open_tab(tab);
        assert_eq!(
            nav.wide(),
            if tab == Tab::New {
                WideTarget::New
            } else {
                WideTarget::Keep
            }
        );
        assert!(nav.tabs_visible(false));
        assert!(!nav.tabs_visible(true));
        nav.open_editor("cl:overlay");
        assert_eq!(nav.wide(), WideTarget::Session("cl:overlay".into()));
        assert!(!nav.tabs_visible(false));
        assert!(!nav.tabs_visible(true));
    }
    nav.open_session("cl:alpha");
    for detail in [false, true] {
        if detail {
            assert!(nav.open_detail());
        }
        assert!(nav.tabs_visible(false));
        assert!(!nav.tabs_visible(true));
        nav.open_editor("cl:overlay");
        assert_eq!(nav.wide(), WideTarget::Session("cl:alpha".into()));
        assert!(!nav.tabs_visible(false));
        nav.escape(false);
    }
}

#[test]
fn editor_enter_modes_preserve_other_keys() {
    for (modifiers, expected) in [
        (Modifiers::default(), Some(EditKey::ShiftEnter)),
        (
            Modifiers {
                control: true,
                ..Default::default()
            },
            Some(EditKey::Enter),
        ),
        (
            Modifiers {
                shift: true,
                ..Default::default()
            },
            Some(EditKey::ShiftEnter),
        ),
        (
            Modifiers {
                alt: true,
                ..Default::default()
            },
            None,
        ),
    ] {
        let key = Keystroke {
            modifiers,
            key: "enter".into(),
            key_char: None,
        };
        assert_eq!(edit_key_in(&key, EnterMode::Newline), expected);
        assert_eq!(edit_key_in(&key, EnterMode::Send), edit_key(&key));
    }
    for name in ["tab", "up", "escape", "a"] {
        for modifiers in [
            Modifiers::default(),
            Modifiers {
                shift: true,
                ..Default::default()
            },
        ] {
            let key = Keystroke {
                modifiers,
                key: name.into(),
                key_char: None,
            };
            for mode in [EnterMode::Send, EnterMode::Newline] {
                assert_eq!(edit_key_in(&key, mode), edit_key(&key));
            }
        }
    }
}

fn session(key: &str, state: &str) -> Session {
    let state = match state {
        "finished" => json!({"finished":{"failed":false}}),
        "failed" => json!({"finished":{"failed":true}}),
        other => json!(other),
    };
    serde_json::from_value(
        json!({"key":key,"agent":"claude_code","cli_id":key,"name":key,
        "cwd":"/fixture/project","project_root":"/fixture/project","project":"project",
        "kind":"background","state":state,"started_at_ms":1000}),
    )
    .unwrap()
}
fn pending(session: &str, id: &str, since_ms: i64) -> PendingRequest {
    PendingRequest {
        session: session.into(),
        request: ChatRequest {
            id: id.into(),
            turn: "turn-fixture".into(),
            kind: RequestKind::Command {
                command: format!("echo {id}\nignored"),
                cwd: None,
                reason: None,
            },
        },
        since_ms,
    }
}

#[test]
fn session_chips_rows_and_request_summaries() {
    let sessions: Vec<_> = ["working", "needs_you", "waiting", "finished", "failed"]
        .into_iter()
        .map(|state| session(state, state))
        .collect();
    assert_eq!(
        chip_counts(&sessions),
        ChipCounts {
            all: 5,
            working: 1,
            needs_you: 1,
            waiting: 1
        }
    );
    for s in &sessions {
        for chip in [Chip::All, Chip::Working, Chip::NeedsYou, Chip::Waiting] {
            let expected = match chip {
                Chip::All => true,
                Chip::Working => s.state == SessionState::Working,
                Chip::NeedsYou => s.state == SessionState::NeedsYou,
                Chip::Waiting => s.state == SessionState::Waiting,
            };
            assert_eq!(chip_keeps(chip, s.state), expected);
        }
    }
    let mut s = session("cl:child", "working");
    s.model = Some("fixture-model".into());
    s.facts.branch = Some("fixture-branch".into());
    let row = row_lines(&s, &[], &[], None, 13000);
    assert_eq!(
        row,
        RowLines {
            since: ago(1000, 13000),
            context: "fixture-model".into(),
            third: Third::Plain("project · fixture-branch".into())
        }
    );
    s.state_since_ms = Some(12000);
    assert_eq!(
        row_lines(&s, &[], &[], None, 13000).since,
        ago(12000, 13000)
    );
    s.state_since_ms = None;
    s.started_at_ms = None;
    s.model = None;
    s.facts.branch = None;
    assert_eq!(
        row_lines(&s, &[], &[], None, 13000),
        RowLines {
            since: "".into(),
            context: "".into(),
            third: Third::Plain("project".into())
        }
    );
    let parent = session("cl:parent", "working");
    s.parent = Some(parent.key.clone());
    assert_eq!(row_lines(&s, &[], &[], None, 13000).context, "");
    assert_eq!(
        row_lines(&s, &[parent], &[], None, 13000).context,
        "de cl:parent"
    );
    assert_eq!(
        row_lines(&s, &[], &[], Some(3), 13000).context,
        "equipo de 3"
    );
    for (state, context) in [("finished", "terminada"), ("failed", "falló")] {
        s.state = session("other", state).state;
        assert_eq!(row_lines(&s, &[], &[], Some(3), 13000).context, context);
    }
    s.state = SessionState::NeedsYou;
    assert_eq!(
        row_lines(&s, &[], &[], None, 13000).third,
        Third::Asks("te necesita".into())
    );
    let requests = [
        pending("cl:child", "new", 20),
        pending("cl:other", "unrelated", 1),
        pending("cl:child", "old", 10),
    ];
    assert_eq!(
        row_lines(&s, &[], &requests, None, 13000).third,
        Third::Asks("$ echo old".into())
    );
    let cases = [
        (requests[0].request.kind.clone(), "$ echo new"),
        (
            RequestKind::Files {
                paths: vec!["/fixture/one.rs".into()],
                diff: "".into(),
                reason: None,
            },
            "editar one.rs",
        ),
        (
            RequestKind::Files {
                paths: vec!["a".into(), "b".into()],
                diff: "".into(),
                reason: None,
            },
            "editar 2 ficheros",
        ),
        (RequestKind::Question { questions: vec![] }, "pregunta"),
        (
            RequestKind::Question {
                questions: vec![Question {
                    id: "q".into(),
                    header: "Header".into(),
                    question: "First line\nSecond line".into(),
                    options: vec![],
                    other: true,
                    multi: false,
                }],
            },
            "First line",
        ),
        (
            RequestKind::Elicitation {
                server: "fixture".into(),
                message: "First\nSecond".into(),
            },
            "fixture: First",
        ),
        (
            RequestKind::Plan {
                plan: "Fixture plan".into(),
            },
            "aprobar un plan",
        ),
    ];
    for (kind, expected) in cases {
        assert_eq!(request_summary(&kind), expected);
    }
}

#[test]
fn inbox_order_answer_words_and_recent_history() {
    let requests = vec![
        pending("cl:b", "a", 10),
        pending("cl:a", "z", 10),
        pending("cl:a", "a", 10),
        pending("cl:z", "old", 1),
    ];
    assert_eq!(
        inbox(&requests),
        vec![
            requests[3].clone(),
            requests[2].clone(),
            requests[1].clone(),
            requests[0].clone()
        ]
    );
    let answers = [
        (ChatAnswer::Allow { session: false }, "permitido"),
        (
            ChatAnswer::Allow { session: true },
            "permitido en esta sesión",
        ),
        (ChatAnswer::Deny, "denegado"),
        (ChatAnswer::Cancel, "cancelado"),
        (
            ChatAnswer::Answers {
                answers: [("z".into(), "last".into()), ("a".into(), "first".into())].into(),
            },
            "respondido: first, last",
        ),
        (
            ChatAnswer::Reject {
                reason: "Fixture reason".into(),
            },
            "rechazado",
        ),
        (ChatAnswer::Terminal, "al terminal"),
    ];
    for (answer, expected) in answers {
        assert_eq!(answer_word(&answer), expected);
    }
    assert_eq!(ANSWERED_KEPT, 5);
    let mut history = vec![];
    for at_ms in 0..8 {
        let item = Answered {
            session: format!("cl:{at_ms}"),
            name: "Fixture".into(),
            summary: "Question".into(),
            answer: "Answer".into(),
            at_ms,
        };
        remember_answer(&mut history, item.clone());
        assert_eq!(history.first(), Some(&item));
    }
    assert_eq!(
        history.iter().map(|item| item.at_ms).collect::<Vec<_>>(),
        vec![7, 6, 5, 4, 3]
    );
}

fn task(name: &str, root: &str, last_ms: i64, closed: bool) -> TeamTask {
    let created = json!({"v":1,"ts_ms":1000,"task":name,"type":"task_created","base":"main","base_commit":"c","branch":"b","worktree":"w","team":{"name":"t","director":"director","roles":[{"name":"director","cli":"claude","model":"opus","effort":null,"sandbox":null},{"name":"revisor","cli":"codex","model":"sol","effort":"high","sandbox":"read-only"}],"steps":[],"review_role":null,"max_review_rounds":1}});
    let mut events = vec![
        created,
        json!({"v":1,"ts_ms":last_ms,"task":name,"type":"brief_sent","from":"director","to":"revisor","turn":1,"text":"Review fixture"}),
    ];
    if closed {
        events.push(json!({"v":1,"ts_ms":last_ms+1,"task":name,"type":"task_closed"}));
    }
    TeamTask {
        project_root: root.into(),
        folder: root.into(),
        task: name.into(),
        events,
        created: None,
        totals: Default::default(),
        director_session: None,
    }
}

#[test]
fn open_team_cards_scope_order_and_latest_message() {
    let mut first = task("first", "/fixture/a", 2000, false);
    first.director_session = Some("cl:director".into());
    let teams = vec![
        first,
        task("closed", "/fixture/b", 9000, true),
        task("latest", "/fixture/b", 4000, false),
        TeamTask {
            events: vec![],
            ..task("empty", "/fixture/a", 1000, false)
        },
    ];
    let sessions = [session("cl:director", "working")];
    let cards = team_cards(&teams, &sessions, TeamsScope::All, None, 10000);
    assert_eq!(cards.len(), 2);
    for (card, task) in cards.iter().zip([&teams[2], &teams[0]]) {
        let run = run_of(task).unwrap();
        let director = director_of(task, &run, &sessions);
        assert_eq!(card.id, TaskId::of(task));
        assert_eq!(card.project_root, task.project_root);
        assert_eq!(card.project, team_project(task));
        assert_eq!(card.director, director.map(|s| s.key.clone()));
        assert_eq!(card.director_name, director.map(|s| s.name.clone()));
        assert_eq!(card.board, board(task, &run, &sessions, 10000));
    }
    assert_eq!(
        team_cards(
            &teams,
            &sessions,
            TeamsScope::Project,
            Some("/fixture/a"),
            10000
        ),
        vec![cards[1].clone()]
    );
    assert!(team_cards(&teams, &sessions, TeamsScope::Project, None, 10000).is_empty());
    let mut b = cards[0].board.clone();
    let message = b.messages.iter().max_by_key(|m| m.at_ms).unwrap().clone();
    let mut older = message.clone();
    older.at_ms -= 1000;
    older.text = "Older fixture".into();
    b.messages.push(older);
    assert_eq!(
        now_line(&b, message.at_ms + MESSAGE_LIVE_MS),
        Some(NowLine {
            from: message.from.clone(),
            to: message.to.clone(),
            text: message.text.clone(),
            live: true
        })
    );
    assert!(
        !now_line(&b, message.at_ms + MESSAGE_LIVE_MS + 1)
            .unwrap()
            .live
    );
    b.messages.clear();
    assert_eq!(now_line(&b, 10000), None);
}
