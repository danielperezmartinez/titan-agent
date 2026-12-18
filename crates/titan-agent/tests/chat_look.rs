//! Own tests of which blocks each CLI shows in its conversation.

use std::collections::HashSet;

use titan_agent::chat_look::{Look, Row, look_rows, took, took_exact};
use titan_agent_core::chat::{ChatItem, ChatItemKind, ChatRequest, Question, RequestKind};
use titan_agent_core::session::AgentCli;

fn item(id: &str, turn: &str, kind: ChatItemKind) -> ChatItem {
    ChatItem {
        id: id.into(),
        turn: turn.into(),
        done: true,
        kind,
    }
}

fn user(id: &str, turn: &str) -> ChatItem {
    item(
        id,
        turn,
        ChatItemKind::User {
            text: "haz".into(),
            images: Vec::new(),
        },
    )
}

fn agent(id: &str, turn: &str) -> ChatItem {
    item(id, turn, ChatItemKind::Agent { text: "ya".into() })
}

fn command(id: &str, turn: &str) -> ChatItem {
    let kind = ChatItemKind::Command {
        command: format!("make {id}"),
        exit_code: Some(0),
        tool: None,
        output: None,
        duration_ms: None,
    };
    item(id, turn, kind)
}

fn edit(id: &str, turn: &str) -> ChatItem {
    let kind = ChatItemKind::FileChange {
        paths: vec!["a.rs".into()],
        diff: "+a".into(),
    };
    item(id, turn, kind)
}

fn end(turn: &str, error: Option<&str>) -> ChatItem {
    let kind = ChatItemKind::TurnEnd {
        duration_ms: Some(248_000),
        at: Some(10),
        error: error.map(str::to_string),
    };
    item(&format!("end-{turn}"), turn, kind)
}

/// The rows as text: an item's id (`>` inside a fold) or a fold's title.
fn shown(look: AgentCli, items: &[ChatItem], asked: &[&str], open: &[&str]) -> Vec<String> {
    let requests: Vec<ChatRequest> = asked
        .iter()
        .map(|id| ChatRequest {
            id: format!("asked-{id}"),
            turn: String::new(),
            kind: RequestKind::Question { questions: vec![] },
        })
        .collect();
    let open: HashSet<String> = open.iter().map(|id| id.to_string()).collect();
    look_rows(Look::of(look), items, &requests, &open)
        .iter()
        .map(|row| match row {
            Row::Item { at, inside } => {
                format!("{}{}", if *inside { ">" } else { "" }, items[*at].id)
            }
            Row::Fold(fold) => fold.title.clone(),
        })
        .collect()
}

#[test]
fn codex_folds_a_finished_turn_and_groups_the_one_that_runs() {
    let items = [
        user("u1", "t1"),
        agent("a1", "t1"),
        command("c1", "t1"),
        edit("e1", "t1"),
        agent("a2", "t1"),
        end("t1", None),
        user("u2", "t2"),
        command("c2", "t2"),
        command("c3", "t2"),
        agent("a3", "t2"),
        command("c4", "t2"),
        edit("e2", "t2"),
    ];
    assert_eq!(
        shown(AgentCli::Codex, &items, &[], &[]),
        [
            "u1",
            "Trabajó 4m 8s · 2 acciones · editó 1 fichero",
            "a2",
            "u2",
            "2 acciones · Ejecutó make c3",
            "a3",
            "1 acción · Ejecutó make c4",
            "e2",
        ]
    );
    let open = shown(AgentCli::Codex, &items, &[], &["turn-t1", "fold-c2"]);
    assert_eq!(open[2..6], [">a1", ">c1", ">e1", "a2"]);
    assert_eq!(open[8..10], [">c2", ">c3"]);
    // Claude Code shows every step.
    assert_eq!(shown(AgentCli::ClaudeCode, &items, &[], &[]).len(), 12);
}

#[test]
fn a_turn_that_asks_or_fails_stays_open_and_a_waiting_question_is_not_twice() {
    let asked = item(
        "q",
        "t",
        ChatItemKind::Asked {
            questions: vec![Question {
                id: "0".into(),
                header: String::new(),
                question: "¿?".into(),
                options: vec![],
                other: true,
                multi: false,
            }],
        },
    );
    let items = [user("u", "t"), asked, agent("a", "t"), end("t", None)];
    assert_eq!(
        shown(AgentCli::Codex, &items, &["q"], &[]),
        ["u", "a", "end-t"]
    );
    assert_eq!(
        shown(AgentCli::Codex, &items, &[], &[]),
        ["u", "q", "a", "end-t"]
    );
    let failed = [
        user("u", "t"),
        command("c", "t"),
        agent("a", "t"),
        end("t", Some("interrumpido")),
    ];
    assert_eq!(
        shown(AgentCli::Codex, &failed, &[], &[]),
        ["u", "1 acción · Ejecutó make c", "a", "end-t"]
    );
}

#[test]
fn a_fold_says_when_its_last_action_failed() {
    let mut broken = command("c", "t");
    if let ChatItemKind::Command { exit_code, .. } = &mut broken.kind {
        *exit_code = Some(101);
    }
    assert_eq!(
        shown(AgentCli::Codex, &[broken], &[], &[]),
        ["1 acción · Ejecutó make c · falló"]
    );
}

#[test]
fn durations_as_codex_writes_them() {
    assert_eq!(
        [21_000, 248_000, 3_720_000].map(took),
        ["21s", "4m 8s", "1h 2m"]
    );
    assert_eq!(
        [186, 2_140, 61_000].map(took_exact),
        ["186ms", "2.1s", "1m 1s"]
    );
}
