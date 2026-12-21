//! Reordering a vertical list by drag and drop, for any view: the rules are
//! in `titan_agent::reorder`. To use it in a list:
//!
//! 1. keep a [`Reorder`] per view and implement [`ReorderHost`];
//! 2. [`handle`] on what the user grabs, [`item`] on each whole item (it may
//!    be taller than its handle) and [`area`] on the scrolling container;
//! 3. in the callback of `area`, `titan_agent::reorder::landing` gives the
//!    move to ask for.
//!
//! Escape cancels a drag: the window's root does it for every list.

use std::rc::Rc;

use gpui::{
    Context, Div, DragMoveEvent, Pixels, Point, ScrollHandle, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use titan_agent::reorder::{Side, Slot, side, slot};

use crate::theme::{self, color};

/// Distance to the edge of the area where the list scrolls by itself, and
/// how much per frame, in pixels.
const SCROLL_EDGE: f32 = 28.;
const SCROLL_STEP: f32 = 6.;

/// The drag of a list of the view, if there is one.
#[derive(Default)]
pub(super) struct Reorder {
    dragged: Option<Dragged>,
    /// Item under the pointer, and the place it gives.
    over: Option<String>,
    slot: Option<Slot>,
    /// Pixels the list scrolls per frame while the pointer is at an edge.
    scroll: f32,
}

/// A view with lists that can be reordered.
pub(super) trait ReorderHost: Sized + 'static {
    fn reorder(&mut self) -> &mut Reorder;
}

/// The item that travels with the pointer. `list` tells apart the lists of
/// a window: an item only moves inside its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Dragged {
    pub(super) list: &'static str,
    pub(super) key: String,
    pub(super) label: SharedString,
}

/// What is drawn next to the pointer. GPUI places it where the handle was
/// grabbed, `grab` away from the pointer.
struct Ghost {
    label: SharedString,
    grab: Point<Pixels>,
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .pl(self.grab.x + px(12.))
            .pt(self.grab.y + px(8.))
            .child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .bg(color(theme::SURFACE_ELEVATED))
                    .border_1()
                    .border_color(color(theme::ACCENT))
                    .rounded(px(4.))
                    .font_family(theme::FONT)
                    .text_size(px(12.))
                    .text_color(color(theme::INK))
                    .child(self.label.clone()),
            )
    }
}

/// Makes `el` the part of an item the user drags. Its click still works.
pub(super) fn handle<V: ReorderHost>(
    el: Stateful<Div>,
    item: Dragged,
    cx: &mut Context<V>,
) -> Stateful<Div> {
    let view = cx.weak_entity();
    el.on_drag(item, move |item, grab, _, cx| {
        let _ = view.update(cx, |view, cx| {
            *view.reorder() = Reorder {
                dragged: Some(item.clone()),
                ..Reorder::default()
            };
            cx.notify();
        });
        cx.new(|_| Ghost {
            label: item.label.clone(),
            grab,
        })
    })
}

/// A whole item: where others are dropped. `shown` are the keys on screen,
/// in order. The last one also takes what is dropped below it.
pub(super) fn item<V: ReorderHost>(
    el: Div,
    list: &'static str,
    key: &str,
    shown: &Rc<Vec<String>>,
    state: &Reorder,
    cx: &mut Context<V>,
) -> Div {
    // After a cancelled drag the state stays until the next one.
    let dragged = state
        .dragged
        .as_ref()
        .filter(|d| d.list == list && cx.has_active_drag());
    let mark = dragged
        .and(state.slot.as_ref())
        .filter(|slot| slot.key == key)
        .map(|slot| slot.side);
    let (own, shown) = (key.to_string(), shown.clone());
    el.relative()
        .when(dragged.is_some_and(|d| d.key == key), |d| d.opacity(0.4))
        .on_drag_move(
            cx.listener(move |view, event: &DragMoveEvent<Dragged>, _, cx| {
                let dragged = event.drag(cx).clone();
                if dragged.list != list {
                    return;
                }
                let (at, bounds) = (event.event.position, event.bounds);
                let last = shown.last() == Some(&own);
                let inside = at.x >= bounds.left()
                    && at.x < bounds.right()
                    && at.y >= bounds.top()
                    && (at.y < bounds.bottom() || last);
                let state = view.reorder();
                if inside {
                    let side = side(at.y.into(), bounds.top().into(), bounds.size.height.into());
                    state.slot = slot(&shown, &dragged.key, &own, side);
                    state.over = Some(own.clone());
                } else if state.over.as_ref() == Some(&own) {
                    state.over = None;
                    state.slot = None;
                }
                cx.notify();
            }),
        )
        .children(mark.map(|side| {
            div()
                .absolute()
                .left(px(8.))
                .right(px(8.))
                .h(px(2.))
                .bg(color(theme::ACCENT))
                .map(|d| match side {
                    Side::Before => d.top(px(2.)),
                    Side::After => d.bottom(px(0.)),
                })
        }))
}

/// The scrolling container of the items of `list`: it scrolls at its edges
/// during a drag and gives each drop to `on_drop`, with the key of the item
/// and its new place.
pub(super) fn area<V: ReorderHost>(
    el: Stateful<Div>,
    list: &'static str,
    scroll: &ScrollHandle,
    state: &Reorder,
    on_drop: impl Fn(&mut V, &str, &Slot, &mut Context<V>) + 'static,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Stateful<Div> {
    if state.scroll != 0.
        && cx.has_active_drag()
        && state.dragged.as_ref().is_some_and(|d| d.list == list)
    {
        let mut offset = scroll.offset();
        let y = (offset.y + px(state.scroll)).clamp(-scroll.max_offset().y, px(0.));
        if y != offset.y {
            offset.y = y;
            scroll.set_offset(offset);
            window.request_animation_frame();
        }
    }
    el.track_scroll(scroll)
        .on_drag_move(
            cx.listener(move |view, event: &DragMoveEvent<Dragged>, _, cx| {
                if event.drag(cx).list != list {
                    return;
                }
                let (at, bounds) = (event.event.position, event.bounds);
                view.reorder().scroll = if !bounds.contains(&at) {
                    0.
                } else if at.y < bounds.top() + px(SCROLL_EDGE) {
                    SCROLL_STEP
                } else if at.y >= bounds.bottom() - px(SCROLL_EDGE) {
                    -SCROLL_STEP
                } else {
                    0.
                };
                cx.notify();
            }),
        )
        .on_drop(cx.listener(move |view, dragged: &Dragged, _, cx| {
            let state = std::mem::take(view.reorder());
            if dragged.list == list
                && let Some(slot) = state.slot
            {
                on_drop(view, &dragged.key, &slot, cx);
            }
            cx.notify();
        }))
}
