//! The blocks of a conversation, with the look of Claude Code in its
//! terminal (docs/Decisiones visuales/Conversación con el aspecto de Claude
//! Code.md): an empty line between blocks, the user's messages on a band
//! after a `❯`, the agent's text and its tools after a `●`, and what a tool
//! gives under a `⎿`, folded to a few lines. Painting only; every text goes
//! through the [`Painter`], so it can be selected.

use std::collections::HashSet;

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, HighlightStyle, SharedString, Stateful,
    StyledText, Window, div, prelude::*, px,
};
use titan_agent::chat::{DiffLine, command_title, diff_body, plan_marker, preview};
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

/// What hangs from the line above, after a `⎿`.
fn hanging(body: impl IntoElement) -> Div {
    div()
        .pl(px(GUTTER))
        .text_color(color(theme::MUTE))
        .child(marked("⎿", theme::STONE, body))
}

/// `Name(what)` with the name in bold.
fn titled(painter: &mut Painter, name: String, what: &str) -> StyledText {
    let end = name.len();
    painter.text(
        "● ",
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

/// The agent's activity while it works, at the end of the conversation.
pub(super) fn working_line(tone: u32) -> AnyElement {
    div()
        .px(px(16.))
        .mt(px(LINE))
        .text_color(color(tone))
        .child(marked("✻", tone, "trabajando…"))
        .into_any_element()
}

/// One item of the conversation, the one in `row`.
pub(super) fn item_block(
    painter: &mut Painter,
    item: &ChatItem,
    row: usize,
    expanded: &HashSet<String>,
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
    let frame = div().px(px(16.)).when(row > 0, |d| d.mt(px(LINE)));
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
                        "❯",
                        theme::MUTE,
                        div()
                            .child(painter.text("❯ ", text.trim_end().to_string(), Vec::new()))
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
                .child(marked("●", theme::INK, body))
                .into_any_element()
        }
        ChatItemKind::Reasoning { text } => frame
            .text_color(color(theme::MUTE))
            .child(marked(
                "✻",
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
        ChatItemKind::Command {
            command,
            exit_code,
            tool,
            output,
        } => {
            let tone = match exit_code {
                Some(0) => theme::SUCCESS,
                Some(_) => theme::DANGER,
                None => theme::MUTE,
            };
            let (name, what) = command_title(command, tool.as_deref(), open);
            let (_, title_hidden) = preview(command, 2, open);
            let title = titled(painter, name, &what);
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
                .child(marked("●", tone, title))
                .child(hanging(body))
                .into_any_element()
        }
        ChatItemKind::FileChange { paths, diff } => {
            let title = titled(painter, "Edita".into(), &format!("({})", paths.join(", ")));
            let body = change(painter, diff, open, |hidden| fold(hidden, cx));
            frame
                .text_color(color(theme::BODY))
                .child(marked("●", theme::SUCCESS, title))
                .children(body)
                .into_any_element()
        }
        ChatItemKind::TurnDiff { diff } => {
            let title = titled(painter, "Cambios del turno".into(), "");
            // The edits above already show it: only how much, until opened.
            let (_, added, removed) = diff_body(diff);
            let body = if open {
                change(painter, diff, true, |hidden| fold(hidden, cx))
            } else {
                Some(hanging(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(format!("+{added} -{removed}"))
                        .children(fold(diff_body(diff).0.len(), cx)),
                ))
            };
            frame
                .child(marked("●", theme::SUCCESS, title))
                .children(body)
                .into_any_element()
        }
        ChatItemKind::Plan { steps } => {
            let title = titled(painter, "Plan".into(), "");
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
                .child(marked("●", theme::INK, title))
                .child(hanging(div().children(steps)))
                .into_any_element()
        }
        ChatItemKind::Note { text } => {
            let (shown, hidden) = preview(text.trim(), OUTPUT_LINES, open);
            let body = div()
                .child(painter.text("", shown, Vec::new()))
                .children(fold(hidden, cx));
            frame
                .text_color(color(theme::MUTE))
                .child(marked("●", theme::STONE, body))
                .into_any_element()
        }
    }
}

/// How much a change adds and removes, and its diff.
fn change(
    painter: &mut Painter,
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
        div()
            .child(format!("+{added} -{removed}"))
            .child(text)
            .children(if long { fold(hidden) } else { None }),
    ))
}
