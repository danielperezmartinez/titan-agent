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
    let before = text.get(..cursor)?;
    if let Some(query) = before.strip_prefix('/')
        && !query.contains(char::is_whitespace)
    {
        return Some(Trigger {
            kind: TriggerKind::Slash,
            start: 0,
            query: query.to_string(),
        });
    }
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let query = before[start..].strip_prefix('@')?;
    Some(Trigger {
        kind: TriggerKind::At,
        start,
        query: query.to_string(),
    })
}

/// The entries that match `query`, by index in `labels`: without case,
/// first those whose label (without a leading `/`, `$` or `@`) starts with
/// the query, then those that contain it, each group in the given order. An
/// empty query keeps them all.
pub fn filter(labels: &[&str], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let bare = |label: &str| {
        label
            .strip_prefix(['/', '$', '@'])
            .unwrap_or(label)
            .to_lowercase()
    };
    let starts = (0..labels.len()).filter(|&i| bare(labels[i]).starts_with(&query));
    let contains = (0..labels.len()).filter(|&i| {
        let label = bare(labels[i]);
        !label.starts_with(&query) && label.contains(&query)
    });
    starts.chain(contains).collect()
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
        if self.len > 0 {
            self.index = (self.index + self.len - 1) % self.len;
        }
    }

    pub fn down(&mut self) {
        if self.len > 0 {
            self.index = (self.index + 1) % self.len;
        }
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
    let range = trigger.start..cursor;
    match action {
        MenuAction::Insert { text } => Accept::Replace {
            range,
            text: text.clone(),
        },
        MenuAction::Command { command, args } => Accept::Command {
            command: command.clone(),
            args: args.clone(),
            range,
        },
        MenuAction::Terminal { text } => Accept::Terminal {
            text: text.clone(),
            range,
        },
    }
}

/// The rows shown of a menu whose selection is `selection`, at most `rows`
/// of them: the window follows the selection.
pub fn window(selection: &Selection, rows: usize) -> Range<usize> {
    let shown = rows.min(selection.len);
    let start = selection
        .index
        .saturating_sub(shown.saturating_sub(1))
        .min(selection.len - shown);
    start..start + shown
}

/// Whether `trigger` still opens the menu with this text and cursor (the
/// cursor may have moved away without the text changing).
pub fn still_open(trigger: &Trigger, text: &str, cursor: usize) -> bool {
    self::trigger(text, cursor)
        .is_some_and(|now| now.kind == trigger.kind && now.start == trigger.start)
}
