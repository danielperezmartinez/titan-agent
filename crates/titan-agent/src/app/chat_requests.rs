//! What a chat asks the user: the requests that wait for an answer, with
//! their buttons, and the `/` and `@` menu of the field. Painting only;
//! `chat_view` routes and holds the state.

use std::collections::{BTreeMap, HashMap};

use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, Focusable, SharedString, Stateful, Subscription,
    Window, div, prelude::*, px,
};
use titan_agent::chat::question_answers;
use titan_agent::composer_menu::TriggerKind;
use titan_agent_core::chat::{
    ChatAnswer, ChatRequest, MenuAction, MenuEntry, Question, RequestKind,
};

use crate::theme::{self, color, hairline};

use super::MainView;
use super::chat_blocks::diff_text;
use super::chat_markdown::markdown_text;
use super::chat_select::Painter;
use super::composer::{Composer, ComposerEvent};

/// A question of a request: (request, question).
type QuestionAt = (String, String);

pub(super) type Others = HashMap<QuestionAt, Other>;

/// The field of «otra», inside its question.
pub(super) struct Other {
    pub(super) field: Entity<Composer>,
    _events: Subscription,
}

impl MainView {
    /// «otra» was chosen: its field opens, or takes the focus again.
    fn open_other(&mut self, at: QuestionAt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        if !chat.others.contains_key(&at) {
            let field = cx.new(|cx| {
                let mut field = Composer::single_line("", cx);
                field.set_placeholder("tu respuesta… · enter la envía");
                field
            });
            let of = at.clone();
            let events = cx.subscribe(&field, move |this, field, event: &ComposerEvent, cx| {
                match event {
                    ComposerEvent::Changed => {
                        let text = field.read(cx).text().to_string();
                        if let Some(chat) = this.chat.as_mut() {
                            chat.choices.insert(of.clone(), text);
                        }
                    }
                    ComposerEvent::Submit => this.answer_questions(&of.0),
                    ComposerEvent::Blurred => this.blur_composer = true,
                    ComposerEvent::MenuKey(_) | ComposerEvent::Attach(_) => {}
                }
                cx.notify();
            });
            chat.choices.remove(&at);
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

    /// Enter in «otra»: the answers go when no question is left.
    fn answer_questions(&mut self, request: &str) {
        let answers = self.chat.as_ref().and_then(|chat| {
            let requests = &chat.view.as_ref()?.state.requests;
            let found = requests.iter().find(|r| r.id == request)?;
            let RequestKind::Question { questions } = &found.kind else {
                return None;
            };
            question_answers(questions, &chosen(request, questions, &chat.choices))
        });
        if let Some(answers) = answers {
            self.answer_request(request, ChatAnswer::Answers { answers });
            self.blur_composer = true;
        }
    }
}

/// What is chosen in each question of `request`.
fn chosen(
    request: &str,
    questions: &[Question],
    choices: &HashMap<QuestionAt, String>,
) -> BTreeMap<String, String> {
    questions
        .iter()
        .filter_map(|q| {
            let text = choices.get(&(request.to_string(), q.id.clone()))?;
            Some((q.id.clone(), text.clone()))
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

/// A request that waits for the user, with its buttons.
pub(super) fn request_block(
    painter: &mut Painter,
    request: &ChatRequest,
    choices: &HashMap<QuestionAt, String>,
    others: &HashMap<QuestionAt, Entity<Composer>>,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let id = request.id.clone();
    let decide = |label: &'static str,
                  answer: ChatAnswer,
                  primary: bool,
                  danger: bool,
                  cx: &mut Context<MainView>| {
        let request = id.clone();
        answer_button(format!("answer-{id}-{label}"), label, primary, danger).on_click(cx.listener(
            move |this, _: &ClickEvent, _, cx| {
                this.answer_request(&request, answer.clone());
                cx.notify();
            },
        ))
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
    let title = |text: String| {
        div()
            .flex()
            .gap(px(8.))
            .child(div().text_color(color(theme::WARNING)).child("[?]"))
            .child(div().text_color(color(theme::INK)).child(text))
    };
    let buttons = |cx: &mut Context<MainView>| {
        div()
            .flex()
            .flex_wrap()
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
            let reject = answer_button(format!("answer-{id}-reject"), "rechazar", false, true)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let reason = this.chat_composer.read(cx).text().trim().to_string();
                    if reason.is_empty() {
                        return;
                    }
                    this.answer_request(&request_id, ChatAnswer::Reject { reason });
                    this.chat_composer.update(cx, |c, cx| c.clear(cx));
                    cx.notify();
                }));
            let request_id = request.id.clone();
            let approve = answer_button(
                format!("answer-{id}-terminal"),
                "[t] aprobar en el terminal",
                true,
                false,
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
            let mut frame = frame;
            for question in questions {
                frame = frame.child(title(question.question.clone()));
                let at = (request.id.clone(), question.id.clone());
                let other = others.get(&at).cloned();
                let choice = choices.get(&at).cloned();
                let mut labels: Vec<(String, String)> = question
                    .options
                    .iter()
                    .map(|o| (o.label.clone(), o.description.clone()))
                    .collect();
                if question.other {
                    labels.push((String::new(), "escribe tu respuesta".into()));
                }
                for (label, description) in labels {
                    // Writing the same words as an option does not choose it.
                    let selected = match &other {
                        Some(_) => label.is_empty(),
                        None => choice.as_deref() == Some(label.as_str()),
                    };
                    let field = other.clone().filter(|_| label.is_empty());
                    let (at, value) = (at.clone(), label.clone());
                    frame =
                        frame.child(
                            div()
                                .id(SharedString::from(format!(
                                    "opt-{}-{}-{}",
                                    request.id, question.id, label
                                )))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .mt(px(6.))
                                .px(px(8.))
                                .py(px(6.))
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
                                    if value.is_empty() {
                                        this.open_other(at.clone(), window, cx);
                                    } else if let Some(chat) = this.chat.as_mut() {
                                        chat.others.remove(&at);
                                        chat.choices.insert(at.clone(), value.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(div().text_color(color(theme::ACCENT)).child(if selected {
                                    "(*)"
                                } else {
                                    "( )"
                                }))
                                .child(div().text_color(color(theme::INK)).child(
                                    if label.is_empty() {
                                        "otra".to_string()
                                    } else {
                                        label.clone()
                                    },
                                ))
                                .child(match field {
                                    Some(field) => div().flex_grow_1().min_w(px(0.)).child(field),
                                    None => div().text_color(color(theme::MUTE)).child(description),
                                }),
                        );
                }
            }
            let answers = question_answers(questions, &chosen(&request.id, questions, choices));
            frame
                .child(
                    div()
                        .flex()
                        .mt(px(8.))
                        .child(if let Some(answers) = answers {
                            decide(
                                "[ok] responder",
                                ChatAnswer::Answers { answers },
                                true,
                                false,
                                cx,
                            )
                        } else {
                            answer_button(
                                format!("answer-{id}-wait"),
                                "elige una opción",
                                false,
                                false,
                            )
                        }),
                )
                .into_any_element()
        }
    }
}

/// The `/` or `@` menu, floating over the field.
pub(super) fn menu_overlay(
    rows: Vec<(usize, MenuEntry)>,
    selected: usize,
    kind: TriggerKind,
    cx: &mut Context<MainView>,
) -> Div {
    let mut menu = div()
        .absolute()
        .bottom(px(114.))
        .left(px(16.))
        .w(px(560.))
        .py(px(4.))
        .bg(color(theme::SURFACE_ELEVATED))
        .border_1()
        .border_color(color(theme::HAIRLINE_STRONG))
        .rounded(px(4.))
        .text_size(px(12.));
    if rows.is_empty() {
        return menu.child(
            div()
                .px(px(12.))
                .py(px(5.))
                .text_color(color(theme::MUTE))
                .child(match kind {
                    TriggerKind::Slash => "sin comandos que encajen",
                    TriggerKind::At => "sin ficheros que encajen",
                }),
        );
    }
    let mut group = String::new();
    // `index`: the row's place among the matching entries.
    for (index, entry) in rows {
        if entry.group != group {
            group = entry.group.clone();
            menu = menu.child(
                div()
                    .px(px(12.))
                    .pt(px(6.))
                    .pb(px(2.))
                    .text_size(px(11.))
                    .text_color(color(theme::STONE))
                    .child(group.to_uppercase()),
            );
        }
        let on = index == selected;
        menu = menu.child(
            div()
                .id(SharedString::from(format!("menu-{index}")))
                .flex()
                .gap(px(12.))
                .px(px(12.))
                .py(px(5.))
                .cursor_pointer()
                // Every row has the bar's room, so the chosen one does not
                // move its text.
                .border_l_2()
                .border_color(if on {
                    color(theme::ACCENT)
                } else {
                    gpui::rgba(0)
                })
                .when(on, |d| d.bg(color(theme::SURFACE)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let shown = this
                        .chat
                        .as_ref()
                        .and_then(|c| c.menu.as_ref())
                        .and_then(|m| m.shown.get(index).copied());
                    if let Some(shown) = shown {
                        this.accept_entry(shown, cx);
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(180.))
                        .flex_none()
                        .text_color(color(theme::INK))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(entry.label),
                )
                .child(
                    div()
                        .flex_grow_1()
                        .min_w(px(0.))
                        .text_color(color(theme::MUTE))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(entry.description),
                )
                .when(matches!(entry.action, MenuAction::Terminal { .. }), |d| {
                    d.child(div().text_color(color(theme::MUTE)).child("[t]"))
                }),
        );
    }
    menu
}
