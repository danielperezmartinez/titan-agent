//! A session's conversation in the narrow window: its bar (`[<]`, the name
//! with `estado · agente · proyecto`, `[t]`, `[m]` of a director and
//! `[i]`), the chat at 15 px with the buttons of its requests stacked, and
//! the «escribe…» button that opens the editor, with `[x] detener` while
//! it works. The detail takes the whole window, with the actions of the
//! wide window's context menu (renombrar, archivar, abrir carpeta,
//! detener).

use gpui::{ClickEvent, Context, Div, FontWeight, Role, Window, div, point, prelude::*, px};
use titan_agent::chat::agent_status_line;
use titan_agent::conversation::{SessionBody, crumb_name, toggle_terminal};
use titan_agent::narrow::Tab;
use titan_agent_core::chat::ChatStatus;
use titan_agent_core::protocol::Request;
use titan_agent_core::session::{Session, SessionState};

use crate::theme::{self, color, hairline};

use super::super::archive::can_archive;
use super::super::detail::context_section;
use super::super::rename::can_rename;
use super::super::widgets::placeholder;
use super::super::{MainView, Pending};
use super::{back_button, title, top_bar, touch, wide_button};

impl MainView {
    pub(super) fn narrow_conversation(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let back = back_button("conversation-back").on_click(cx.listener(
            |this, _: &ClickEvent, window, cx| {
                this.narrow.nav.escape(false);
                this.focus.focus(window, cx);
                cx.notify();
            },
        ));
        let Some(session) = self.shown_session(key) else {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .child(top_bar(Some(back), title("sesión"), Vec::new()))
                .child(placeholder(
                    "La sesión ya no aparece",
                    vec!["Puede que haya terminado. Vuelve a la lista.".into()],
                ));
        };
        let mut buttons = Vec::new();
        if session.attach.is_some() {
            let agent = session.agent;
            let on = self.body == SessionBody::Terminal;
            buttons.push(
                touch(
                    "conversation-terminal",
                    "[t]",
                    if on { theme::ACCENT } else { theme::BODY },
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.body = toggle_terminal(&this.body, agent);
                    if this.body == SessionBody::Terminal {
                        this.ensure_terminal(cx);
                    }
                    cx.notify();
                })),
            );
        }
        if !self.director_tasks(&session.key).is_empty() {
            buttons.push(
                touch("conversation-monitor", "[m]", theme::BODY).on_click(cx.listener(
                    |this, _: &ClickEvent, window, cx| this.open_tab(Tab::Teams, window, cx),
                )),
            );
        }
        buttons.push(
            touch("conversation-detail", "[i]", theme::BODY).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    this.narrow.nav.open_detail();
                    cx.notify();
                },
            )),
        );
        let heading = div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .child(
                title(crumb_name(&session.name, &session.project).to_string()).text_size(px(14.)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    // The agent by its tag, so the project fits.
                    .child(format!(
                        "{} · {} · {}",
                        session.state.label(),
                        session.agent.tag(),
                        session.project
                    )),
            );
        // The monitor of a director is the «equipos» tab here.
        if matches!(self.body, SessionBody::Monitor { .. }) {
            self.body = titan_agent::conversation::default_body(session.agent);
        }
        let body = if self.body == SessionBody::Chat {
            self.ensure_chat(&session.key);
            let chat = self.chat_body(&session, true, cx);
            div()
                .flex()
                .flex_col()
                .flex_grow_1()
                .min_h(px(0.))
                .child(div().flex_grow_1().min_h(px(0.)).child(chat))
                .child(self.write_button(&session, cx))
        } else {
            let terminal = self.terminals.get(&session.key).cloned();
            div()
                .flex_grow_1()
                .min_h(px(0.))
                .bg(color(theme::TERMINAL_BG))
                .p(px(8.))
                .children(terminal)
        };
        let _ = window;
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(Some(back), heading, buttons).h(px(56.)))
            .child(body)
    }

    /// «escribe…», which opens the editor, with the chat's status inside
    /// and `[x] detener` beside it while the session works.
    fn write_button(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let state = self
            .chat
            .as_ref()
            .and_then(|c| c.view.as_ref())
            .map(|v| v.state.clone());
        let working = state
            .as_ref()
            .is_some_and(|s| s.status == ChatStatus::Working);
        let line = state
            .as_ref()
            .map(|s| agent_status_line(s, session.agent))
            .unwrap_or_default();
        let draft = self.drafts.draft(&session.key).trim().to_string();
        let key = session.key.clone();
        let stop = session.key.clone();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .border_t_1()
            .border_color(hairline())
            .when_some(
                self.notice.clone().filter(|(_, error)| *error),
                |d, (text, _)| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(color(theme::DANGER))
                            .child(format!("[x] {text}")),
                    )
                },
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("narrow-write")
                            .role(Role::Button)
                            .aria_label("escribe")
                            .flex()
                            .flex_col()
                            .justify_center()
                            .flex_grow_1()
                            .min_w(px(0.))
                            .h(px(48.))
                            .px(px(12.))
                            .border_1()
                            .rounded(px(4.))
                            .border_color(hairline())
                            .bg(color(theme::SURFACE))
                            .cursor_text()
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.open_editor(&key, window, cx);
                            }))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .map(|d| {
                                        if draft.is_empty() {
                                            d.text_color(color(theme::STONE)).child("escribe…")
                                        } else {
                                            d.text_color(color(theme::BODY))
                                                .child(draft.replace('\n', " "))
                                        }
                                    }),
                            )
                            .when(!line.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(color(theme::MUTE))
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(line),
                                )
                            }),
                    )
                    .when(working, |d| {
                        d.child(
                            touch("narrow-stop", "[x] detener", theme::BODY)
                                .h(px(48.))
                                .border_1()
                                .rounded(px(4.))
                                .border_color(hairline())
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.chat_simple(Request::ChatInterrupt {
                                        session: stop.clone(),
                                    });
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }

    /// The detail of a session, the whole window.
    pub(super) fn narrow_detail(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let back =
            back_button("detail-back").on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.narrow.nav.escape(false);
                this.focus.focus(window, cx);
                cx.notify();
            }));
        let Some(session) = self.shown_session(key) else {
            let bar = top_bar(Some(back), title("detalle"), Vec::new());
            return div().flex().flex_col().size_full().child(bar);
        };
        let name = crumb_name(&session.name, &session.project).to_string();
        let bar = top_bar(Some(back), title(format!("detalle · {name}")), Vec::new());
        let _ = window;
        div().flex().flex_col().size_full().child(bar).child(
            div()
                .id("narrow-detail")
                .flex()
                .flex_col()
                .flex_grow_1()
                .min_h(px(0.))
                .overflow_y_scroll()
                .gap(px(20.))
                .p(px(16.))
                .text_size(px(13.))
                .child(context_section(&session))
                .child(self.session_section(&session))
                .child(self.place_section(&session))
                .children(self.talks_section(&session, cx))
                .when_some(self.notice.clone(), |d, (text, error)| {
                    d.child(
                        div()
                            .text_color(color(if error { theme::DANGER } else { theme::MUTE }))
                            .child(text),
                    )
                })
                .child(self.detail_buttons(&session, cx)),
        )
    }

    /// What the wide window's context menu does with a session.
    fn detail_buttons(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let mut buttons = div().flex().flex_col().gap(px(8.));
        if can_rename(session) {
            buttons = match self.renames.field(&session.key) {
                Some(field) => buttons.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(color(theme::MUTE))
                                .child("nuevo nombre · enter lo guarda · esc lo deja"),
                        )
                        .child(field),
                ),
                None => {
                    let key = session.key.clone();
                    buttons.child(
                        wide_button("detail-rename", "[~] renombrar", 52., false, theme::BODY)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.start_rename(&key, window, cx);
                            })),
                    )
                }
            };
        }
        if can_archive(session) {
            let key = session.key.clone();
            buttons = buttons.child(
                wide_button("detail-archive", "[a] archivar", 52., false, theme::BODY).on_click(
                    cx.listener(move |this, event: &ClickEvent, _, cx| {
                        let at = event.position();
                        this.ask_archive(&key, point(px(16.), at.y), cx);
                    }),
                ),
            );
        }
        if !session.cwd.is_empty() {
            let key = session.key.clone();
            buttons = buttons.child(
                wide_button(
                    "detail-folder",
                    "[d] abrir carpeta",
                    52.,
                    false,
                    theme::BODY,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                    let id = this.client.request(Request::OpenFolder {
                        session: key.clone(),
                    });
                    this.pending.insert(id, Pending::Open);
                })),
            );
        }
        if session.stoppable && !matches!(session.state, SessionState::Finished { .. }) {
            let key = session.key.clone();
            buttons = buttons.child(
                wide_button("detail-stop", "[x] detener", 52., false, theme::DANGER).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let id = this.client.request(Request::Stop {
                            session: key.clone(),
                        });
                        this.pending.insert(id, Pending::Stop);
                        this.notice = Some(("deteniendo…".into(), false));
                        cx.notify();
                    }),
                ),
            );
        }
        buttons.child(div().h(px(4.)).font_weight(FontWeight::NORMAL))
    }
}
