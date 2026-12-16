//! What is selected and copied of a conversation.

use std::collections::HashMap;

use titan_agent::selection::{Piece, Selection, Spot, copied, word_at};

fn piece(item: &str, part: usize, lead: &str, text: &str) -> Piece {
    Piece {
        item: item.into(),
        part,
        lead: lead.into(),
        text: text.into(),
    }
}

fn spot(item: &str, part: usize, byte: usize) -> Spot {
    Spot {
        item: item.into(),
        part,
        byte,
    }
}

fn conversation() -> (Vec<Piece>, HashMap<String, usize>) {
    (
        vec![
            piece("u", 0, "", "hola ñandú"),
            piece("a", 0, "\n", "Lista:"),
            piece("a", 1, "\n- ", "uno"),
            piece("a", 2, "- ", "dos"),
        ],
        HashMap::from([("u".to_string(), 0), ("a".to_string(), 1)]),
    )
}

#[test]
fn the_copy_keeps_lines_blanks_and_markers_either_way() {
    let (pieces, rows) = conversation();
    let mut selection = Selection {
        anchor: spot("u", 0, 5),
        head: spot("a", 2, 2),
    };
    let text = "ñandú\n\nLista:\n\n- uno\n- do";
    assert_eq!(copied(&pieces, &selection, &rows).as_deref(), Some(text));
    std::mem::swap(&mut selection.anchor, &mut selection.head);
    assert_eq!(copied(&pieces, &selection, &rows).as_deref(), Some(text));
}

#[test]
fn one_piece_and_nothing() {
    let (pieces, rows) = conversation();
    let select = |from, to| Selection {
        anchor: spot("a", 1, from),
        head: spot("a", 1, to),
    };
    assert_eq!(copied(&pieces, &select(1, 3), &rows).as_deref(), Some("no"));
    assert_eq!(
        copied(&pieces, &select(0, 3), &rows).as_deref(),
        Some("- uno")
    );
    assert_eq!(copied(&pieces, &select(2, 2), &rows), None);
    let gone = Selection {
        anchor: spot("x", 0, 0),
        head: spot("a", 1, 2),
    };
    assert_eq!(copied(&pieces, &gone, &rows), None);
}

#[test]
fn a_shorter_text_or_half_a_letter_never_breaks() {
    let (pieces, rows) = conversation();
    let selection = Selection {
        anchor: spot("u", 0, 6),
        head: spot("u", 0, 99),
    };
    assert_eq!(copied(&pieces, &selection, &rows).as_deref(), Some("ñandú"));
}

#[test]
fn words() {
    let text = "mira src/año.rs, ya";
    assert_eq!(&text[word_at(text, 7)], "src/año.rs");
    // Right after a word it is still that word.
    assert_eq!(&text[word_at(text, 16)], "src/año.rs");
    assert_eq!(&text[word_at(text, 17)], " ");
    assert_eq!(&text[word_at(text, text.len())], "ya");
    assert_eq!(word_at("", 3), 0..0);
}
