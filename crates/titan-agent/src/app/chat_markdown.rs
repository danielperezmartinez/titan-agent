//! Paints the agent's text with the markdown that
//! [`titan_agent::markdown`] reads: headings in `ink`, list items with
//! their marker in `mute`, quotes with a `hairline` bar, fenced code on
//! `terminal-bg` and, inside a line, `code` in `accent`, bold in `ink`.

use gpui::{Div, FontStyle, FontWeight, HighlightStyle, StyledText, div, prelude::*, px};
use titan_agent::markdown::{Inline, MdLine, inline, parse};

use crate::theme::{self, color, hairline};

/// One line with its inline marks painted.
fn styled(line: &str) -> StyledText {
    let (text, spans) = inline(line);
    let highlights: Vec<_> = spans
        .into_iter()
        .map(|(range, kind)| {
            let style = match kind {
                Inline::Code => HighlightStyle {
                    color: Some(theme::hsla(theme::ACCENT)),
                    ..HighlightStyle::default()
                },
                Inline::Bold => HighlightStyle {
                    color: Some(theme::hsla(theme::INK)),
                    font_weight: Some(FontWeight::BOLD),
                    ..HighlightStyle::default()
                },
                Inline::Italic => HighlightStyle {
                    font_style: Some(FontStyle::Italic),
                    ..HighlightStyle::default()
                },
            };
            (range, style)
        })
        .collect();
    StyledText::new(text).with_highlights(highlights)
}

/// The agent's text, line by line.
pub(super) fn markdown_text(text: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .text_color(color(theme::BODY))
        .children(parse(text).into_iter().map(|line| {
            match line {
                MdLine::Heading { level, text } => div()
                    .mt(px(4.))
                    .text_color(color(theme::INK))
                    .font_weight(if level <= 2 {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .child(styled(&text)),
                MdLine::Item {
                    depth,
                    marker,
                    text,
                } => div()
                    .flex()
                    .gap(px(8.))
                    .pl(px(depth as f32 * 16.))
                    .child(
                        div()
                            .flex_none()
                            .text_color(color(theme::MUTE))
                            .child(marker),
                    )
                    .child(div().min_w(px(0.)).child(styled(&text))),
                MdLine::Quote(text) => div()
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(hairline())
                    .text_color(color(theme::MUTE))
                    .child(styled(&text)),
                MdLine::Code(lines) => div()
                    .my(px(4.))
                    .px(px(10.))
                    .py(px(6.))
                    .bg(color(theme::TERMINAL_BG))
                    .border_1()
                    .border_color(hairline())
                    .text_size(px(12.))
                    .children(lines.into_iter().map(|l| {
                        div().whitespace_nowrap().child(if l.is_empty() {
                            " ".to_string()
                        } else {
                            l
                        })
                    })),
                MdLine::Rule => div().my(px(6.)).h(px(1.)).bg(hairline()),
                MdLine::Blank => div().h(px(6.)),
                MdLine::Text(text) => div().child(styled(&text)),
            }
        }))
}
