//! The «sesiones» tab: its bar (`[/]` filter, `[*]` settings and the
//! update's `[^]`), the filter chips and the projects with their sessions,
//! one row of three lines each (`titan_agent::narrow::row_lines`). The `+`
//! of a project is always shown; nothing waits for the mouse and nothing
//! is dragged (the order of the projects changes in the wide window).

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Role, SharedString, Window, div, prelude::*,
    px,
};
use titan_agent::conversation::crumb_name;
use titan_agent::narrow::{Chip, Third, chip_counts, chip_keeps, row_lines};
use titan_agent_core::monitor::run_of;
use titan_agent_core::session::Session;
use titan_agent_core::tree::{NavRow, matches, project_tree};

use crate::theme::{self, color, hairline};

use super::super::widgets::{agent_pill, caret, state_mark};
use super::super::{MainView, Selection};
use super::{title, top_bar, touch};

impl MainView {
    pub(super) fn sessions_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut buttons = Vec::new();
        if self.update_notice(cx).is_some() {
            buttons.push(
                touch("narrow-update", "[^]", theme::WARNING).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.update.confirm = !this.update.confirm;
                        cx.notify();
                    },
                )),
            );
        }
        buttons.push(
            touch(
                "narrow-filter",
                "[/]",
                if self.narrow.filter_open {
                    theme::ACCENT
                } else {
                    theme::BODY
                },
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.narrow.filter_open = !this.narrow.filter_open;
                if this.narrow.filter_open {
                    this.filter_focus.focus(window, cx);
                } else {
                    this.filter.clear();
                    this.focus.focus(window, cx);
                }
                cx.notify();
            })),
        );
        buttons.push(
            touch("narrow-settings", "[*]", theme::BODY).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.selection = Selection::Settings;
                    cx.notify();
                },
            )),
        );
        let notice = self
            .update
            .confirm
            .then(|| self.update_notice(cx))
            .flatten()
            .map(|notice| {
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(hairline())
                    .text_size(px(12.))
                    .child(notice)
            });
        let filter = (self.narrow.filter_open || !self.filter.is_empty())
            .then(|| self.narrow_filter(window, cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(None, title("sesiones"), buttons))
            .children(notice)
            .children(filter)
            .child(self.chips(cx))
            .child(
                div()
                    .id("narrow-sessions")
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .track_scroll(&self.narrow.sessions_scroll)
                    .pb(px(12.))
                    .children(self.session_rows(cx)),
            )
    }

    /// The filter field, under the bar.
    fn narrow_filter(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let focused = self.filter_focus.is_focused(window);
        let text = if self.filter.is_empty() {
            div()
                .text_color(color(theme::MUTE))
                .child("filtrar por nombre, agente o proyecto")
        } else {
            div()
                .text_color(color(theme::BODY))
                .child(self.filter.clone())
        };
        div().px(px(12.)).pt(px(8.)).child(
            div()
                .id("narrow-filter-field")
                .track_focus(&self.filter_focus)
                .on_key_down(cx.listener(Self::filter_key))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .h(px(44.))
                .bg(color(theme::SURFACE))
                .rounded(px(4.))
                .border_1()
                .border_color(if focused {
                    color(theme::ACCENT)
                } else {
                    color(theme::SURFACE)
                })
                .text_size(px(14.))
                .cursor_text()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.filter_focus.focus(window, cx);
                    cx.notify();
                }))
                .child(div().text_color(color(theme::MUTE)).child("[/]"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_grow_1()
                        .overflow_hidden()
                        .map(|d| match (focused, self.filter.is_empty()) {
                            (true, false) => d.child(text).child(caret()),
                            (true, true) => d.child(caret()).child(text),
                            (false, _) => d.child(text),
                        }),
                )
                .when(!self.filter.is_empty(), |d| {
                    d.child(
                        touch("narrow-filter-clear", "[x]", theme::MUTE).on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.filter.clear();
                                cx.stop_propagation();
                                cx.notify();
                            },
                        )),
                    )
                }),
        )
    }

    /// `todas N`, `[>] N`, `[?] N`, `[+] N`.
    fn chips(&self, cx: &mut Context<Self>) -> Div {
        // What the filter leaves, so the chips count what is listed.
        let listed: Vec<Session> = self
            .sessions
            .iter()
            .filter(|s| matches(s, &self.filter))
            .cloned()
            .collect();
        let counts = chip_counts(&listed);
        let chip = |id: &'static str, which: Chip, marker: &'static str, tone: u32, n: usize| {
            let on = self.narrow.chip == which;
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(SharedString::from(format!("{marker} {n}")))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .h(px(44.))
                .px(px(12.))
                .flex_1()
                .border_1()
                .rounded(px(4.))
                .border_color(if on { color(theme::ACCENT) } else { hairline() })
                .bg(color(if on { theme::SURFACE } else { theme::CANVAS }))
                .text_size(px(13.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.narrow.chip = which;
                    cx.notify();
                }))
                .child(div().text_color(color(tone)).child(marker))
                .child(
                    div()
                        .text_color(color(if on { theme::INK } else { theme::BODY }))
                        .child(n.to_string()),
                )
        };
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .child(chip(
                "chip-all",
                Chip::All,
                "todas",
                theme::BODY,
                counts.all,
            ))
            .child(chip(
                "chip-working",
                Chip::Working,
                "[>]",
                theme::SUCCESS,
                counts.working,
            ))
            .child(chip(
                "chip-needs",
                Chip::NeedsYou,
                "[?]",
                theme::WARNING,
                counts.needs_you,
            ))
            .child(chip(
                "chip-waiting",
                Chip::Waiting,
                "[+]",
                theme::MUTE,
                counts.waiting,
            ))
    }

    /// The projects and their sessions, under the chip chosen.
    fn session_rows(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let chip = self.narrow.chip;
        let shown: Vec<Session> = self
            .sessions
            .iter()
            .filter(|s| chip_keeps(chip, s.state))
            .cloned()
            .collect();
        let rows = match &self.projects {
            Some(projects) => project_tree(&shown, projects, &self.filter),
            None => project_tree(&shown, &[], &self.filter),
        };
        if rows.is_empty() {
            let text = if !self.connected {
                "sin conexión con titan-agentd".to_string()
            } else if !self.filter.is_empty() {
                format!("nada coincide con «{}»", self.filter)
            } else {
                "ninguna sesión aquí".to_string()
            };
            return vec![
                div()
                    .px(px(16.))
                    .pt(px(16.))
                    .text_size(px(13.))
                    .text_color(color(theme::MUTE))
                    .child(text)
                    .into_any_element(),
            ];
        }
        rows.into_iter()
            .filter_map(|row| match row {
                NavRow::Project {
                    root,
                    name,
                    count,
                    missing,
                    ..
                } => Some(self.project_header(root, name, count, missing, cx)),
                NavRow::Session { key, depth, .. } => {
                    let session = self.sessions.iter().find(|s| s.key == key)?;
                    Some(self.session_row(session, depth, cx))
                }
                NavRow::Empty { .. } => Some(
                    div()
                        .px(px(16.))
                        .pb(px(8.))
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .child("sin sesiones")
                        .into_any_element(),
                ),
                NavRow::Others => Some(
                    div()
                        .px(px(16.))
                        .pt(px(16.))
                        .pb(px(4.))
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .child("OTRAS CARPETAS")
                        .into_any_element(),
                ),
            })
            .collect()
    }

    /// A project's header, 48 px, with its `+` always shown.
    fn project_header(
        &self,
        root: String,
        name: String,
        count: usize,
        missing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = SharedString::from(format!("narrow-project-{root}"));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(48.))
            .mt(px(4.))
            .pl(px(16.))
            .pr(px(4.))
            .border_t_1()
            .border_color(hairline())
            .text_size(px(13.))
            .child(div().text_color(color(theme::MUTE)).child("[#]"))
            .child(
                div()
                    .flex_grow_1()
                    .min_w(px(0.))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_color(color(theme::INK))
                    .font_weight(FontWeight::BOLD)
                    .child(name),
            )
            .when(missing, |d| {
                d.pr(px(16.)).child(
                    div()
                        .text_size(px(12.))
                        .text_color(color(theme::WARNING))
                        .child("[!] carpeta borrada"),
                )
            })
            .when(!missing, |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .child(count.to_string()),
                )
            })
            .when(!missing, |d| {
                d.child(touch(id, "[+]", theme::ACCENT).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        this.narrow.nav.open_tab(titan_agent::narrow::Tab::New);
                        this.open_new_narrow(Some(root.clone()), cx);
                        this.focus.focus(window, cx);
                    },
                )))
            })
            .into_any_element()
    }

    /// Members of the team a session directs, if it directs one.
    fn team_size(&self, key: &str) -> Option<usize> {
        let id = self.directors.get(key)?.first()?;
        let task = self.teams.iter().find(|t| id.matches(t))?;
        Some(run_of(task)?.members.len())
    }

    /// A session in three lines, the whole width.
    fn session_row(&self, session: &Session, depth: usize, cx: &mut Context<Self>) -> AnyElement {
        let lines = row_lines(
            session,
            &self.sessions,
            &self.requests,
            self.team_size(&session.key),
            self.now_ms,
        );
        let director = !self.director_tasks(&session.key).is_empty();
        let agent = theme::agent_color(session.agent);
        let selected = self.selection == Selection::Session(session.key.clone());
        let key = session.key.clone();
        let (third, third_tone) = match lines.third {
            Third::Asks(text) => (text, theme::WARNING),
            Third::Plain(text) => (text, theme::MUTE),
        };
        div()
            .id(SharedString::from(format!("narrow-row-{}", session.key)))
            .role(Role::Button)
            .flex()
            .flex_col()
            .flex_none()
            .justify_center()
            .min_h(px(64.))
            .py(px(4.))
            .pl(px(16. + depth as f32 * 16.))
            .pr(px(16.))
            .when(selected, |d| d.bg(color(theme::SURFACE)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.narrow_open_session(&key, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .child(state_mark(session.state, self.now_ms))
                    .child(
                        div()
                            .min_w(px(0.))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_color(color(theme::INK))
                            .child(crumb_name(&session.name, &session.project).to_string()),
                    )
                    // Who directs a team, as in the wide tree.
                    .when(director, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(color(theme::SUCCESS))
                                .child("[*]"),
                        )
                    })
                    .child(div().flex_grow_1())
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(color(theme::MUTE))
                            .child(lines.since),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(18.))
                    .text_size(px(12.))
                    .child(agent_pill(session.agent, None, agent))
                    .child(
                        div()
                            .min_w(px(0.))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_color(color(theme::MUTE))
                            .child(lines.context),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_color(color(third_tone))
                    .child(third),
            )
            .into_any_element()
    }
}
