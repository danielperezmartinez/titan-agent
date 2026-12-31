//! «te necesita»: every request that waits for the user, of every session
//! (the daemon's `requests`), oldest first, one card each, answered right
//! there. Answering here or in the chat is the same and the first answer
//! wins (ADR-0020). The recent answers close the list, in `mute`.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Role, SharedString, div, prelude::*, px,
};
use titan_agent::chat::{DiffLine, Pick, diff_body, pick_answers};
use titan_agent::conversation::{SessionBody, crumb_name};
use titan_agent::narrow::{Answered, answer_word, inbox, remember_answer, request_summary};
use titan_agent_core::chat::{ChatAnswer, Question, RequestKind};
use titan_agent_core::protocol::{PendingRequest, Request};
use titan_agent_core::time::ago;

use crate::theme::{self, color, hairline};

use super::super::{MainView, Pending};
use super::{EditorFor, title, top_bar, wide_button};

/// Lines of a plan shown while it is folded.
const PLAN_LINES: usize = 4;

impl MainView {
    pub(super) fn inbox_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let requests = inbox(&self.requests);
        let mut list = div()
            .id("narrow-inbox")
            .flex()
            .flex_col()
            .flex_grow_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.narrow.inbox_scroll)
            .py(px(4.));
        if requests.is_empty() {
            list = list.child(
                div()
                    .px(px(16.))
                    .pt(px(16.))
                    .text_size(px(13.))
                    .text_color(color(theme::MUTE))
                    .child("nada te espera"),
            );
        }
        if let Some(error) = &self.narrow.inbox_error {
            list = list.child(
                div()
                    .px(px(16.))
                    .py(px(8.))
                    .text_size(px(13.))
                    .text_color(color(theme::DANGER))
                    .child(format!("[x] {error}")),
            );
        }
        for pending in &requests {
            let at = (pending.session.clone(), pending.request.id.clone());
            if !self.narrow.sending.contains(&at) {
                list = list.child(self.request_card(pending, cx));
            }
        }
        if !self.narrow.answered.is_empty() {
            list = list.child(
                div()
                    .px(px(16.))
                    .pt(px(16.))
                    .pb(px(4.))
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child("RESPONDIDAS"),
            );
            for answered in &self.narrow.answered {
                list = list.child(
                    div()
                        .px(px(16.))
                        .py(px(4.))
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(format!(
                            "{} · {} → {} · {}",
                            answered.name,
                            answered.summary,
                            answered.answer,
                            ago(answered.at_ms, self.now_ms)
                        )),
                );
            }
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(None, title("te necesita"), Vec::new()))
            .child(list)
    }

    /// One request: its pressable header, what it asks and its buttons.
    fn request_card(&self, pending: &PendingRequest, cx: &mut Context<Self>) -> Div {
        let session = self.sessions.iter().find(|s| s.key == pending.session);
        let name = session
            .map(|s| crumb_name(&s.name, &s.project).to_string())
            .unwrap_or_else(|| pending.session.clone());
        let facts = session
            .map(|s| {
                format!(
                    "{} · {} · {}",
                    s.agent,
                    s.project,
                    ago(pending.since_ms, self.now_ms)
                )
            })
            .unwrap_or_else(|| ago(pending.since_ms, self.now_ms));
        let key = pending.session.clone();
        let header = div()
            .id(SharedString::from(format!(
                "inbox-open-{}-{}",
                key, pending.request.id
            )))
            .role(Role::Button)
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(48.))
            .px(px(12.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.narrow_open_session(&key, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color(theme::INK))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color(theme::MUTE))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(facts),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(color(theme::ACCENT))
                    .child("abrir"),
            );
        // The `warning` stripe is the card's top edge, inside its radius.
        div()
            .flex()
            .flex_col()
            .flex_none()
            .mx(px(12.))
            .my(px(6.))
            .pt(px(2.))
            .rounded(px(4.))
            .bg(color(theme::WARNING))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .bg(color(theme::CANVAS))
                    .border_l_1()
                    .border_r_1()
                    .border_b_1()
                    .border_color(hairline())
                    .rounded_b(px(4.))
                    .child(header)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .px(px(12.))
                            .pb(px(12.))
                            .text_size(px(13.))
                            .children(self.request_body(pending, cx)),
                    ),
            )
    }

    fn request_body(&self, pending: &PendingRequest, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let session = pending.session.clone();
        let request = pending.request.id.clone();
        let fold = format!("{session}/{request}");
        let open = self.narrow.unfolded.contains(&fold);
        let mut out: Vec<AnyElement> = Vec::new();
        let say = |text: String| {
            div()
                .text_color(color(theme::BODY))
                .child(text)
                .into_any_element()
        };
        match &pending.request.kind {
            RequestKind::Command {
                command, reason, ..
            } => {
                out.push(say("quiere ejecutar una orden".into()));
                out.push(
                    div()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(4.))
                        .bg(color(theme::TERMINAL_BG))
                        .text_color(color(theme::INK))
                        .child(format!("$ {command}"))
                        .into_any_element(),
                );
                out.extend(reason.clone().map(|r| {
                    div()
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .child(r)
                        .into_any_element()
                }));
                out.push(self.allow_buttons(&session, &request, true, cx));
            }
            RequestKind::Files { paths, diff, .. } => {
                let (lines, added, removed) = diff_body(diff);
                let cwd = self
                    .sessions
                    .iter()
                    .find(|s| s.key == session)
                    .map(|s| s.cwd.clone())
                    .unwrap_or_default();
                let shown: Vec<&str> = paths.iter().map(|p| relative(p, &cwd)).collect();
                out.push(say("quiere editar".into()));
                out.push(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .h(px(44.))
                        .child(
                            div()
                                .min_w(px(0.))
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_color(color(theme::INK))
                                .child(shown.join(", ")),
                        )
                        .child(
                            div()
                                .text_color(color(theme::SUCCESS))
                                .child(format!("+{added}")),
                        )
                        .child(
                            div()
                                .text_color(color(theme::DANGER))
                                .child(format!("-{removed}")),
                        )
                        .child(div().flex_grow_1())
                        .child(self.fold_button(
                            &fold,
                            if open { "[^] diff" } else { "[v] diff" },
                            cx,
                        ))
                        .into_any_element(),
                );
                if open {
                    out.push(
                        div()
                            .flex()
                            .flex_col()
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(4.))
                            .bg(color(theme::TERMINAL_BG))
                            .text_size(px(12.))
                            .children(lines.into_iter().map(|(kind, line)| {
                                let tone = match kind {
                                    DiffLine::Added => theme::SUCCESS,
                                    DiffLine::Removed => theme::DANGER,
                                    DiffLine::Hunk => theme::MUTE,
                                    _ => theme::BODY,
                                };
                                div().text_color(color(tone)).child(line.to_string())
                            }))
                            .into_any_element(),
                    );
                }
                out.push(self.allow_buttons(&session, &request, true, cx));
            }
            RequestKind::Elicitation { server, message } => {
                out.push(say(format!("{server} pregunta")));
                out.push(say(message.clone()));
                out.push(self.allow_buttons(&session, &request, false, cx));
            }
            RequestKind::Plan { plan } => {
                out.push(say("propone un plan".into()));
                let plain = plan_text(plan);
                let shown: String = if open {
                    plain.clone()
                } else {
                    plain
                        .lines()
                        .take(PLAN_LINES)
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                out.push(
                    div()
                        .text_color(color(theme::BODY))
                        .child(shown)
                        .into_any_element(),
                );
                if plain.lines().count() > PLAN_LINES {
                    out.push(
                        div()
                            .flex()
                            .ml(px(-8.))
                            .child(self.fold_button(
                                &fold,
                                if open {
                                    "[^] plegar"
                                } else {
                                    "[v] todo el plan"
                                },
                                cx,
                            ))
                            .into_any_element(),
                    );
                }
                let (s, r) = (session.clone(), request.clone());
                out.push(
                    wide_button(
                        format!("inbox-terminal-{fold}"),
                        "[t] aprobar en el terminal",
                        52.,
                        true,
                        theme::INK,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.inbox_answer(&s, &r, ChatAnswer::Terminal);
                        this.narrow_open_session(&s, window, cx);
                        this.body = SessionBody::Terminal;
                        this.ensure_terminal(cx);
                    }))
                    .into_any_element(),
                );
                let (s, r) = (session.clone(), request.clone());
                out.push(
                    wide_button(
                        format!("inbox-reject-{fold}"),
                        "rechazar",
                        52.,
                        false,
                        theme::DANGER,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        let purpose = EditorFor::Reject { request: r.clone() };
                        this.open_answer_editor(&s, purpose, window, cx);
                    }))
                    .into_any_element(),
                );
            }
            RequestKind::Question { questions } => {
                out.extend(self.questions(&session, &request, questions, cx));
            }
        }
        out
    }

    fn fold_button(&self, fold: &str, label: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let key = fold.to_string();
        super::touch(format!("inbox-fold-{fold}"), label, theme::ACCENT)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if !this.narrow.unfolded.remove(&key) {
                    this.narrow.unfolded.insert(key.clone());
                }
                cx.notify();
            }))
            .into_any_element()
    }

    /// `[ok] permitir` and `denegar` in two columns, and «permitir en esta
    /// sesión» under them (`per_session`).
    fn allow_buttons(
        &self,
        session: &str,
        request: &str,
        per_session: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let button = |label: &'static str,
                      answer: ChatAnswer,
                      primary: bool,
                      tone: u32,
                      cx: &mut Context<Self>| {
            let (s, r) = (session.to_string(), request.to_string());
            wide_button(
                format!("inbox-{label}-{session}-{request}"),
                label,
                52.,
                primary,
                tone,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.inbox_answer(&s, &r, answer.clone());
                cx.notify();
            }))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(4.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().child(button(
                        "[ok] permitir",
                        ChatAnswer::Allow { session: false },
                        true,
                        theme::INK,
                        cx,
                    )))
                    .child(div().flex_1().child(button(
                        "denegar",
                        ChatAnswer::Deny,
                        false,
                        theme::DANGER,
                        cx,
                    ))),
            )
            .when(per_session, |d| {
                d.child(button(
                    "permitir en esta sesión",
                    ChatAnswer::Allow { session: true },
                    false,
                    theme::BODY,
                    cx,
                ))
            })
            .into_any_element()
    }

    /// Each question with its options, 56 px a row; with one question of
    /// one choice an option answers at once, otherwise `[ok] responder (N)`.
    fn questions(
        &self,
        session: &str,
        request: &str,
        questions: &[Question],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let at_once = questions.len() == 1 && !questions[0].multi;
        let mut out: Vec<AnyElement> = Vec::new();
        for question in questions {
            let at = (
                session.to_string(),
                request.to_string(),
                question.id.clone(),
            );
            let pick = self.narrow.choices.get(&at).cloned().unwrap_or_default();
            out.push(
                div()
                    .text_color(color(theme::INK))
                    .font_weight(FontWeight::BOLD)
                    .child(question.question.clone())
                    .into_any_element(),
            );
            for option in &question.options {
                let chosen = pick.chosen(&option.label);
                let mark = match (question.multi, chosen) {
                    (true, true) => "[x]",
                    (true, false) => "[ ]",
                    (false, true) => "(*)",
                    (false, false) => "( )",
                };
                let (at, q, label) = (at.clone(), question.clone(), option.label.clone());
                out.push(
                    div()
                        .id(SharedString::from(format!(
                            "inbox-opt-{}-{}-{}-{}",
                            at.0, at.1, at.2, label
                        )))
                        .role(Role::Button)
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .min_h(px(56.))
                        .px(px(12.))
                        .py(px(6.))
                        .border_1()
                        .rounded(px(4.))
                        .border_color(if chosen {
                            color(theme::ACCENT)
                        } else {
                            hairline()
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.narrow
                                .choices
                                .entry(at.clone())
                                .or_default()
                                .option(&q, &label);
                            if at_once {
                                this.inbox_answer_questions(&at.0, &at.1);
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_none()
                                .text_color(color(if chosen { theme::ACCENT } else { theme::MUTE }))
                                .child(mark),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_color(color(theme::INK))
                                        .child(option.label.clone()),
                                )
                                .when(!option.description.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(color(theme::MUTE))
                                            .child(option.description.clone()),
                                    )
                                }),
                        )
                        .into_any_element(),
                );
            }
            if question.other || question.options.is_empty() {
                let (s, r, q) = (
                    session.to_string(),
                    request.to_string(),
                    question.id.clone(),
                );
                let own = pick.own.clone().filter(|t| !t.trim().is_empty());
                out.push(
                    div()
                        .id(SharedString::from(format!("inbox-other-{s}-{r}-{q}")))
                        .role(Role::Button)
                        .flex()
                        .items_center()
                        .min_h(px(56.))
                        .px(px(12.))
                        .border_1()
                        .border_dashed()
                        .rounded(px(4.))
                        .border_color(color(theme::HAIRLINE_STRONG))
                        .text_color(color(if own.is_some() {
                            theme::ACCENT
                        } else {
                            theme::BODY
                        }))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            let purpose = EditorFor::Other {
                                request: r.clone(),
                                question: q.clone(),
                            };
                            this.open_answer_editor(&s, purpose, window, cx);
                        }))
                        .child(match own {
                            Some(text) => format!("otra: {text}"),
                            None => "otra…".into(),
                        })
                        .into_any_element(),
                );
            }
        }
        if !at_once {
            let picks = self.inbox_picks(session, request, questions);
            let ready = pick_answers(questions, &picks).is_some();
            let count = picks
                .values()
                .filter(|p| !p.labels.is_empty() || p.own.is_some())
                .count();
            let (s, r) = (session.to_string(), request.to_string());
            out.push(
                wide_button(
                    format!("inbox-send-{s}-{r}"),
                    format!("[ok] responder ({count})"),
                    52.,
                    ready,
                    if ready { theme::INK } else { theme::MUTE },
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.inbox_answer_questions(&s, &r);
                    cx.notify();
                }))
                .into_any_element(),
            );
        }
        out
    }

    fn inbox_picks(
        &self,
        session: &str,
        request: &str,
        questions: &[Question],
    ) -> BTreeMap<String, Pick> {
        questions
            .iter()
            .filter_map(|q| {
                let at = (session.to_string(), request.to_string(), q.id.clone());
                Some((q.id.clone(), self.narrow.choices.get(&at)?.clone()))
            })
            .collect()
    }

    /// The answers of a request of questions go when none is missing.
    pub(super) fn inbox_answer_questions(&mut self, session: &str, request: &str) {
        let Some(questions) = self.requests.iter().find_map(|p| {
            if p.session != session || p.request.id != request {
                return None;
            }
            match &p.request.kind {
                RequestKind::Question { questions } => Some(questions.clone()),
                _ => None,
            }
        }) else {
            return;
        };
        let picks = self.inbox_picks(session, request, &questions);
        if let Some(answers) = pick_answers(&questions, &picks) {
            self.inbox_answer(session, request, ChatAnswer::Answers { answers });
        }
    }

    /// Sends an answer from the inbox. The request hides while it goes; it
    /// goes to «respondidas» when the daemon takes it (its next list no
    /// longer has it), and comes back with the error if it refuses it.
    pub(super) fn inbox_answer(&mut self, session: &str, request: &str, answer: ChatAnswer) {
        let summary = self
            .requests
            .iter()
            .find(|p| p.session == session && p.request.id == request)
            .map(|p| request_summary(&p.request.kind))
            .unwrap_or_default();
        let name = self
            .sessions
            .iter()
            .find(|s| s.key == session)
            .map(|s| crumb_name(&s.name, &s.project).to_string())
            .unwrap_or_else(|| session.to_string());
        let answered = Answered {
            session: session.to_string(),
            name,
            summary,
            answer: answer_word(&answer),
            at_ms: self.now_ms,
        };
        self.narrow.inbox_error = None;
        self.narrow
            .sending
            .insert((session.to_string(), request.to_string()));
        let id = self.client.request(Request::ChatAnswer {
            session: session.to_string(),
            request: request.to_string(),
            answer,
        });
        self.pending
            .insert(id, Pending::InboxAnswer(request.to_string(), answered));
    }

    /// The daemon's answer to [`Self::inbox_answer`].
    pub(in crate::app) fn inbox_answered(
        &mut self,
        request: &str,
        answered: Answered,
        error: Option<String>,
    ) {
        let session = answered.session.clone();
        self.narrow
            .sending
            .remove(&(session.clone(), request.to_string()));
        match error {
            None => {
                self.narrow
                    .choices
                    .retain(|c, _| !(c.0 == session && c.1 == request));
                self.narrow.answer_drafts.retain(|(s, purpose), _| {
                    !(*s == session && purpose.request() == Some(request))
                });
                remember_answer(&mut self.narrow.answered, answered);
            }
            Some(message) => self.narrow.inbox_error = Some(message),
        }
    }
}

/// `path` from the session's folder, when it is inside.
fn relative<'a>(path: &'a str, cwd: &str) -> &'a str {
    if cwd.is_empty() {
        return path;
    }
    path.strip_prefix(cwd)
        .and_then(|rest| rest.strip_prefix(['/', '\\']))
        .unwrap_or(path)
}

/// A plan as plain lines: its headings without `#`, its code without
/// backticks (the inbox shows it folded, not as a document).
fn plan_text(plan: &str) -> String {
    plan.lines()
        .map(|line| line.trim_start_matches('#').trim_start().replace('`', ""))
        .skip_while(|line| line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
