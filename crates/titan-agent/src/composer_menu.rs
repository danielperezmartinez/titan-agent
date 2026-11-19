//! The menu of the text field (docs/Decisiones visuales/Conversación de
//! sesión y campo de texto común.md): when `/` or `@` opens it, what it
//! filters, how the selection moves and what accepting an entry does to the
//! text. Pure, so the view only paints it.

use std::collections::BTreeMap;
use std::ops::Range;

use titan_agent_core::chat::MenuAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerKind {
    /// `/` at the very start of the field: commands, models, skills…
    Slash,
    /// `@` at the start of a word: files of the session's folder.
    At,
}

/// What opened the menu and what is typed after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    pub kind: TriggerKind,
    /// Byte offset of the `/` or `@`.
    pub start: usize,
    /// The text between the `/` or `@` and the cursor.
    pub query: String,
}

/// The menu the field shows with `text` and the cursor at byte `cursor`:
/// - `Slash` when the text starts with `/` and there is no whitespace
///   between it and the cursor (the cursor is after the `/`);
/// - `At` when the word that ends at the cursor (from the last whitespace
///   before it, or the start) starts with `@`;
/// - otherwise `None`.
pub fn trigger(text: &str, cursor: usize) -> Option<Trigger> {
    let _ = (text, cursor);
    todo!()
}

/// The entries that match `query`, by index in `labels`: without case,
/// first those whose label (without a leading `/`, `$` or `@`) starts with
/// the query, then those that contain it, each group in the given order. An
/// empty query keeps them all.
pub fn filter(labels: &[&str], query: &str) -> Vec<usize> {
    let _ = (labels, query);
    todo!()
}

/// The highlighted row of a menu of `len` rows; ↑ and ↓ wrap around.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Selection {
    pub index: usize,
    pub len: usize,
}

impl Selection {
    pub fn new(len: usize) -> Selection {
        Selection { index: 0, len }
    }

    pub fn up(&mut self) {
        todo!()
    }

    pub fn down(&mut self) {
        todo!()
    }
}

/// What accepting an entry does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accept {
    /// Replace `range` of the text (the trigger and its query) with `text`;
    /// the cursor goes to the end of it.
    Replace { range: Range<usize>, text: String },
    /// Run this command of the daemon and clear the trigger from the text.
    Command {
        command: String,
        args: BTreeMap<String, String>,
        range: Range<usize>,
    },
    /// Open the terminal with `text` typed (Claude Code's own commands) and
    /// clear the trigger from the text.
    Terminal { text: String, range: Range<usize> },
}

/// Accepting `action` with `trigger` open and the cursor at `cursor`: the
/// range is always `trigger.start..cursor`.
pub fn accept(trigger: &Trigger, cursor: usize, action: &MenuAction) -> Accept {
    let _ = (trigger, cursor, action);
    todo!()
}
