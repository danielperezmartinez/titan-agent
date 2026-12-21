//! A strip of the window that is dragged: what the scroll bar
//! ([`super::scrollbar`]) and the edge of a pane ([`super::splitter`])
//! share. It keeps the drag while the button is down, wherever the pointer
//! goes, and hides nothing from the wheel.

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Entity, Hitbox, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Styled, Window,
    canvas,
};

/// What a strip does. `grab` is what its `down` gave at the start of the
/// drag.
pub(super) trait Strip: 'static {
    /// `None` where there is nothing to drag (everything fits).
    fn cursor(&self, bounds: Bounds<Pixels>) -> Option<CursorStyle>;
    /// The button went down on it; `None` starts no drag.
    fn down(&self, event: &MouseDownEvent, bounds: Bounds<Pixels>, cx: &mut App) -> Option<f32>;
    fn drag(&self, at: Point<Pixels>, grab: f32, bounds: Bounds<Pixels>, cx: &mut App);
    /// The end of a drag.
    fn up(&self, _: &mut App) {}
    fn paint(&self, bounds: Bounds<Pixels>, active: bool, window: &mut Window);
}

#[derive(Default)]
struct Drag {
    grab: Option<f32>,
    hover: bool,
}

/// The strip as an element that fills the place its styles give it.
pub(super) fn strip(id: &'static str, strip: impl Strip) -> impl Styled + IntoElement {
    let strip = std::rc::Rc::new(strip);
    let painted = strip.clone();
    canvas(
        move |bounds, window, cx| {
            let cursor = strip.cursor(bounds)?;
            let drag: Entity<Drag> = window.use_keyed_state(id, cx, |_, _| Drag::default());
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
            Some((cursor, drag, hitbox))
        },
        move |bounds, ready: Option<(CursorStyle, Entity<Drag>, Hitbox)>, window, cx| {
            let Some((cursor, drag, hitbox)) = ready else {
                return;
            };
            let (dragging, hover) = {
                let drag = drag.read(cx);
                (drag.grab.is_some(), drag.hover)
            };
            let hover = hover && super::widgets::hover_enabled();
            painted.paint(bounds, dragging || hover, window);
            if dragging {
                window.set_window_cursor_style(cursor);
            } else {
                window.set_cursor_style(cursor, &hitbox);
            }
            window.on_mouse_event({
                let (strip, drag, hitbox) = (painted.clone(), drag.clone(), hitbox.clone());
                move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble
                        || event.button != MouseButton::Left
                        || !hitbox.is_hovered(window)
                    {
                        return;
                    }
                    let grab = strip.down(event, bounds, cx);
                    drag.update(cx, |drag, cx| {
                        drag.grab = grab;
                        cx.notify();
                    });
                    // The field keeps the focus.
                    window.prevent_default();
                    cx.stop_propagation();
                }
            });
            window.on_mouse_event({
                let (strip, drag) = (painted.clone(), drag.clone());
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let grab = drag.read(cx).grab;
                    if let Some(grab) = grab {
                        if event.dragging() {
                            strip.drag(event.position, grab, bounds, cx);
                            drag.update(cx, |_, cx| cx.notify());
                            cx.stop_propagation();
                            return;
                        }
                        // The button went up out of the window.
                        strip.up(cx);
                        drag.update(cx, |drag, cx| {
                            drag.grab = None;
                            cx.notify();
                        });
                    }
                    let hover = hitbox.is_hovered(window);
                    if drag.read(cx).hover != hover {
                        drag.update(cx, |drag, cx| {
                            drag.hover = hover;
                            cx.notify();
                        });
                    }
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture
                    && event.button == MouseButton::Left
                    && drag.read(cx).grab.is_some()
                {
                    painted.up(cx);
                    drag.update(cx, |drag, cx| {
                        drag.grab = None;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            });
        },
    )
}
