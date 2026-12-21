//! Undo and redo of the common text field: whole states of the text, one
//! per step. A step is a word typed, a run of deletions, or anything else
//! that changes the text at once (a paste, a key on a list…).

use crate::composer::ComposerText;

/// Steps kept at most.
const LIMIT: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edit {
    Type,
    Delete,
    Other,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    undo: Vec<ComposerText>,
    redo: Vec<ComposerText>,
    /// The kind of the last edit while the next one may join its step.
    open: Option<Edit>,
}

impl History {
    /// The text went from `before` to `after`.
    pub fn edited(&mut self, before: &ComposerText, after: &ComposerText) {
        if before.text == after.text {
            return;
        }
        let edit = kind(before, after);
        if edit == Edit::Other || self.open != Some(edit) {
            self.undo.push(settled(before));
            if self.undo.len() > LIMIT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        // The space after a word ends its step.
        let word_done = edit == Edit::Type
            && after.marked.is_none()
            && after.text[..after.cursor()].ends_with(char::is_whitespace);
        self.open = (edit != Edit::Other && !word_done).then_some(edit);
    }

    /// The cursor moved: what comes next is another step.
    pub fn moved(&mut self) {
        self.open = None;
    }

    pub fn undo(&mut self, now: &ComposerText) -> Option<ComposerText> {
        let before = self.undo.pop()?;
        self.redo.push(settled(now));
        self.open = None;
        Some(before)
    }

    pub fn redo(&mut self, now: &ComposerText) -> Option<ComposerText> {
        let after = self.redo.pop()?;
        self.undo.push(settled(now));
        self.open = None;
        Some(after)
    }
}

/// A state to go back to never has half a composition of the input method.
fn settled(text: &ComposerText) -> ComposerText {
    ComposerText {
        marked: None,
        ..text.clone()
    }
}

fn kind(before: &ComposerText, after: &ComposerText) -> Edit {
    if before.marked.is_some() || after.marked.is_some() {
        return Edit::Type;
    }
    let (old, new) = (before.text.chars().count(), after.text.chars().count());
    if new == old + 1 && before.selection.is_empty() {
        let typed = after.text[..after.cursor()].chars().next_back();
        if typed != Some('\n') {
            return Edit::Type;
        }
    } else if old == new + 1 {
        return Edit::Delete;
    }
    Edit::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Field(ComposerText, History);

    impl Field {
        fn edit(&mut self, change: impl FnOnce(&mut ComposerText)) {
            let before = self.0.clone();
            change(&mut self.0);
            self.1.edited(&before, &self.0);
        }

        fn type_text(&mut self, text: &str) {
            for c in text.chars() {
                self.edit(|t| t.replace(None, &c.to_string()));
            }
        }

        fn undo(&mut self) -> &str {
            if let Some(text) = self.1.undo(&self.0) {
                self.0 = text;
            }
            &self.0.text
        }

        fn redo(&mut self) -> &str {
            if let Some(text) = self.1.redo(&self.0) {
                self.0 = text;
            }
            &self.0.text
        }
    }

    fn field() -> Field {
        Field(ComposerText::default(), History::default())
    }

    #[test]
    fn words_deletions_and_pastes_are_steps() {
        let mut f = field();
        f.type_text("hola mundo");
        f.edit(|t| t.delete(false));
        f.edit(|t| t.delete(false));
        f.edit(|t| t.replace(None, " pegado"));
        assert_eq!(f.0.text, "hola mun pegado");
        assert_eq!(f.undo(), "hola mun");
        assert_eq!(f.undo(), "hola mundo");
        assert_eq!(f.undo(), "hola ");
        assert_eq!(f.undo(), "");
        assert_eq!(f.undo(), "");
        assert_eq!(f.redo(), "hola ");
        assert_eq!(f.redo(), "hola mundo");
        // Writing again leaves nothing to redo.
        f.type_text("!");
        assert_eq!(f.redo(), "hola mundo!");
        assert_eq!(f.undo(), "hola mundo");
    }

    #[test]
    fn a_move_starts_another_step_and_the_selection_comes_back() {
        let mut f = field();
        f.type_text("ab");
        f.0.move_to(0);
        f.1.moved();
        f.type_text("c");
        assert_eq!(f.undo(), "ab");
        assert_eq!(f.0.cursor(), 0);
        f.0.select_all();
        f.edit(|t| t.replace(None, "x"));
        assert_eq!(f.undo(), "ab");
        assert_eq!(f.0.selected_text(), "ab");
    }

    #[test]
    fn a_composition_is_one_step() {
        let mut f = field();
        for part in ["´", "á"] {
            f.edit(|t| {
                t.replace(None, part);
                t.marked = Some(0..t.text.len());
            });
        }
        f.edit(|t| t.replace(None, "á"));
        assert_eq!(f.undo(), "");
    }
}
