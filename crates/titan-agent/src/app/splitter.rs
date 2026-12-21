//! The edge of a pane that resizes it: it goes inside the pane, which must
//! be `relative`. Dragging it changes the size and a double click puts the
//! usual one back. The limits and the file are in `titan_agent::panes`.

use gpui::{
    App, Bounds, CursorStyle, IntoElement, MouseDownEvent, Pixels, Point, Styled, WeakEntity,
    Window, fill, point, px, size,
};
use titan_agent::panes::{Edge, Pane, PaneSizes};

use crate::theme::{self, color};

use super::strip::{Strip, strip};

/// Width of the strip that can be caught.
const STRIP: f32 = 8.;

/// A view with panes that can be resized.
pub(super) trait SplitHost: 'static {
    fn pane_sizes(&mut self) -> &mut PaneSizes;
    /// The user finished changing them: the time to save.
    fn panes_changed(&mut self);
}

struct Split<V> {
    view: WeakEntity<V>,
    pane: &'static Pane,
    edge: Edge,
    /// The size it is painted with.
    size: f32,
}

impl<V: SplitHost> Split<V> {
    fn along(&self, at: Point<Pixels>) -> f32 {
        if self.edge.sideways() { at.x } else { at.y }.into()
    }

    fn change(&self, cx: &mut App, change: impl FnOnce(&mut V)) {
        let _ = self.view.update(cx, |view, cx| {
            change(view);
            cx.notify();
        });
    }
}

impl<V: SplitHost> Strip for Split<V> {
    fn cursor(&self, _: Bounds<Pixels>) -> Option<CursorStyle> {
        Some(if self.edge.sideways() {
            CursorStyle::ResizeLeftRight
        } else {
            CursorStyle::ResizeUpDown
        })
    }

    fn down(&self, event: &MouseDownEvent, _: Bounds<Pixels>, cx: &mut App) -> Option<f32> {
        if event.click_count == 2 {
            self.change(cx, |view| {
                view.pane_sizes().reset(self.pane);
                view.panes_changed();
            });
            return None;
        }
        Some(self.edge.grab(self.size, self.along(event.position)))
    }

    fn drag(&self, at: Point<Pixels>, grab: f32, _: Bounds<Pixels>, cx: &mut App) {
        let size = self.edge.size(grab, self.along(at));
        self.change(cx, |view| view.pane_sizes().set(self.pane, size));
    }

    fn up(&self, cx: &mut App) {
        self.change(cx, V::panes_changed);
    }

    fn paint(&self, bounds: Bounds<Pixels>, active: bool, window: &mut Window) {
        if !active {
            return;
        }
        // Over the border of the pane.
        let line = if self.edge.sideways() {
            let x = bounds.center().x - px(1.);
            Bounds::new(point(x, bounds.top()), size(px(2.), bounds.size.height))
        } else {
            let y = bounds.center().y - px(1.);
            Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(2.)))
        };
        window.paint_quad(fill(line, color(theme::ACCENT)));
    }
}

/// The edge `edge` of `pane`, painted with `size`.
pub(super) fn splitter<V: SplitHost>(
    view: WeakEntity<V>,
    pane: &'static Pane,
    edge: Edge,
    size: f32,
) -> impl IntoElement {
    let half = px(-STRIP / 2.);
    let el = strip(
        pane.name,
        Split {
            view,
            pane,
            edge,
            size,
        },
    )
    .absolute();
    let el = if edge.sideways() {
        el.top(px(0.)).bottom(px(0.)).w(px(STRIP))
    } else {
        el.left(px(0.)).right(px(0.)).h(px(STRIP))
    };
    match edge {
        Edge::Left => el.left(half),
        Edge::Right => el.right(half),
        Edge::Top => el.top(half),
        Edge::Bottom => el.bottom(half),
    }
}
