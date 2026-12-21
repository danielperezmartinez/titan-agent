//! The text the user selects in a conversation (docs/Decisiones visuales/
//! Conversación con el aspecto de Claude Code.md). The conversation is
//! painted as many pieces of text; a selection goes from a spot of one to a
//! spot of another. Pure: the view says where each piece is and paints it.

use std::collections::HashMap;
use std::ops::Range;

/// A place in the conversation: a byte of a piece of text of an item. Kept
/// by the item's id, so it stays where it is when the conversation grows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub item: String,
    pub part: usize,
    pub byte: usize,
}

/// One painted text, in reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub item: String,
    pub part: usize,
    /// What goes before it in the copied text and is not selectable: the
    /// blank lines above it (`\n` each) and its marker (`- `, `> `).
    pub lead: String,
    pub text: String,
}

/// From where the button went down to where the pointer is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Spot,
    pub head: Spot,
}

/// A spot in reading order: row of its item, piece and byte.
type Place = (usize, usize, usize);

/// A selection in reading order, start before end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    start: Place,
    end: Place,
}

impl Selection {
    /// The selection in reading order, with the row of each item; `None`
    /// when it is empty or one of its items is gone.
    pub fn span(&self, rows: &HashMap<String, usize>) -> Option<Span> {
        let place = |s: &Spot| Some((*rows.get(&s.item)?, s.part, s.byte));
        let (a, b) = (place(&self.anchor)?, place(&self.head)?);
        (a != b).then(|| Span {
            start: a.min(b),
            end: a.max(b),
        })
    }
}

impl Span {
    /// The selected bytes of the piece `part` of the item in `row`, whose
    /// text is `text`; `None` when nothing of it is selected.
    pub fn of(&self, row: usize, part: usize, text: &str) -> Option<Range<usize>> {
        let here = (row, part);
        let (first, last) = ((self.start.0, self.start.1), (self.end.0, self.end.1));
        if here < first || here > last {
            return None;
        }
        let floor = |mut byte: usize| {
            byte = byte.min(text.len());
            while !text.is_char_boundary(byte) {
                byte -= 1;
            }
            byte
        };
        let from = if here == first {
            floor(self.start.2)
        } else {
            0
        };
        let to = if here == last {
            floor(self.end.2)
        } else {
            text.len()
        };
        Some(from..to.max(from))
    }
}

/// The selected text as it reads: a line per piece, with its blank lines
/// and, when the piece is selected from its start, its marker.
pub fn copied(
    pieces: &[Piece],
    selection: &Selection,
    rows: &HashMap<String, usize>,
) -> Option<String> {
    let span = selection.span(rows)?;
    let mut out = String::new();
    let mut first = true;
    for piece in pieces {
        let Some(row) = rows.get(&piece.item) else {
            continue;
        };
        let Some(range) = span.of(*row, piece.part, &piece.text) else {
            continue;
        };
        let marker = piece.lead.trim_start_matches('\n');
        if !first {
            out.push('\n');
            out.push_str(&piece.lead);
        } else if range.start == 0 && !range.is_empty() {
            out.push_str(marker);
        }
        first = false;
        out.push_str(&piece.text[range]);
    }
    (!out.is_empty()).then_some(out)
}

/// The word at `byte` (letters, digits and what paths and names have), or
/// the one character there.
pub fn word_at(text: &str, byte: usize) -> Range<usize> {
    let word = |c: char| c.is_alphanumeric() || "_-./~:@".contains(c);
    let mut at = byte.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let start = text[..at]
        .char_indices()
        .rev()
        .take_while(|(_, c)| word(*c))
        .last()
        .map_or(at, |(i, _)| i);
    let end = text[at..]
        .char_indices()
        .take_while(|(_, c)| word(*c))
        .last()
        .map_or(at, |(i, c)| at + i + c.len_utf8());
    if start < end {
        return start..end;
    }
    at..text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
}
