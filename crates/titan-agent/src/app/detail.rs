//! Detail of a session, beside its chat or its terminal: the context in use,
//! what it runs with, where, and who it talks to. Its left edge resizes it
//! and `[i] detalle`, in the bar, closes it. The usage limits are not here:
//! they are of the account, not of the session.

use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px, relative};
use titan_agent::conversation::{SessionBody, crumb_name};
use titan_agent::panes::{Edge, Pane, PaneSizes};
use titan_agent_core::facts::tokens;
use titan_agent_core::project::tilde;
use titan_agent_core::protocol::Request;
use titan_agent_core::session::{AgentCli, Session, SessionKind};
use titan_agent_core::time::ago;

use crate::theme::{self, color, hairline};

use super::splitter::splitter;
use super::widgets::{button, state_mark};
use super::{MainView, Pending};

/// The panel; the conversation keeps 480 px at least.
static DETAIL: Pane = Pane {
    name: "detail",
    default: 300.,
    min: 240.,
    max: 560.,
    rest: 480.,
};

/// From these shares of the window on, the context is shown as a warning.
const HIGH: f32 = 0.7;
const FULL: f32 = 0.9;

fn heading(text: &'static str) -> Div {
    div().text_color(color(theme::MUTE)).child(text)
}

fn section(title: &'static str) -> Div {
    div().flex().flex_col().gap(px(8.)).child(heading(title))
}

fn field(label: &'static str, value: impl IntoElement) -> Div {
    div()
        .flex()
        .gap(px(12.))
        .child(
            div()
                .w(px(88.))
                .flex_none()
                .text_color(color(theme::MUTE))
                .child(label),
        )
        .child(div().flex_1().min_w(px(0.)).child(value))
}

/// Who a session is, for `HABLA CON`: its model and its role.
fn who(session: &Session) -> String {
    let model = session
        .model
        .clone()
        .unwrap_or_else(|| session.agent.tag().into());
    match &session.role {
        Some(role) => format!("{model} · {role}"),
        None => model,
    }
}

impl MainView {
    /// The window without the column of projects.
    fn detail_room(&self) -> f32 {
        self.viewport_w - self.nav_width()
    }

    pub(super) fn detail_fits(&self) -> bool {
        PaneSizes::fits(&DETAIL, self.detail_room())
    }

    pub(super) fn detail_open(&self) -> bool {
        self.detail_fits() && !self.panes.closed(&DETAIL)
    }

    pub(super) fn toggle_detail(&mut self, cx: &mut Context<Self>) {
        self.panes.toggle(&DETAIL);
        super::splitter::SplitHost::panes_changed(self);
        cx.notify();
    }

    pub(super) fn detail(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let width = self.panes.size(&DETAIL, self.detail_room());
        div()
            .relative()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(hairline())
            .text_size(px(12.))
            .child(
                div()
                    .id("detail")
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .gap(px(20.))
                    .p(px(16.))
                    .child(context_section(session))
                    .child(self.session_section(session))
                    .child(self.place_section(session))
                    .children(self.talks_section(session, cx))
                    .child(self.detail_link(session, cx)),
            )
            .when_some(self.notice.clone(), |d, (text, error)| {
                d.child(
                    div()
                        .px(px(16.))
                        .pt(px(12.))
                        .text_color(color(if error { theme::DANGER } else { theme::MUTE }))
                        .child(text),
                )
            })
            .child(self.detail_actions(session, cx))
            .child(splitter(cx.weak_entity(), &DETAIL, Edge::Left, width))
    }

    pub(super) fn session_section(&self, session: &Session) -> Div {
        let model = match (&session.model, &session.effort) {
            (Some(model), Some(effort)) => format!("{model} · {effort}"),
            (Some(model), None) => model.clone(),
            _ => "sin dato todavía".into(),
        };
        let role = session.role.clone().filter(|role| role != "sesión suelta");
        section("SESIÓN")
            .child(field(
                "estado",
                div()
                    .flex()
                    .gap(px(6.))
                    .child(state_mark(session.state, self.now_ms))
                    .child(session.state.label()),
            ))
            .children(
                session
                    .state_since_ms
                    .map(|since| field("desde", ago(since, self.now_ms))),
            )
            .child(field("modelo", model))
            .children(
                session
                    .facts
                    .permission
                    .clone()
                    .map(|mode| field("permisos", mode)),
            )
            .children(role.map(|role| field("rol", role)))
            .child(field("lanzada por", self.launched_by(session)))
            .children(
                session
                    .started_at_ms
                    .map(|at| field("empezó", ago(at, self.now_ms))),
            )
    }

    fn launched_by(&self, session: &Session) -> String {
        match session.parent.as_deref().and_then(|p| self.session(p)) {
            Some(parent) => crumb_name(&parent.name, &parent.project).to_string(),
            None if session.launched_here => "tú (titan-agent)".into(),
            None if session.kind == SessionKind::Interactive => "tú".into(),
            None => "sin dato del CLI".into(),
        }
    }

    pub(super) fn place_section(&self, session: &Session) -> Div {
        section("CARPETA")
            .child(field("proyecto", session.project.clone()))
            .children(
                session
                    .facts
                    .branch
                    .clone()
                    .map(|branch| field("rama", branch)),
            )
            .child(field("ruta", tilde(&session.cwd, self.home.as_deref())))
    }

    /// The session that launched it and the ones it launched, if any.
    pub(super) fn talks_section(&self, session: &Session, cx: &mut Context<Self>) -> Option<Div> {
        let parent = session.parent.as_deref().and_then(|p| self.session(p));
        let children = self
            .sessions
            .iter()
            .filter(|s| s.parent.as_deref() == Some(&session.key));
        let talks: Vec<(&'static str, &Session)> = parent
            .map(|parent| ("recibe de", parent))
            .into_iter()
            .chain(children.map(|child| ("encarga a", child)))
            .collect();
        if talks.is_empty() {
            return None;
        }
        Some(
            section("HABLA CON").children(talks.into_iter().map(|(dir, other)| {
                let key = other.key.clone();
                div()
                    .id(gpui::SharedString::from(format!("talk:{key}")))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .p(px(8.))
                    .bg(color(theme::SURFACE))
                    .rounded(px(4.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.select_session(key.clone(), Some(window), cx)
                    }))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(state_mark(other.state, self.now_ms))
                            .child(div().flex_none().text_color(color(theme::MUTE)).child(dir))
                            .child(
                                div()
                                    .min_w(px(0.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(color(theme::agent_color(other.agent)))
                                    .child(who(other)),
                            ),
                    )
                    .child(
                        div()
                            .text_color(color(theme::MUTE))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(crumb_name(&other.name, &other.project).to_string()),
                    )
            })),
        )
    }

    /// A director's own monitor, in place of its conversation, or the
    /// summary of the project.
    fn detail_link(&self, session: &Session, cx: &mut Context<Self>) -> Stateful<Div> {
        let link = div()
            .id("open-monitor")
            .text_color(color(theme::ACCENT))
            .cursor_pointer();
        if self.director_tasks(&session.key).is_empty() {
            let root = session.project_root.clone();
            link.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.select_project(root.clone());
                cx.notify();
            }))
            .child("[>] ver el resumen del proyecto")
        } else {
            let key = session.key.clone();
            link.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !matches!(this.body, SessionBody::Monitor { .. }) {
                    this.toggle_monitor(&key, cx);
                }
            }))
            .child("[m] ver el monitor de su equipo")
        }
    }

    fn detail_actions(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let open = session.key.clone();
        let stop = session.key.clone();
        let stoppable = session.stoppable;
        div()
            .flex()
            .flex_wrap()
            .flex_none()
            .gap(px(8.))
            .p(px(16.))
            .child(
                button(
                    "open-folder",
                    "[d] abrir carpeta",
                    theme::HAIRLINE_STRONG,
                    theme::BODY,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, _| {
                    let id = this.client.request(Request::OpenFolder {
                        session: open.clone(),
                    });
                    this.pending.insert(id, Pending::Open);
                })),
            )
            .when(stoppable, |d| {
                d.child(
                    button("stop", "[x] detener", theme::DANGER, theme::DANGER).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let id = this.client.request(Request::Stop {
                                session: stop.clone(),
                            });
                            this.pending.insert(id, Pending::Stop);
                            this.notice = Some(("deteniendo…".into(), false));
                            cx.notify();
                        }),
                    ),
                )
            })
    }
}

/// The context in use: how much of the model's window, with a bar when its
/// size is known.
pub(super) fn context_section(session: &Session) -> Div {
    let section = section("CONTEXTO");
    let Some(context) = session.facts.context else {
        return section.child(
            div()
                .text_color(color(theme::MUTE))
                .child(match session.agent {
                    AgentCli::Codex => "Codex lo dice al abrir su chat",
                    AgentCli::ClaudeCode => "sin dato todavía",
                }),
        );
    };
    let used = tokens(context.used);
    let (Some(window), Some(share)) = (context.window, context.share()) else {
        return section.child(format!("{used} tokens"));
    };
    let tone = match share {
        s if s >= FULL => theme::DANGER,
        s if s >= HIGH => theme::WARNING,
        _ => theme::ACCENT,
    };
    section
        .child(
            div()
                .flex()
                .justify_between()
                .child(format!("{used} de {} tokens", tokens(window)))
                .child(
                    div()
                        .text_color(color(if share >= HIGH { tone } else { theme::INK }))
                        .child(format!("{:.0} %", share * 100.)),
                ),
        )
        .child(
            div()
                .h(px(6.))
                .w_full()
                .rounded(px(3.))
                .overflow_hidden()
                .bg(color(theme::SURFACE_ELEVATED))
                .child(
                    div()
                        .h_full()
                        .w(relative(share))
                        .min_w(px(2.))
                        .rounded(px(3.))
                        .bg(color(tone)),
                ),
        )
}
