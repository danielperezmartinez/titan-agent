//! The blocks of a conversation, each session with the look of its CLI in
//! its terminal (docs/Decisiones visuales/Conversación con el aspecto de
//! cada CLI.md; the marks are in `titan_agent::chat_look`): an empty line
//! between blocks, the user's messages on a band, the agent's text and its
//! tools after a mark, and what a tool gives under it, folded to a few
//! lines. Painting only; every text goes
//! through the [`Painter`], so it can be selected.

use std::collections::HashSet;

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, HighlightStyle, SharedString, Stateful,
    StyledText, Window, div, prelude::*, px,
};
use titan_agent::chat::{DiffLine, command_title, diff_body, plan_marker, preview};
use titan_agent::chat_look::{Fold, Look, took, took_exact};
use titan_agent_core::chat::{ChatItem, ChatItemKind, PlanStatus};

use crate::theme::{self, color};

use super::MainView;
use super::chat_markdown::markdown_text;
use super::chat_select::Painter;
use super::images::{Pictures, message_images};

/// Height of a line of the conversation, and of the empty one between two
/// blocks.
pub(super) const LINE: f32 = 20.;
/// Room of the marker, at the left of every block.
const GUTTER: f32 = 20.;
/// Lines shown of what a command printed, and of a diff, while folded.
const OUTPUT_LINES: usize = 4;
const DIFF_LINES: usize = 14;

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

/// The first `max` lines of a diff as one text, and how many are left out.
pub(super) fn diff_text(painter: &mut Painter, diff: &str, max: usize) -> (StyledText, usize) {
    let (lines, ..) = diff_body(diff);
    // One line more is not worth a fold.
    let shown = if lines.len() <= max.saturating_add(1) {
        lines.len()
    } else {
        max
    };
    let mut text = String::new();
    let mut marks = Vec::new();
    for (kind, line) in &lines[..shown] {
        if !text.is_empty() {
            text.push('\n');
        }
        let start = text.len();
        text.push_str(line);
        let tone = match kind {
            DiffLine::Added => theme::SUCCESS,
            DiffLine::Removed => theme::DANGER,
            DiffLine::Header | DiffLine::Hunk => theme::STONE,
            DiffLine::Context => theme::BODY,
        };
        marks.push((
            start..text.len(),
            HighlightStyle {
                color: Some(theme::hsla(tone)),
                ..HighlightStyle::default()
            },
        ));
    }
    (painter.text("", text, marks), lines.len() - shown)
}

/// A marker and, at its right, what it marks.
fn marked(marker: &'static str, tone: u32, body: impl IntoElement) -> Div {
    div()
        .flex()
        .child(
            div()
                .flex_none()
                .w(px(GUTTER))
                .text_color(color(tone))
                .child(marker),
        )
        .child(div().flex_1().min_w(px(0.)).child(body))
}

/// What hangs from the line above, after the mark of `look`.
fn hanging(look: &Look, body: impl IntoElement) -> Div {
    div()
        .pl(px(GUTTER))
        .text_color(color(theme::MUTE))
        .child(marked(look.output, theme::STONE, body))
}

/// `Name(what)` with the name in bold.
fn titled(painter: &mut Painter, look: &Look, name: String, what: &str) -> StyledText {
    let end = name.len();
    painter.text(
        &format!("{} ", look.agent),
        name + what,
        vec![(
            0..end,
            HighlightStyle {
                color: Some(theme::hsla(theme::INK)),
                font_weight: Some(FontWeight::BOLD),
                ..HighlightStyle::default()
            },
        )],
    )
}

/// The agent's activity while it works, at the end of the conversation;
/// `seconds`: since the turn started, if it is known.
pub(super) fn working_line(look: &Look, tone: u32, seconds: Option<i64>) -> AnyElement {
    let text = match seconds {
        Some(seconds) => format!(
            "{} ({})",
            look.working_text,
            took(seconds.max(0) as u64 * 1000)
        ),
        None => look.working_text.to_string(),
    };
    div()
        .px(px(16.))
        .mt(px(LINE))
        .text_color(color(tone))
        .child(marked(look.working, tone, text))
        .into_any_element()
}

/// The line of a stretch of activity that is folded, or its way back.
pub(super) fn fold_line(
    fold: &Fold,
    row: usize,
    open: bool,
    now_ms: i64,
    cx: &mut Context<MainView>,
) -> AnyElement {
    let id = fold.id.clone();
    let when = fold
        .at
        .map(|at| format!(" · {}", titan_agent_core::time::ago(at * 1000, now_ms)))
        .unwrap_or_default();
    div()
        .px(px(16.))
        .when(row > 0, |d| d.mt(px(LINE)))
        .child(
            marked(
                if open { "▾" } else { "▸" },
                theme::MUTE,
                div()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(format!("{}{when}", fold.title)),
            )
            .id(SharedString::from(fold.id.clone()))
            .text_color(color(theme::MUTE))
            .cursor_pointer()
            .hover(|d| d.text_color(color(theme::BODY)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if let Some(chat) = this.chat.as_mut() {
                    if !chat.expanded.remove(&id) {
                        chat.expanded.insert(id.clone());
                    }
                    chat.select.clear();
                }
                cx.notify();
            })),
        )
        .into_any_element()
}

/// One item of the conversation, the one in `row`; `inside`: of an open
/// fold.
#[allow(clippy::too_many_arguments)]
pub(super) fn item_block(
    painter: &mut Painter,
    look: &Look,
    item: &ChatItem,
    row: usize,
    inside: bool,
    expanded: &HashSet<String>,
    now_ms: i64,
    pictures: &Pictures,
    cx: &mut Context<MainView>,
) -> AnyElement {
    painter.item(&item.id, row);
    let open = expanded.contains(&item.id);
    let id = item.id.clone();
    let toggle =
        move |this: &mut MainView, _: &ClickEvent, _: &mut Window, cx: &mut Context<MainView>| {
            if let Some(chat) = this.chat.as_mut() {
                if !chat.expanded.remove(&id) {
                    chat.expanded.insert(id.clone());
                }
                // Its texts are others now.
                chat.select.clear();
            }
            cx.notify();
        };
    // «… +12 líneas [v]», or the way back.
    let row_id = SharedString::from(format!("item-{}", item.id));
    let fold = |hidden: usize, cx: &mut Context<MainView>| {
        (hidden > 0 || open).then(|| {
            let label = if open {
                "[^] plegar".to_string()
            } else {
                format!("… +{hidden} líneas [v]")
            };
            link(row_id.clone(), label)
                .text_color(color(theme::MUTE))
                .on_click(cx.listener(toggle.clone()))
        })
    };
    let frame = div()
        .px(px(16.))
        .when(inside, |d| d.pl(px(16. + GUTTER)))
        .when(row > 0, |d| d.mt(px(LINE)));
    match &item.kind {
        ChatItemKind::User { text, images } => frame
            .child(
                div()
                    .mx(px(-8.))
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(4.))
                    .bg(color(theme::SURFACE))
                    .text_color(color(theme::INK))
                    .child(marked(
                        look.user,
                        theme::MUTE,
                        div()
                            .child(painter.text(
                                &format!("{} ", look.user),
                                text.trim_end().to_string(),
                                Vec::new(),
                            ))
                            .children(message_images(images, pictures)),
                    )),
            )
            .into_any_element(),
        ChatItemKind::Agent { text } => {
            let body = if text.is_empty() && !item.done {
                div().child("…")
            } else {
                markdown_text(painter, text.trim())
            };
            frame
                .child(marked(look.agent, theme::INK, body))
                .into_any_element()
        }
        ChatItemKind::Reasoning { text } => frame
            .text_color(color(theme::MUTE))
            .child(marked(
                look.thinking,
                theme::MUTE,
                div()
                    .id(row_id.clone())
                    .cursor_pointer()
                    .on_click(cx.listener(toggle.clone()))
                    .child(if open {
                        "pensando… [^]"
                    } else {
                        "pensando… [v]"
                    }),
            ))
            .when(open, |d| {
                d.child(div().pl(px(GUTTER)).italic().child(painter.text(
                    "",
                    text.trim().to_string(),
                    Vec::new(),
                )))
            })
            .into_any_element(),
        // Codex writes a command as in a shell: `$ order`, what it printed
        // and how it ended.
        ChatItemKind::Command {
            command,
            exit_code,
            tool: None,
            output,
            duration_ms,
        } if look.shell => {
            let (title, title_hidden) = preview(command, 2, open);
            let (shown, hidden) = preview(output.as_deref().unwrap_or(""), OUTPUT_LINES, open);
            let time = duration_ms
                .map(|ms| format!(" • {}", took_exact(ms)))
                .unwrap_or_default();
            let (tone, end) = match exit_code {
                Some(0) => (theme::SUCCESS, format!("✓{time}")),
                Some(code) => (theme::DANGER, format!("✗ código {code}{time}")),
                None if item.done => (theme::MUTE, format!("sin terminar{time}")),
                None => (theme::MUTE, "en curso…".to_string()),
            };
            frame
                .text_color(color(theme::INK))
                .child(marked(
                    "$",
                    theme::MUTE,
                    painter.text("$ ", title, Vec::new()),
                ))
                .child(hanging(
                    look,
                    div()
                        .when(!shown.is_empty(), |d| {
                            d.child(painter.text("", shown, Vec::new()))
                        })
                        .children(fold(hidden + title_hidden, cx))
                        .child(div().text_color(color(tone)).child(end)),
                ))
                .into_any_element()
        }
        ChatItemKind::Activity {
            label,
            what,
            output,
            failed,
        } => {
            let (what, what_hidden) = preview(what, 2, open);
            let lines = output.as_deref().map_or(0, |o| o.lines().count());
            let title = titled(painter, look, label.clone(), &format!(" {what}"));
            let tone = match (failed, item.done) {
                (true, _) => theme::DANGER,
                (_, false) => theme::MUTE,
                _ => theme::INK,
            };
            // What it gave says little until it is asked for, or it failed.
            let shown = output.clone().filter(|_| open || *failed);
            let hidden = if shown.is_some() { 0 } else { lines };
            let more = fold(hidden + what_hidden, cx).filter(|_| lines + what_hidden > 0);
            let body = (shown.is_some() || more.is_some()).then(|| {
                hanging(
                    look,
                    div()
                        .when(*failed, |d| d.text_color(color(theme::DANGER)))
                        .children(shown.map(|text| painter.text("", text, Vec::new())))
                        .children(more),
                )
            });
            frame
                .text_color(color(theme::BODY))
                .child(marked(look.agent, tone, title))
                .children(body)
                .into_any_element()
        }
        ChatItemKind::Asked { questions } => {
            let mut block = frame.flex().flex_col().gap(px(4.));
            for question in questions {
                let title = question.question.clone();
                let bold = HighlightStyle {
                    font_weight: Some(FontWeight::BOLD),
                    ..HighlightStyle::default()
                };
                let marks = vec![(0..title.len(), bold)];
                block = block.child(
                    marked("?", theme::ACCENT, painter.text("? ", title, marks))
                        .text_color(color(theme::INK)),
                );
                for option in &question.options {
                    block = block.child(div().pl(px(GUTTER)).text_color(color(theme::BODY)).child(
                        marked(
                            "•",
                            theme::MUTE,
                            painter.text("  • ", option.label.clone(), Vec::new()),
                        ),
                    ));
                }
            }
            block.into_any_element()
        }
        ChatItemKind::TurnEnd {
            duration_ms,
            at,
            error,
        } => {
            let mut parts: Vec<String> = Vec::new();
            parts.extend(error.clone());
            parts.extend(duration_ms.map(|ms| format!("trabajó {}", took(ms))));
            parts.extend(at.map(|at| titan_agent_core::time::ago(at * 1000, now_ms)));
            let tone = if error.is_some() {
                theme::DANGER
            } else {
                theme::MUTE
            };
            frame
                .text_color(color(tone))
                .child(
                    div()
                        .pl(px(GUTTER))
                        .child(painter.text("", parts.join(" · "), Vec::new())),
                )
                .into_any_element()
        }
        ChatItemKind::Command {
            command,
            exit_code,
            tool,
            output,
            ..
        } => {
            let tone = match exit_code {
                Some(0) => theme::SUCCESS,
                Some(_) => theme::DANGER,
                None => theme::MUTE,
            };
            let (name, what) = command_title(command, tool.as_deref(), open);
            let (_, title_hidden) = preview(command, 2, open);
            let title = titled(painter, look, name, &what);
            let (shown, hidden) = preview(output.as_deref().unwrap_or(""), OUTPUT_LINES, open);
            // Claude Code only says whether it failed, not the code.
            let failed = exit_code.filter(|code| *code != 0 && tool.is_none());
            let quiet = match (exit_code, item.done) {
                (None, false) => Some("en curso…".to_string()),
                _ if shown.is_empty() && title_hidden == 0 => failed
                    .map(|code| format!("código {code}"))
                    .or_else(|| Some("(sin salida)".into())),
                _ => failed.map(|code| format!("código {code}")),
            };
            let error = matches!(exit_code, Some(code) if *code != 0);
            let body = div()
                .when(error, |d| d.text_color(color(theme::DANGER)))
                .when(!shown.is_empty(), |d| {
                    d.child(painter.text("  ⎿ ", shown, Vec::new()))
                })
                .children(quiet)
                .children(fold(hidden + title_hidden, cx));
            frame
                .text_color(color(theme::BODY))
                .child(marked(look.agent, tone, title))
                .child(hanging(look, body))
                .into_any_element()
        }
        ChatItemKind::FileChange { paths, diff } => {
            let title = titled(
                painter,
                look,
                look.edits.into(),
                &look.edited(&paths.join(", ")),
            );
            let body = change(painter, look, diff, open, |hidden| fold(hidden, cx));
            frame
                .text_color(color(theme::BODY))
                .child(marked(look.agent, theme::SUCCESS, title))
                .children(body)
                .into_any_element()
        }
        ChatItemKind::TurnDiff { diff } => {
            let title = titled(painter, look, "Cambios del turno".into(), "");
            // The edits above already show it: only how much, until opened.
            let (_, added, removed) = diff_body(diff);
            let body = if open {
                change(painter, look, diff, true, |hidden| fold(hidden, cx))
            } else {
                Some(hanging(
                    look,
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(format!("+{added} -{removed}"))
                        .children(fold(diff_body(diff).0.len(), cx)),
                ))
            };
            frame
                .child(marked(look.agent, theme::SUCCESS, title))
                .children(body)
                .into_any_element()
        }
        ChatItemKind::Plan { steps } => {
            let title = titled(painter, look, "Plan".into(), "");
            let steps: Vec<Div> = steps
                .iter()
                .map(|step| {
                    let (tone, text) = match step.status {
                        PlanStatus::Completed => (theme::SUCCESS, theme::MUTE),
                        PlanStatus::InProgress => (theme::ACCENT, theme::INK),
                        PlanStatus::Pending => (theme::MUTE, theme::BODY),
                    };
                    let marker = plan_marker(step.status);
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_none()
                                .w(px(34.))
                                .text_color(color(tone))
                                .child(marker),
                        )
                        .child(div().flex_1().min_w(px(0.)).text_color(color(text)).child(
                            painter.text(&format!("{marker} "), step.text.clone(), Vec::new()),
                        ))
                })
                .collect();
            frame
                .child(marked(look.agent, theme::INK, title))
                .child(hanging(look, div().children(steps)))
                .into_any_element()
        }
        ChatItemKind::Note { text } => {
            let (shown, hidden) = preview(text.trim(), OUTPUT_LINES, open);
            let body = div()
                .child(painter.text("", shown, Vec::new()))
                .children(fold(hidden, cx));
            frame
                .text_color(color(theme::MUTE))
                .child(marked(look.agent, theme::STONE, body))
                .into_any_element()
        }
    }
}

/// How much a change adds and removes, and its diff.
fn change(
    painter: &mut Painter,
    look: &Look,
    diff: &str,
    open: bool,
    fold: impl FnOnce(usize) -> Option<Stateful<Div>>,
) -> Option<Div> {
    if diff.trim().is_empty() {
        return None;
    }
    let (_, added, removed) = diff_body(diff);
    let max = if open { usize::MAX } else { DIFF_LINES };
    let (text, hidden) = diff_text(painter, diff, max);
    // Opened, the way back only when there was something folded.
    let long = diff_body(diff).0.len() > DIFF_LINES + 1;
    Some(hanging(
        look,
        div()
            .child(format!("+{added} -{removed}"))
            .child(text)
            .children(if long { fold(hidden) } else { None }),
    ))
}
