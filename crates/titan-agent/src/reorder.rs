//! Where a dragged item of a list lands: the rules of reordering by drag
//! and drop, without a window. The elements are in `app/reorder.rs`; any
//! list whose items have a key can use both.

/// Side of an item where the dragged one would be dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Before,
    After,
}

/// A place of the list: next to the item `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub key: String,
    pub side: Side,
}

/// What a drop asks for: `key` right before another item, or last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub key: String,
    pub before: Option<String>,
}

/// The half of an item (`top` and `height`) the pointer is in.
pub fn side(pointer_y: f32, top: f32, height: f32) -> Side {
    if pointer_y < top + height / 2. {
        Side::Before
    } else {
        Side::After
    }
}

/// The place under the pointer, over one side of the item `over`, among the
/// items `shown`. Between two items there is one place, the one before the
/// second, so its mark does not jump. `None` when dropping there would leave
/// the list as it is, or an item is not shown.
pub fn slot(shown: &[String], dragged: &str, over: &str, side: Side) -> Option<Slot> {
    let at = |key: &str| shown.iter().position(|k| k == key);
    let from = at(dragged)?;
    let gap = at(over)? + usize::from(side == Side::After);
    if gap == from || gap == from + 1 {
        return None;
    }
    Some(match shown.get(gap) {
        Some(next) => Slot {
            key: next.clone(),
            side: Side::Before,
        },
        None => Slot {
            key: shown.last()?.clone(),
            side: Side::After,
        },
    })
}

/// The move of a drop in `slot`, over the whole list `all` (the list on
/// screen may be filtered). `None` if an item is no longer there.
pub fn landing(all: &[String], dragged: &str, slot: &Slot) -> Option<Move> {
    if !all.iter().any(|k| k == dragged) {
        return None;
    }
    let at = all.iter().position(|k| *k == slot.key)?;
    let before = match slot.side {
        Side::Before => Some(slot.key.clone()),
        Side::After => all[at + 1..].iter().find(|k| *k != dragged).cloned(),
    };
    Some(Move {
        key: dragged.to_string(),
        before,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_string).collect()
    }

    fn at(key: &str, side: Side) -> Option<Slot> {
        Some(Slot {
            key: key.into(),
            side,
        })
    }

    #[test]
    fn the_pointer_picks_the_nearest_side() {
        assert_eq!(side(10., 10., 40.), Side::Before);
        assert_eq!(side(29., 10., 40.), Side::Before);
        assert_eq!(side(30., 10., 40.), Side::After);
    }

    #[test]
    fn one_place_between_two_items_and_none_around_itself() {
        let list = keys("a b c d");
        assert_eq!(slot(&list, "d", "a", Side::After), at("b", Side::Before));
        assert_eq!(slot(&list, "d", "b", Side::Before), at("b", Side::Before));
        assert_eq!(slot(&list, "a", "d", Side::After), at("d", Side::After));
        for (over, side) in [
            ("a", Side::After),
            ("b", Side::Before),
            ("b", Side::After),
            ("c", Side::Before),
        ] {
            assert_eq!(slot(&list, "b", over, side), None, "{over} {side:?}");
        }
        assert_eq!(slot(&list, "x", "a", Side::Before), None);
        assert_eq!(slot(&list, "a", "x", Side::Before), None);
    }

    #[test]
    fn a_drop_lands_next_to_what_is_shown_with_a_filter() {
        let all = keys("a hidden b other c");
        let last = at("b", Side::After).unwrap();
        // Last of the filtered list is right after `b`, not the end of all.
        assert_eq!(
            landing(&all, "a", &last).unwrap().before,
            Some("other".into())
        );
        assert_eq!(
            landing(&all, "a", &at("c", Side::After).unwrap()),
            Some(Move {
                key: "a".into(),
                before: None
            })
        );
        assert_eq!(
            landing(&all, "c", &at("b", Side::Before).unwrap())
                .unwrap()
                .before,
            Some("b".into())
        );
        // The dragged item is never its own reference.
        assert_eq!(
            landing(&all, "other", &last).unwrap().before,
            Some("c".into())
        );
        assert_eq!(landing(&all, "gone", &last), None);
        assert_eq!(landing(&all, "a", &at("gone", Side::After).unwrap()), None);
    }
}
