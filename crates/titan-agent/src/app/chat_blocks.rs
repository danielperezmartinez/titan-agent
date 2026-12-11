//! The blocks of a chat (docs/Decisiones visuales/Conversación de sesión y
//! campo de texto común.md): conversation items, requests with their
//! buttons, diffs and the `/` and `@` menu. Painting only; `chat_view`
//! routes and holds the state.

use std::collections::{BTreeMap, HashMap, HashSet};

use gpui::{
    AnyElement, ClickEvent, Context, Div, SharedString, Stateful, Window, div, prelude::*, px,
};
use titan_agent::chat::{DiffLine, diff_lines, plan_marker, prefix, question_answers};
use titan_agent::composer_menu::TriggerKind;
use titan_agent_core::chat::{
    ChatAnswer, ChatItem, ChatItemKind, ChatRequest, MenuAction, MenuEntry, RequestKind,
};

use crate::theme::{self, color, hairline};

use super::MainView;
use super::chat_markdown::markdown_text;

/// A clickable `[…]` text.
pub(super) fn link(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .text_color(color(theme::ACCENT))
        .cursor_pointer()
        .child(label.into())
}

pub(super) fn diff_block(diff: &str) -> Div {
    div()
        .mt(px(6.))
        .mb(px(2.))
        .px(px(10.))
        .py(px(6.))
        .bg(color(theme::TERMINAL_BG))
        .border_1()
        .border_color(hairline())
        .text_size(px(12.))
        .children(diff_lines(diff).into_iter().map(|(kind, line)| {
            let tone = match kind {
                DiffLine::Added => theme::SUCCESS,
                DiffLine::Removed => theme::DANGER,
                DiffLine::Header | DiffLine::Hunk => theme::STONE,
                DiffLine::Context => theme::BODY,
            };
            div()
                .text_color(color(tone))
                .whitespace_nowrap()
                .child(if line.is_empty() {
                    " ".to_string()
                } else {
                    line.to_string()
                })
        }))
}

/// Where a painted item sits in its turn.
#[derive(Debug, Clone, Copy)]
pub(super) struct RowLook {
    /// It opens a block: hairline above (but on the first) and the prefix.
    pub starts_turn: bool,
    pub first: bool,
    /// The agent's turn that is running: `[>]` beside its prefix.
    pub working: bool,
}

/// One item of the conversation: a block of its own when it starts a turn,
/// otherwise a line of the turn above.
pub(super) fn item_block(
    item: &ChatItem,
    look: RowLook,
    agent: titan_agent_core::session::AgentCli,
    model: &str,
    expanded: &HashSet<String>,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let open = expanded.contains(&item.id);
    let id = item.id.clone();
    let toggle =
        move |this: &mut MainView, _: &ClickEvent, _: &mut Window, cx: &mut Context<MainView>| {
            if let Some(chat) = this.chat.as_mut()
                && !chat.expanded.remove(&id)
            {
                chat.expanded.insert(id.clone());
            }
            cx.notify();
        };
    let user = matches!(item.kind, ChatItemKind::User { .. });
    let row = if look.starts_turn {
        // The turn's prefix is the agent's even when its first item is a
        // command or the reasoning.
        let shown = if user {
            item.kind.clone()
        } else {
            ChatItemKind::Agent {
                text: String::new(),
            }
        };
        let tone = if user {
            theme::INK
        } else {
            theme::agent_color(agent)
        };
        div()
            .px(px(16.))
            .pt(px(10.))
            .pb(px(3.))
            .when(!look.first, |d| d.border_t_1().border_color(hairline()))
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .mb(px(2.))
                    .text_size(px(12.))
                    .children(
                        prefix(&shown, agent, model)
                            .map(|p| div().text_color(color(tone)).child(p)),
                    )
                    .when(look.working && !user, |d| {
                        d.child(div().text_color(color(theme::SUCCESS)).child("[>]"))
                    }),
            )
    } else {
        div().px(px(16.)).py(px(3.)).text_size(px(13.))
    };
    let row_id = SharedString::from(format!("item-{}", item.id));
    match &item.kind {
        ChatItemKind::User { text } => row
            .child(div().text_color(color(theme::BODY)).child(text.clone()))
            .into_any_element(),
        ChatItemKind::Agent { text } => row
            .child(if text.is_empty() && !item.done {
                div().text_color(color(theme::BODY)).child("…")
            } else {
                markdown_text(text)
            })
            .into_any_element(),
        ChatItemKind::Reasoning { text } => row
            .child(
                div()
                    .id(row_id)
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .on_click(cx.listener(toggle))
                    .child(if open {
                        "[^] pensando…"
                    } else {
                        "[v] pensando…"
                    }),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .text_color(color(theme::MUTE))
                        .text_size(px(12.))
                        .child(text.clone()),
                )
            })
            .into_any_element(),
        ChatItemKind::Command { command, exit_code } => {
            let tone = match exit_code {
                Some(0) => theme::SUCCESS,
                Some(_) => theme::DANGER,
                None => theme::MUTE,
            };
            let code = match exit_code {
                Some(code) => format!("· código {code}"),
                None if item.done => String::new(),
                None => "· en curso".into(),
            };
            row.child(
                div()
                    .flex()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .child(div().text_color(color(tone)).child("$"))
                    .child(div().text_color(color(theme::BODY)).child(command.clone()))
                    .child(div().text_color(color(theme::MUTE)).child(code)),
            )
            .into_any_element()
        }
        ChatItemKind::FileChange { paths, diff } => row
            .child(
                div()
                    .id(row_id)
                    .flex()
                    .gap(px(8.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .on_click(cx.listener(toggle))
                    .child(div().text_color(color(theme::MUTE)).child("edita"))
                    .child(div().text_color(color(theme::BODY)).child(paths.join(", ")))
                    .child(div().text_color(color(theme::ACCENT)).child(if open {
                        "[^]"
                    } else {
                        "[v]"
                    })),
            )
            .when(open, |d| d.child(diff_block(diff)))
            .into_any_element(),
        ChatItemKind::TurnDiff { diff } => row
            .child(
                div()
                    .id(row_id)
                    .flex()
                    .gap(px(8.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .on_click(cx.listener(toggle))
                    .child(
                        div()
                            .text_color(color(theme::MUTE))
                            .child("cambios del turno"),
                    )
                    .child(div().text_color(color(theme::ACCENT)).child(if open {
                        "[^]"
                    } else {
                        "[v]"
                    })),
            )
            .when(open, |d| d.child(diff_block(diff)))
            .into_any_element(),
        ChatItemKind::Plan { steps } => row
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child("plan"),
            )
            .children(steps.iter().map(|step| {
                let tone = match step.status {
                    titan_agent_core::chat::PlanStatus::Completed => theme::SUCCESS,
                    titan_agent_core::chat::PlanStatus::InProgress => theme::ACCENT,
                    titan_agent_core::chat::PlanStatus::Pending => theme::MUTE,
                };
                div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(
                        div()
                            .text_color(color(tone))
                            .child(plan_marker(step.status)),
                    )
                    .child(
                        div()
                            .text_color(color(theme::BODY))
                            .child(step.text.clone()),
                    )
            }))
            .into_any_element(),
        ChatItemKind::Note { text } => row
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(format!("[ok] {text}")),
            )
            .into_any_element(),
    }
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
    request: &ChatRequest,
    choices: &HashMap<(String, String), String>,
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
                    .child(format!("$ {command}")),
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
            .when(!diff.is_empty(), |d| d.child(diff_block(diff)))
            .child(buttons(cx))
            .into_any_element(),
        RequestKind::Elicitation { server, message } => frame
            .child(title(format!("{server} pregunta")))
            .child(
                div()
                    .mt(px(6.))
                    .text_color(color(theme::BODY))
                    .child(message.clone()),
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
                .child(div().mt(px(6.)).child(markdown_text(plan)))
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
                let chosen = choices
                    .get(&(request.id.clone(), question.id.clone()))
                    .cloned();
                let mut labels: Vec<(String, String)> = question
                    .options
                    .iter()
                    .map(|o| (o.label.clone(), o.description.clone()))
                    .collect();
                if question.other {
                    labels.push((
                        String::new(),
                        "otra · lo que hay escrito en el campo".into(),
                    ));
                }
                for (label, description) in labels {
                    let selected = chosen.as_deref() == Some(label.as_str());
                    let (request_id, question_id, value) =
                        (request.id.clone(), question.id.clone(), label.clone());
                    frame = frame.child(
                        div()
                            .id(SharedString::from(format!(
                                "opt-{}-{}-{}",
                                request.id, question.id, label
                            )))
                            .flex()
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
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                // «otra»: the user's own text, from the field.
                                let value = if value.is_empty() {
                                    this.chat_composer.read(cx).text().trim().to_string()
                                } else {
                                    value.clone()
                                };
                                if let Some(chat) = this.chat.as_mut() {
                                    chat.choices
                                        .insert((request_id.clone(), question_id.clone()), value);
                                }
                                cx.notify();
                            }))
                            .child(div().text_color(color(theme::ACCENT)).child(if selected {
                                "(*)"
                            } else {
                                "( )"
                            }))
                            .child(
                                div()
                                    .text_color(color(theme::INK))
                                    .child(if label.is_empty() {
                                        "otra".to_string()
                                    } else {
                                        label.clone()
                                    }),
                            )
                            .child(div().text_color(color(theme::MUTE)).child(description)),
                    );
                }
            }
            let chosen: BTreeMap<String, String> = questions
                .iter()
                .filter_map(|q| {
                    choices
                        .get(&(request.id.clone(), q.id.clone()))
                        .map(|text| (q.id.clone(), text.clone()))
                })
                .collect();
            let answers = question_answers(questions, &chosen);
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
