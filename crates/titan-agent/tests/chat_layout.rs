//! Own tests of how the chat lays out turns and reads the agent's markdown.

use titan_agent::chat::rows;
use titan_agent::markdown::{Inline, MdLine, inline, parse};
use titan_agent_core::chat::{ChatItem, ChatItemKind};

fn item(id: &str, kind: ChatItemKind) -> ChatItem {
    ChatItem {
        id: id.into(),
        turn: "t".into(),
        done: true,
        kind,
    }
}

fn user(id: &str) -> ChatItem {
    item(
        id,
        ChatItemKind::User {
            text: "hola".into(),
        },
    )
}

fn agent(id: &str) -> ChatItem {
    item(id, ChatItemKind::Agent { text: "ok".into() })
}

fn thinking(id: &str) -> ChatItem {
    item(id, ChatItemKind::Reasoning { text: "…".into() })
}

fn command(id: &str) -> ChatItem {
    item(
        id,
        ChatItemKind::Command {
            command: "ls".into(),
            exit_code: Some(0),
        },
    )
}

#[test]
fn one_block_per_turn_and_one_thinking_per_stretch() {
    let items = [
        user("u1"),
        thinking("r1"),
        command("c1"),
        thinking("r2"),
        agent("a1"),
        thinking("r3"),
        agent("a2"),
        user("u2"),
        user("u3"),
        agent("a3"),
    ];
    let got: Vec<(&str, bool)> = rows(&items)
        .iter()
        .map(|r| (items[r.index].id.as_str(), r.starts_turn))
        .collect();
    assert_eq!(
        got,
        [
            ("u1", true),
            ("r1", true),
            ("c1", false),
            ("a1", false),
            ("r3", false),
            ("a2", false),
            ("u2", true),
            ("u3", true),
            ("a3", true),
        ]
    );
}

#[test]
fn a_chat_that_starts_with_the_agent_opens_a_block() {
    let items = [agent("a1"), command("c1")];
    let starts: Vec<bool> = rows(&items).iter().map(|r| r.starts_turn).collect();
    assert_eq!(starts, [true, false]);
}

#[test]
fn markdown_lines() {
    let text =
        "# Título\n\n- uno\n  - dos\n3. tres\n> cita\n---\n```rust\nlet a = 1;\n\n```\ntexto";
    assert_eq!(
        parse(text),
        vec![
            MdLine::Heading {
                level: 1,
                text: "Título".into()
            },
            MdLine::Blank,
            MdLine::Item {
                depth: 0,
                marker: "·".into(),
                text: "uno".into()
            },
            MdLine::Item {
                depth: 1,
                marker: "·".into(),
                text: "dos".into()
            },
            MdLine::Item {
                depth: 0,
                marker: "3.".into(),
                text: "tres".into()
            },
            MdLine::Quote("cita".into()),
            MdLine::Rule,
            MdLine::Code(vec!["let a = 1;".into(), String::new()]),
            MdLine::Text("texto".into()),
        ]
    );
}

#[test]
fn an_unclosed_fence_runs_to_the_end() {
    assert_eq!(
        parse("```\na\n#b"),
        vec![MdLine::Code(vec!["a".into(), "#b".into()])]
    );
    assert_eq!(
        parse("#sin espacio"),
        vec![MdLine::Text("#sin espacio".into())]
    );
}

#[test]
fn inline_marks() {
    let (text, spans) = inline("usa `cargo` y **ya** o *no*");
    assert_eq!(text, "usa cargo y ya o no");
    assert_eq!(
        spans,
        vec![
            (4..9, Inline::Code),
            (12..14, Inline::Bold),
            (17..19, Inline::Italic),
        ]
    );
    // Unpaired marks and padded asterisks stay as text.
    assert_eq!(inline("a * b * c").0, "a * b * c");
    assert_eq!(inline("2 ** 3 y `x").0, "2 ** 3 y `x");
    assert_eq!(inline("ñ **é**").1, vec![(3..5, Inline::Bold)]);
}
