//! Own tests of how the chat lays out turns and reads the agent's markdown.

use titan_agent::chat::{DiffLine, command_title, diff_body, preview, rows};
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
            images: Vec::new(),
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
            tool: None,
            output: None,
            duration_ms: None,
        },
    )
}

#[test]
fn one_thinking_per_stretch_and_none_without_text() {
    let empty = item(
        "r0",
        ChatItemKind::Reasoning {
            text: String::new(),
        },
    );
    let items = [
        user("u1"),
        empty,
        thinking("r1"),
        command("c1"),
        thinking("r2"),
        agent("a1"),
        thinking("r3"),
        agent("a2"),
    ];
    let got: Vec<&str> = rows(&items).iter().map(|r| items[*r].id.as_str()).collect();
    assert_eq!(got, ["u1", "r1", "c1", "a1", "r3", "a2"]);
}

#[test]
fn commands_read_as_in_claude_code() {
    let title = |c: &str, t, open| {
        let (name, rest) = command_title(c, t, open);
        format!("{name}{rest}")
    };
    assert_eq!(title("cargo test", Some("Bash"), false), "Bash(cargo test)");
    assert_eq!(
        title("Read src/a.rs", Some("Read"), false),
        "Read(src/a.rs)"
    );
    assert_eq!(title("ListAgents", Some("ListAgents"), false), "ListAgents");
    assert_eq!(title("ls", None, false), "$ ls");
    assert_eq!(title("a\nb\nc\nd", Some("Bash"), false), "Bash(a\nb…)");
    assert_eq!(title("a\nb\nc\nd", Some("Bash"), true), "Bash(a\nb\nc\nd)");
    assert_eq!(preview("1\n2\n3\n4\n5", 3, false), ("1\n2\n3".into(), 2));
    assert_eq!(preview("1\n2\n3\n4", 3, false), ("1\n2\n3\n4".into(), 0));
}

#[test]
fn a_diff_without_its_headers() {
    let (lines, added, removed) = diff_body("--- /w/a\n+++ /w/a\n@@ @@\n-uno\n+dos\n+tres");
    assert_eq!((added, removed), (2, 1));
    assert_eq!(lines[0], (DiffLine::Removed, "-uno"));
    assert_eq!(lines.len(), 3);
}

#[test]
fn tables_are_drawn() {
    let text = "antes\n| Uno | `Dos` |\n|---|:-:|\n| a | b \\| c |\n| solo |\ndespués";
    assert_eq!(
        parse(text),
        vec![
            MdLine::Text("antes".into()),
            MdLine::Table(vec![
                "┌──────┬───────┐".into(),
                "│ Uno  │ Dos   │".into(),
                "├──────┼───────┤".into(),
                "│ a    │ b | c │".into(),
                "├──────┼───────┤".into(),
                "│ solo │       │".into(),
                "└──────┴───────┘".into(),
            ]),
            MdLine::Text("después".into()),
        ]
    );
    let long = format!("| {} |\n|---|", "palabra ".repeat(12));
    let MdLine::Table(lines) = &parse(&long)[0] else {
        panic!("a table");
    };
    assert_eq!(lines.len(), 5, "{lines:?}");
    // Without its dashes it is text (it may still be streaming).
    assert_eq!(parse("| a | b |"), vec![MdLine::Text("| a | b |".into())]);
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
