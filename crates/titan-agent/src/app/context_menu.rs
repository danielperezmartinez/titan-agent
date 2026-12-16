//! The context menu (right click) of anything in the window: who opens it
//! gives a title and its actions, and the window paints it over everything,
//! at the pointer. It closes with a click outside, Escape or an action.
//! What each thing offers is in its own view (`tree_menus`).

use std::rc::Rc;

use gpui::{
    AnyElement, ClickEvent, Context, ElementId, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Point, Role, SharedString, Window, anchored, deferred, div, prelude::*, px,
};

use crate::theme::{self, color, hairline};

use super::MainView;

type Act = Rc<dyn Fn(&mut MainView, &mut Window, &mut Context<MainView>)>;

pub(super) struct ContextAction {
    marker: &'static str,
    label: &'static str,
    /// The key that does the same, if there is one.
    hint: &'static str,
    danger: bool,
    act: Act,
}

impl ContextAction {
    pub(super) fn new(
        marker: &'static str,
        label: &'static str,
        act: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
    ) -> ContextAction {
        ContextAction {
            marker,
            label,
            hint: "",
            danger: false,
            act: Rc::new(act),
        }
    }

    pub(super) fn hint(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    /// It takes something away: apart from the others, in red.
    pub(super) fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

pub(super) struct ContextMenu {
    at: Point<Pixels>,
    title: SharedString,
    /// What to know before choosing, under the title.
    note: Option<SharedString>,
    actions: Vec<ContextAction>,
    /// The action chosen with the arrows.
    index: Option<usize>,
}

impl MainView {
    pub(super) fn open_context_menu(
        &mut self,
        at: Point<Pixels>,
        title: impl Into<SharedString>,
        actions: Vec<ContextAction>,
        cx: &mut Context<Self>,
    ) {
        self.context_menu = (!actions.is_empty()).then(|| ContextMenu {
            at,
            title: title.into(),
            note: None,
            actions,
            index: None,
        });
        cx.notify();
    }

    /// Puts `note` in the menu just opened.
    pub(super) fn context_menu_note(&mut self, note: impl Into<SharedString>) {
        if let Some(menu) = self.context_menu.as_mut() {
            menu.note = Some(note.into());
        }
    }

    /// The keys of the open menu, before anything else sees them.
    pub(super) fn context_menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.context_menu.as_mut() else {
            return;
        };
        let count = menu.actions.len();
        match event.keystroke.key.as_str() {
            "down" => menu.index = Some(menu.index.map_or(0, |i| (i + 1) % count)),
            "up" => menu.index = Some(menu.index.map_or(count - 1, |i| (i + count - 1) % count)),
            "enter" => {
                let act = menu.index.map(|i| menu.actions[i].act.clone());
                if let Some(act) = act {
                    self.context_menu = None;
                    act(self, window, cx);
                }
            }
            "escape" => self.context_menu = None,
            _ => {}
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn context_menu_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.context_menu.as_ref()?;
        let close =
            |this: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                this.context_menu = None;
                cx.stop_propagation();
                cx.notify();
            };
        let mut list = div()
            .id("context-menu")
            .role(Role::Menu)
            .occlude()
            .flex()
            .flex_col()
            .min_w(px(220.))
            .max_w(px(340.))
            .p(px(6.))
            .bg(color(theme::SURFACE_ELEVATED))
            .border_1()
            .border_color(color(theme::HAIRLINE_STRONG))
            .rounded(px(4.))
            .text_size(px(12.))
            .child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_color(color(theme::MUTE))
                    .child(menu.title.clone()),
            )
            .when_some(menu.note.clone(), |d, note| {
                d.child(div().px(px(8.)).pb(px(6.)).child(note))
            });
        for (i, action) in menu.actions.iter().enumerate() {
            let act = action.act.clone();
            let apart = action.danger && i > 0 && !menu.actions[i - 1].danger;
            list = list
                .when(apart, |d| {
                    d.child(div().h(px(1.)).my(px(4.)).bg(hairline()))
                })
                .child(
                    div()
                        .id(ElementId::named_usize("context-action", i))
                        .role(Role::MenuItem)
                        .aria_label(action.label)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .min_h(px(30.))
                        .px(px(8.))
                        .rounded(px(4.))
                        .text_color(color(if action.danger {
                            theme::DANGER
                        } else {
                            theme::BODY
                        }))
                        .when(menu.index == Some(i), |d| d.bg(color(theme::SURFACE)))
                        .when(super::widgets::hover_enabled(), |d| {
                            d.hover(|style| style.bg(color(theme::SURFACE)))
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.context_menu = None;
                            act(this, window, cx);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_none()
                                .w(px(28.))
                                .when(!action.danger, |d| d.text_color(color(theme::ACCENT)))
                                .child(action.marker),
                        )
                        .child(div().flex_grow_1().child(action.label))
                        .child(
                            div()
                                .text_color(color(theme::MUTE))
                                .text_size(px(11.))
                                .child(action.hint),
                        ),
                );
        }
        // Under the menu, the whole window: a click on it only closes.
        let window_wide = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, cx.listener(close))
            .on_mouse_down(MouseButton::Right, cx.listener(close));
        Some(
            deferred(
                div().absolute().inset_0().child(window_wide).child(
                    anchored()
                        .position(menu.at)
                        .snap_to_window_with_margin(px(8.))
                        .child(list),
                ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}
