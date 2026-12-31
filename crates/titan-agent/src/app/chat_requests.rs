//! What a chat asks the user: the requests that wait for an answer, with
//! their buttons, and the `/` and `@` menu of the field. Painting only;
//! `chat_view` routes and holds the state.

use std::collections::{BTreeMap, HashMap};

use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, Focusable, SharedString, Stateful, Subscription,
    Window, div, prelude::*, px,
};
use titan_agent::chat::{Pick, next_tab, pick_answers, tab_label};
use titan_agent_core::chat::{ChatAnswer, ChatRequest, Question, RequestKind};

use crate::theme::{self, color, hairline};

use super::MainView;
use super::chat_blocks::diff_text;
use super::chat_markdown::markdown_text;
use super::chat_select::Painter;
use super::composer::{Composer, ComposerEvent};
use super::narrow::EditorFor;

/// A question of a request: (request, question).
type QuestionAt = (String, String);

pub(super) type Others = HashMap<QuestionAt, Other>;

/// The field of «otra», inside its question.
pub(super) struct Other {
    pub(super) field: Entity<Composer>,
    _events: Subscription,
}

impl MainView {
    /// «otra» was clicked: its field opens and takes the focus, or (in a
    /// question of several options) closes if it was open.
    fn click_other(
        &mut self,
        at: QuestionAt,
        question: &Question,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        if !chat.choices.entry(at.clone()).or_default().other(question) {
            chat.others.remove(&at);
            cx.notify();
            return;
        }
        if !chat.others.contains_key(&at) {
            let field = cx.new(|cx| Composer::wrapping_line("tu respuesta… · enter la envía", cx));
            let of = at.clone();
            let events = cx.subscribe(&field, move |this, field, event: &ComposerEvent, cx| {
                match event {
                    ComposerEvent::Changed => {
                        let text = field.read(cx).text().to_string();
                        if let Some(chat) = this.chat.as_mut() {
                            chat.choices.entry(of.clone()).or_default().own = Some(text);
                        }
                    }
                    ComposerEvent::Submit => this.answer_questions(&of.0),
                    ComposerEvent::Blurred => this.blur_composer = true,
                    ComposerEvent::MenuKey(_) | ComposerEvent::Attach(_) => {}
                }
                cx.notify();
            });
            chat.others.insert(
                at.clone(),
                Other {
                    field,
                    _events: events,
                },
            );
        }
        let handle = chat.others[&at].field.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    /// An option was clicked. In a request of several questions, a choice
    /// that leaves no other to make in this one moves to the next tab.
    fn click_option(&mut self, at: QuestionAt, question: &Question, label: &str, count: usize) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        chat.choices
            .entry(at.clone())
            .or_default()
            .option(question, label);
        if !question.multi {
            chat.others.remove(&at);
            if count > 1 {
                let tab = chat.tabs.entry(at.0.clone()).or_default();
                *tab = next_tab(*tab, count);
            }
        }
    }

    /// Enter in «otra»: the answers go when no question is left, or the
    /// next question is shown.
    fn answer_questions(&mut self, request: &str) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let Some(questions) = chat.view.as_ref().and_then(|view| {
            let found = view.state.requests.iter().find(|r| r.id == request)?;
            match &found.kind {
                RequestKind::Question { questions } => Some(questions.clone()),
                _ => None,
            }
        }) else {
            return;
        };
        let answers = pick_answers(&questions, &picks(request, &questions, &chat.choices));
        if answers.is_none() {
            let tab = chat.tabs.entry(request.to_string()).or_default();
            *tab = next_tab(*tab, questions.len());
        }
        if let Some(answers) = answers {
            self.answer_request(request, ChatAnswer::Answers { answers });
        }
        self.blur_composer = true;
    }
}

/// What is picked in each question of `request`.
fn picks(
    request: &str,
    questions: &[Question],
    choices: &HashMap<QuestionAt, Pick>,
) -> BTreeMap<String, Pick> {
    questions
        .iter()
        .filter_map(|q| {
            let pick = choices.get(&(request.to_string(), q.id.clone()))?;
            Some((q.id.clone(), pick.clone()))
        })
        .collect()
}

fn answer_button(id: String, label: &'static str, primary: bool, danger: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .px(px(10.))
        .py(px(4.))
        .border_1()
        .rounded(px(4.))
        .border_color(if primary {
            color(theme::ACCENT)
        } else {
            hairline()
        })
        .bg(color(if primary {
            theme::SURFACE
        } else {
            theme::CANVAS
        }))
        .text_size(px(12.))
        .text_color(color(if danger {
            theme::DANGER
        } else if primary {
            theme::INK
        } else {
            theme::BODY
        }))
        .cursor_pointer()
        .child(label)
}

/// A button of a request as the narrow window wants it when `stacked`: the
/// whole width and 52 px high.
fn tall(button: Stateful<Div>, stacked: bool) -> Stateful<Div> {
    if stacked {
        button
            .w_full()
            .min_h(px(52.))
            .flex()
            .items_center()
            .justify_center()
    } else {
        button
    }
}

/// A request that waits for the user, with its buttons. In the narrow
/// window (`painter.wrap`) its buttons are stacked.
pub(super) fn request_block(
    painter: &mut Painter,
    request: &ChatRequest,
    choices: &HashMap<QuestionAt, Pick>,
    others: &HashMap<QuestionAt, Entity<Composer>>,
    tab: usize,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let id = request.id.clone();
    let stacked = painter.wrap;
    let decide = |label: &'static str,
                  answer: ChatAnswer,
                  primary: bool,
                  danger: bool,
                  cx: &mut Context<MainView>| {
        let request = id.clone();
        tall(
            answer_button(format!("answer-{id}-{label}"), label, primary, danger),
            stacked,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.answer_request(&request, answer.clone());
            cx.notify();
        }))
    };
    let frame = div()
        .mx(px(16.))
        .my(px(8.))
        .px(px(12.))
        .py(px(10.))
        .border_l_2()
        .border_color(color(theme::WARNING))
        .bg(color(theme::SURFACE))
        .text_size(px(13.));
    let buttons = |cx: &mut Context<MainView>| {
        div()
            .flex()
            .flex_wrap()
            .when(stacked, |d| d.flex_col())
            .gap(px(8.))
            .mt(px(8.))
            .child(decide(
                "[ok] permitir",
                ChatAnswer::Allow { session: false },
                true,
                false,
                cx,
            ))
            .child(decide(
                "permitir en esta sesión",
                ChatAnswer::Allow { session: true },
                false,
                false,
                cx,
            ))
            .child(decide("denegar", ChatAnswer::Deny, false, false, cx))
            .child(decide(
                "cancelar el turno",
                ChatAnswer::Cancel,
                false,
                true,
                cx,
            ))
    };
    match &request.kind {
        RequestKind::Command {
            command, reason, ..
        } => frame
            .child(title("quiere ejecutar una orden".into()))
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px(12.))
                    .text_color(color(theme::BODY))
                    .child(painter.text("", format!("$ {command}"), Vec::new())),
            )
            .children(reason.clone().map(|r| {
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(r)
            }))
            .child(buttons(cx))
            .into_any_element(),
        RequestKind::Files {
            paths,
            diff,
            reason,
        } => frame
            .child(title(format!("quiere editar {}", paths.join(", "))))
            .children(reason.clone().map(|r| {
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(r)
            }))
            .when(!diff.is_empty(), |d| {
                d.child(
                    div()
                        .my(px(6.))
                        .child(diff_text(painter, diff, usize::MAX).0),
                )
            })
            .child(buttons(cx))
            .into_any_element(),
        RequestKind::Elicitation { server, message } => frame
            .child(title(format!("{server} pregunta")))
            .child(
                div()
                    .mt(px(6.))
                    .text_color(color(theme::BODY))
                    .child(painter.text("", message.clone(), Vec::new())),
            )
            .child(
                div()
                    .flex()
                    .when(stacked, |d| d.flex_col())
                    .gap(px(8.))
                    .mt(px(8.))
                    .child(decide(
                        "[ok] permitir",
                        ChatAnswer::Allow { session: false },
                        true,
                        false,
                        cx,
                    ))
                    .child(decide("denegar", ChatAnswer::Deny, false, false, cx))
                    .child(decide("cancelar", ChatAnswer::Cancel, false, true, cx)),
            )
            .into_any_element(),
        // Claude Code's plan: rejected here with the field's text as the
        // reason, approved in the terminal (no hook can approve it).
        RequestKind::Plan { plan } => {
            let request_id = request.id.clone();
            let reject = tall(
                answer_button(format!("answer-{id}-reject"), "rechazar", false, true),
                stacked,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                // The narrow chat has no field: the reason is written in
                // the editor.
                if stacked {
                    if let Some(session) = this.chat.as_ref().map(|c| c.key.clone()) {
                        let purpose = EditorFor::Reject {
                            request: request_id.clone(),
                        };
                        this.open_answer_editor(&session, purpose, window, cx);
                    }
                    return;
                }
                let reason = this.chat_composer.read(cx).text().trim().to_string();
                if reason.is_empty() {
                    return;
                }
                this.answer_request(&request_id, ChatAnswer::Reject { reason });
                this.chat_composer.update(cx, |c, cx| c.clear(cx));
                cx.notify();
            }));
            let request_id = request.id.clone();
            let approve = tall(
                answer_button(
                    format!("answer-{id}-terminal"),
                    "[t] aprobar en el terminal",
                    true,
                    false,
                ),
                stacked,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.answer_request(&request_id, ChatAnswer::Terminal);
                this.body = titan_agent::conversation::SessionBody::Terminal;
                cx.notify();
            }));
            frame
                .child(title("propone un plan".into()))
                .child(div().mt(px(6.)).child(markdown_text(painter, plan)))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .when(stacked, |d| d.flex_col())
                        .gap(px(8.))
                        .mt(px(8.))
                        .child(approve)
                        .child(reject),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .text_size(px(12.))
                        .text_color(color(theme::STONE))
                        .child("para rechazarlo, escribe el motivo en el campo"),
                )
                .into_any_element()
        }
        RequestKind::Question { questions } => {
            let at = (choices, others, tab, stacked);
            question_block(frame, request, questions, at, cx)
        }
    }
}

/// A click that shows tab `n` of `request`.
fn go_to_tab(
    request: &str,
    n: usize,
    cx: &mut Context<MainView>,
) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
    let request = request.to_string();
    cx.listener(move |this, _: &ClickEvent, _, cx| {
        if let Some(chat) = this.chat.as_mut() {
            chat.tabs.insert(request.clone(), n);
        }
        cx.notify();
    })
}

/// The title of a request: `[?]` and its text, which wraps.
fn title(text: String) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .text_color(color(theme::WARNING))
                .child("[?]"),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_color(color(theme::INK))
                .child(text),
        )
}

/// The questions of a request. Several go in tabs, as in Claude Code's
/// terminal: one question at a time, and a last tab to review the answers
/// and send them.
/// What a question block shows: the picks, the «otra» fields, the tab and
/// whether its buttons are stacked.
type QuestionState<'a> = (
    &'a HashMap<QuestionAt, Pick>,
    &'a HashMap<QuestionAt, Entity<Composer>>,
    usize,
    bool,
);

fn question_block(
    frame: Div,
    request: &ChatRequest,
    questions: &[Question],
    (choices, others, tab, stacked): QuestionState,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let picked = picks(&request.id, questions, choices);
    let answered = |q: &Question| picked.get(&q.id).and_then(|p| p.answer(q));
    let count = questions.len();
    let tabbed = count > 1;
    let tab = tab.min(count);
    let mut frame = frame;
    if tabbed {
        let mut strip = div().flex().flex_wrap().gap(px(6.)).mb(px(8.));
        let names = questions
            .iter()
            .enumerate()
            .map(|(n, q)| (n, tab_label(q, n, answered(q).is_some())))
            .chain(std::iter::once((count, "enviar".to_string())));
        for (n, name) in names {
            let on = n == tab;
            strip = strip.child(
                div()
                    .id(SharedString::from(format!("qtab-{}-{n}", request.id)))
                    .px(px(8.))
                    .py(px(2.))
                    .border_1()
                    .rounded(px(4.))
                    .border_color(if on { color(theme::ACCENT) } else { hairline() })
                    .bg(color(if on { theme::CANVAS } else { theme::SURFACE }))
                    .text_size(px(12.))
                    .text_color(color(if on { theme::INK } else { theme::BODY }))
                    .cursor_pointer()
                    .on_click(go_to_tab(&request.id, n, cx))
                    .child(name),
            );
        }
        frame = frame.child(strip);
    }
    let answers = pick_answers(questions, &picked);
    let send = |answers: Option<std::collections::BTreeMap<String, String>>,
                cx: &mut Context<MainView>| match answers {
        Some(answers) => {
            let request = request.id.clone();
            tall(
                answer_button(
                    format!("answer-{}-send", request),
                    "[ok] responder",
                    true,
                    false,
                ),
                stacked,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.answer_request(
                    &request,
                    ChatAnswer::Answers {
                        answers: answers.clone(),
                    },
                );
                cx.notify();
            }))
        }
        None => tall(
            answer_button(
                format!("answer-{}-wait", request.id),
                if tabbed {
                    "faltan respuestas"
                } else {
                    "elige una opción"
                },
                false,
                false,
            ),
            stacked,
        ),
    };
    // The review: each question with its answer, and the button.
    if tab == count {
        for (n, question) in questions.iter().enumerate() {
            let answer = answered(question);
            frame = frame.child(title(question.question.clone())).child(
                div()
                    .id(SharedString::from(format!("qreview-{}-{n}", request.id)))
                    .ml(px(28.))
                    .mb(px(6.))
                    .text_size(px(12.))
                    .cursor_pointer()
                    .on_click(go_to_tab(&request.id, n, cx))
                    .child(match answer {
                        Some(text) => div()
                            .text_color(color(theme::ACCENT))
                            .child(format!("→ {text}")),
                        None => div()
                            .text_color(color(theme::WARNING))
                            .child("sin responder · pulsa para elegir"),
                    }),
            );
        }
        return frame
            .child(div().flex().mt(px(8.)).child(send(answers, cx)))
            .into_any_element();
    }
    let question = &questions[tab];
    frame = frame.child(title(question.question.clone()));
    if question.multi {
        frame = frame.child(
            div()
                .ml(px(28.))
                .text_size(px(12.))
                .text_color(color(theme::STONE))
                .child("puedes elegir varias"),
        );
    }
    let at = (request.id.clone(), question.id.clone());
    let pick = picked.get(&question.id).cloned().unwrap_or_default();
    let field = others.get(&at).cloned();
    let open_question = question.options.is_empty();
    let mut rows: Vec<(Option<String>, String)> = question
        .options
        .iter()
        .map(|o| (Some(o.label.clone()), o.description.clone()))
        .collect();
    if question.other {
        rows.push((None, "escribe tu respuesta".into()));
    }
    for (label, description) in rows {
        let selected = match &label {
            Some(label) => pick.chosen(label),
            None => pick.own.is_some(),
        };
        let mark = match (question.multi, selected) {
            (true, true) => "[x]",
            (true, false) => "[ ]",
            (false, true) => "(*)",
            (false, false) => "( )",
        };
        let name = match &label {
            Some(label) => label.clone(),
            None if open_question => "respuesta".into(),
            None => "otra".into(),
        };
        let own = field.clone().filter(|_| label.is_none());
        let (at, q) = (at.clone(), question.clone());
        frame = frame.child(
            div()
                .id(SharedString::from(format!(
                    "opt-{}-{}-{}",
                    request.id,
                    question.id,
                    label.as_deref().unwrap_or("")
                )))
                .flex()
                .items_start()
                .gap(px(10.))
                .mt(px(6.))
                .px(px(8.))
                .py(px(6.))
                .when(stacked, |d| d.min_h(px(56.)).items_center())
                .border_1()
                .rounded(px(4.))
                .border_color(if selected {
                    color(theme::ACCENT)
                } else {
                    hairline()
                })
                .bg(color(theme::CANVAS))
                .text_size(px(12.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    match &label {
                        Some(label) => this.click_option(at.clone(), &q, label, count),
                        None => this.click_other(at.clone(), &q, window, cx),
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_none()
                        .text_color(color(theme::ACCENT))
                        .child(mark),
                )
                .child(
                    div()
                        .flex_none()
                        .max_w(px(260.))
                        .text_color(color(theme::INK))
                        .child(name),
                )
                .child(match own {
                    Some(field) => div().flex_1().min_w(px(0.)).child(field),
                    None => div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_color(color(theme::MUTE))
                        .child(description),
                }),
        );
    }
    let mut foot = div()
        .flex()
        .flex_wrap()
        .when(stacked, |d| d.flex_col())
        .gap(px(8.))
        .mt(px(8.));
    if tabbed {
        if tab > 0 {
            foot = foot.child(
                tall(
                    answer_button(format!("qprev-{}", request.id), "← anterior", false, false),
                    stacked,
                )
                .on_click(go_to_tab(&request.id, tab - 1, cx)),
            );
        }
        foot = foot.child(
            tall(
                answer_button(
                    format!("qnext-{}", request.id),
                    if tab + 1 == count {
                        "revisar y enviar →"
                    } else {
                        "siguiente →"
                    },
                    answered(question).is_some(),
                    false,
                ),
                stacked,
            )
            .on_click(go_to_tab(&request.id, tab + 1, cx)),
        );
    } else {
        foot = foot.child(send(answers, cx));
    }
    frame.child(foot).into_any_element()
}

/// The session waits for an answer that did not come to the chat (a
/// session that titan-agent did not launch has no hooks): it is only in
/// the terminal. `queued`: messages wait for it in the queue.
pub(super) fn terminal_wait_block(queued: bool, cx: &mut Context<MainView>) -> AnyElement {
    let open = answer_button(
        "answer-terminal-wait".into(),
        "[t] responder en el terminal",
        true,
        false,
    )
    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
        this.body = titan_agent::conversation::SessionBody::Terminal;
        cx.notify();
    }));
    let mut why = "Tiene abierta una pregunta o un permiso que no ha llegado al chat: \
                   solo llegan los de las sesiones que lanza titan-agent, o los de todas si \
                   lo activas en Configuración ([*])."
        .to_string();
    if queued {
        why.push_str(" Los mensajes en cola le llegarán cuando respondas.");
    }
    div()
        .mx(px(16.))
        .my(px(8.))
        .px(px(12.))
        .py(px(10.))
        .border_l_2()
        .border_color(color(theme::WARNING))
        .bg(color(theme::SURFACE))
        .text_size(px(13.))
        .child(title("te espera en el terminal".into()))
        .child(
            div()
                .mt(px(6.))
                .text_size(px(12.))
                .text_color(color(theme::BODY))
                .child(why),
        )
        .child(div().flex().mt(px(8.)).child(open))
        .into_any_element()
}
