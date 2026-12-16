//! The vertical scroll bar of any container with a `ScrollHandle`: it goes
//! in a `relative` parent, next to the container, and is only there when
//! something does not fit. Dragging its thumb or clicking on its track
//! moves the content.

use gpui::{
    App, Bounds, CursorStyle, IntoElement, MouseDownEvent, Pixels, Point, ScrollHandle, Styled,
    Window, fill, point, px, size,
};
use titan_agent::scrollbar::{Thumb, thumb};

use crate::theme::{self, color};

use super::strip::{Strip, strip};

/// Width of the strip that can be caught, and of the thumb in it.
const STRIP: f32 = 12.;
const THUMB: f32 = 6.;

struct Bar(ScrollHandle);

impl Bar {
    fn thumb(&self, bounds: Bounds<Pixels>) -> Option<Thumb> {
        thumb(
            bounds.size.height.into(),
            self.0.max_offset().y.into(),
            (-self.0.offset().y).into(),
        )
    }

    fn move_to(&self, top: f32, thumb: Thumb) {
        let x = self.0.offset().x;
        self.0.set_offset(point(x, px(-thumb.scrolled_at(top))));
    }
}

impl Strip for Bar {
    fn cursor(&self, bounds: Bounds<Pixels>) -> Option<CursorStyle> {
        self.thumb(bounds).map(|_| CursorStyle::Arrow)
    }

    fn down(&self, event: &MouseDownEvent, bounds: Bounds<Pixels>, _: &mut App) -> Option<f32> {
        let thumb = self.thumb(bounds)?;
        let y = f32::from(event.position.y - bounds.top());
        if thumb.contains(y) {
            return Some(y - thumb.top);
        }
        // On the track: the thumb goes there and stays caught.
        self.move_to(y - thumb.len / 2., thumb);
        Some(thumb.len / 2.)
    }

    fn drag(&self, at: Point<Pixels>, grab: f32, bounds: Bounds<Pixels>, _: &mut App) {
        if let Some(thumb) = self.thumb(bounds) {
            self.move_to(f32::from(at.y - bounds.top()) - grab, thumb);
        }
    }

    fn paint(&self, bounds: Bounds<Pixels>, active: bool, window: &mut Window) {
        let Some(thumb) = self.thumb(bounds) else {
            return;
        };
        let at = point(
            bounds.right() - px((STRIP + THUMB) / 2.),
            bounds.top() + px(thumb.top),
        );
        let tone = color(if active {
            theme::MUTE
        } else {
            theme::HAIRLINE_STRONG
        });
        window.paint_quad(
            fill(Bounds::new(at, size(px(THUMB), px(thumb.len))), tone)
                .corner_radii(px(THUMB / 2.)),
        );
    }
}

pub(super) fn scrollbar(id: &'static str, scroll: &ScrollHandle) -> impl IntoElement {
    strip(id, Bar(scroll.clone()))
        .absolute()
        .top(px(2.))
        .bottom(px(2.))
        .right(px(0.))
        .w(px(STRIP))
}
