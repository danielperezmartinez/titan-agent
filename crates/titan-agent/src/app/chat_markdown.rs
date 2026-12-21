//! Paints the agent's text with the markdown that
//! [`titan_agent::markdown`] reads, with the line breaks and blank lines it
//! has: headings in `ink`, list items with their marker in `mute`, quotes
//! with a `hairline` bar, fenced code on `terminal-bg`, tables with their
//! lines and, inside a line, `code` in `accent` and bold in `ink`.

use std::ops::Range;

use gpui::{Div, FontStyle, FontWeight, HighlightStyle, SharedString, div, prelude::*, px};
use titan_agent::markdown::{Inline, MdLine, inline, parse, parse_narrow};

use crate::theme::{self, color, hairline};

use super::chat_blocks::LINE;
use super::chat_select::Painter;

/// A line without its inline marks, and how each stretch is painted.
fn styled(line: &str) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let (text, spans) = inline(line);
    let highlights = spans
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
    (text, highlights)
}

/// The agent's text, line by line.
pub(super) fn markdown_text(painter: &mut Painter, text: &str) -> Div {
    let mut lines = div().flex().flex_col().text_color(color(theme::BODY));
    let parsed = if painter.wrap {
        parse_narrow(text)
    } else {
        parse(text)
    };
    for (n, line) in parsed.into_iter().enumerate() {
        let line = match line {
            MdLine::Heading { level, text } => {
                let (text, marks) = styled(&text);
                div()
                    .text_color(color(theme::INK))
                    .font_weight(if level <= 2 {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    })
                    .child(painter.text(&format!("{} ", "#".repeat(level as usize)), text, marks))
            }
            MdLine::Item {
                depth,
                marker,
                text,
            } => {
                let (text, marks) = styled(&text);
                let (shown, copied) = if marker == "·" {
                    ("-".to_string(), "- ".to_string())
                } else {
                    (marker.clone(), format!("{marker} "))
                };
                let copied = format!("{}{copied}", "  ".repeat(depth));
                div()
                    .flex()
                    .gap(px(8.))
                    .pl(px(depth as f32 * 16.))
                    .child(
                        div()
                            .flex_none()
                            .text_color(color(theme::MUTE))
                            .child(shown),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(painter.text(&copied, text, marks)),
                    )
            }
            MdLine::Quote(text) => {
                let (text, marks) = styled(&text);
                div()
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(hairline())
                    .text_color(color(theme::MUTE))
                    .child(painter.text("> ", text, marks))
            }
            MdLine::Code(code) => div()
                .my(px(4.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(4.))
                .bg(color(theme::TERMINAL_BG))
                .child(painter.text("", code.join("\n"), Vec::new())),
            // Wider than the window, it scrolls sideways: broken lines would
            // not read as a table. In the narrow window each row is a record.
            MdLine::Records(rows) => {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .my(px(4.))
                    .children(rows.into_iter().map(|row| {
                        let text = row
                            .into_iter()
                            .map(|(header, cell)| format!("{header}: {cell}"))
                            .collect::<Vec<_>>()
                            .join("\n");
                        div()
                            .pl(px(10.))
                            .border_l_2()
                            .border_color(hairline())
                            .child(painter.text("", text, Vec::new()))
                    }))
            }
            MdLine::Table(rows) => div().child(
                div()
                    .id(SharedString::from(format!("{}-table-{n}", painter.id())))
                    .my(px(4.))
                    .overflow_x_scroll()
                    .whitespace_nowrap()
                    .line_height(px(17.))
                    .child(painter.text("", rows.join("\n"), Vec::new())),
            ),
            MdLine::Rule => div().my(px(LINE / 2.)).h(px(1.)).bg(hairline()),
            MdLine::Blank => {
                painter.blank();
                div().h(px(LINE))
            }
            MdLine::Text(text) => {
                let (text, marks) = styled(&text);
                div().child(painter.text("", text, marks))
            }
        };
        lines = lines.child(line);
    }
    lines
}
