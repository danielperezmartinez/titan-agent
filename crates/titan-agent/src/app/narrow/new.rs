//! «nueva»: the draft of a new session, the whole window. The brief on
//! top at 15 px, a grid of fields 64 px high (proyecto the whole width,
//! then agente, modelo, esfuerzo and permisos in two columns) and
//! `[ok] lanzar en <proyecto>`. Each field opens its menu in place, rows
//! of 48 px. The brief and the choices are the wide draft's: switching
//! layouts keeps them.

use gpui::{ClickEvent, Context, Div, FontWeight, Role, SharedString, Window, div, prelude::*, px};
use titan_agent::narrow::Tab;
use titan_agent_core::project::project_name;

use crate::theme::{self, color, hairline};

use super::super::menu::{Menu, menu_list_rows, permission_title};
use super::super::{MainView, Selection};
use super::{title, top_bar, wide_button};

/// Height of the brief.
const BRIEF_H: f32 = 200.;
/// Height of a field of the grid.
const FIELD_H: f32 = 64.;
/// Height of a row of its menus.
const MENU_ROW: f32 = 48.;

impl MainView {
    /// The draft, in the project `root` when it comes from a project's `+`.
    pub(super) fn open_new_narrow(&mut self, root: Option<String>, cx: &mut Context<Self>) {
        if self.selection != Selection::New {
            self.before_draft = self.selection.clone();
        }
        self.selection = Selection::New;
        self.new.menu = None;
        if let Some(root) = root {
            self.new.folder = Some(root);
        }
        cx.notify();
    }

    pub(super) fn new_tab(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.selection != Selection::New {
            self.open_new_narrow(None, cx);
        }
        let agent = self.new.form.agent;
        let chosen = self.new.form.get(agent).clone();
        let project = self
            .folder()
            .as_deref()
            .map(project_name)
            .unwrap_or_else(|| "sin carpeta".into());
        let open = self.new.menu;
        let field = |id: &'static str,
                     label: &'static str,
                     value: String,
                     tone: u32,
                     menu: Menu,
                     cx: &mut Context<Self>| {
            let on = open == Some(menu);
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{label}: {value}")))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(2.))
                .flex_1()
                .min_w(px(0.))
                .h(px(FIELD_H))
                .px(px(12.))
                .border_1()
                .rounded(px(4.))
                .border_color(if on { color(theme::ACCENT) } else { hairline() })
                .bg(color(theme::SURFACE))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.new.menu = if this.new.menu == Some(menu) {
                        None
                    } else {
                        Some(menu)
                    };
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(color(theme::MUTE))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(color(tone))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(value),
                )
        };
        let menu_under = |which: &[Menu], this: &Self, cx: &mut Context<Self>| {
            open.filter(|m| which.contains(m)).map(|menu| {
                let (title, items) = this.new_menu_items(menu);
                menu_list_rows(title, items, MENU_ROW, cx).w_full()
            })
        };
        let project_menu = menu_under(&[Menu::Project], self, cx);
        let first_menu = menu_under(&[Menu::Agent, Menu::Model], self, cx);
        let second_menu = menu_under(&[Menu::Effort, Menu::Permission], self, cx);
        let launch_label = if self.new.launching {
            "[>] lanzando…".to_string()
        } else {
            format!("[ok] lanzar en {project}")
        };
        let grid = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(field(
                "narrow-new-project",
                "proyecto",
                format!("[#] {project}"),
                theme::INK,
                Menu::Project,
                cx,
            ))
            .children(project_menu)
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(field(
                        "narrow-new-agent",
                        "agente",
                        agent.to_string(),
                        theme::agent_color(agent),
                        Menu::Agent,
                        cx,
                    ))
                    .child(field(
                        "narrow-new-model",
                        "modelo",
                        chosen.model.clone(),
                        theme::INK,
                        Menu::Model,
                        cx,
                    )),
            )
            .children(first_menu)
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(field(
                        "narrow-new-effort",
                        "esfuerzo",
                        chosen.effort.clone(),
                        theme::INK,
                        Menu::Effort,
                        cx,
                    ))
                    .child(field(
                        "narrow-new-permission",
                        permission_title(agent),
                        chosen.permission.clone(),
                        theme::INK,
                        Menu::Permission,
                        cx,
                    )),
            )
            .children(second_menu);
        let draft = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .font_weight(FontWeight::BOLD)
                    .child("ENCARGO"),
            )
            .child(
                div()
                    .h(px(BRIEF_H))
                    .p(px(8.))
                    .border_1()
                    .rounded(px(4.))
                    .border_color(hairline())
                    .child(self.new.brief.clone()),
            );
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(
                None,
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(title("nueva sesión"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color(theme::MUTE))
                            .child("borrador"),
                    ),
                Vec::new(),
            ))
            .child(
                div()
                    .id("narrow-new")
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .gap(px(16.))
                    .p(px(12.))
                    .child(draft)
                    .child(grid)
                    .when_some(self.new.error.clone(), |d, error| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(color(theme::DANGER))
                                .child(format!("[x] {error}")),
                        )
                    })
                    .child(
                        wide_button(
                            "narrow-launch",
                            launch_label,
                            52.,
                            !self.new.launching,
                            if self.new.launching {
                                theme::MUTE
                            } else {
                                theme::INK
                            },
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, window, cx| {
                                this.launch(cx);
                                this.focus.focus(window, cx);
                            },
                        )),
                    ),
            )
    }

    /// A launch went out from the narrow draft: its conversation opens,
    /// over the «sesiones» tab.
    pub(in crate::app) fn narrow_launched(&mut self, key: &str) {
        if self.is_narrow() && self.narrow.nav.tab == Tab::New {
            self.narrow.nav.open_tab(Tab::Sessions);
            self.narrow.nav.open_session(key);
            self.narrow.seen = Some(key.to_string());
        }
    }
}
