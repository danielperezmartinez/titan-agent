//! The text of the common field: shaping with its markdown look
//! (`titan_agent::composer_marks`), the hanging indent of lists and quotes,
//! the selection and the cursor.

use titan_agent::composer::ComposerText;
use titan_agent::composer_marks::{Look, marked_lines};

use gpui::{
    App, Bounds, ElementId, ElementInputHandler, Font, FontStyle, FontWeight, GlobalElementId,
    LayoutId, PaintQuad, Pixels, Point, SharedString, StrikethroughStyle, Style, TextRun,
    UnderlineStyle, Window, WrappedLine, fill, point, prelude::*, px, relative, size,
};

use crate::theme::{self, color, hsla};

use super::Composer;

/// Text size and line height of a field.
#[derive(Debug, Clone, Copy)]
pub(super) struct Metrics {
    pub(super) font: Pixels,
    pub(super) line: Pixels,
}

/// Side of the bullet of a list.
const BULLET: f32 = 5.;

/// A piece of the last layout: a hard line, or the prefix of a list item
/// and, at its right, the rest of the item. In the order of the text.
pub(super) struct LaidLine {
    line: WrappedLine,
    /// The field's line height.
    height: Pixels,
    /// Where it starts in the text.
    start: usize,
    top: Pixels,
    left: Pixels,
}

/// Top-left of the char at `offset`, in content coordinates.
pub(super) fn position(lines: &[LaidLine], offset: usize) -> Option<Point<Pixels>> {
    let laid = lines.iter().rev().find(|l| l.start <= offset)?;
    let local = laid
        .line
        .position_for_index(offset - laid.start, laid.height)?;
    Some(point(laid.left + local.x, laid.top + local.y))
}

/// The offset of the char at a point of the content.
pub(super) fn offset_at(lines: &[LaidLine], p: Point<Pixels>) -> usize {
    let Some(mut at) = lines
        .iter()
        .rposition(|l| l.top <= p.y)
        .or((!lines.is_empty()).then_some(0))
    else {
        return 0;
    };
    // On the bullet: the prefix, in the same row.
    let first_row = p.y < lines[at].top + lines[at].height;
    if at > 0 && p.x < lines[at].left && first_row {
        at -= 1;
    }
    let laid = &lines[at];
    let local = point((p.x - laid.left).max(px(0.)), (p.y - laid.top).max(px(0.)));
    let index = match laid.line.closest_index_for_position(local, laid.height) {
        Ok(i) | Err(i) => i,
    };
    laid.start + index
}

/// How a run of the text is drawn.
fn run(len: usize, font: &Font, look: Look) -> TextRun {
    let mut font = font.clone();
    if look.bold {
        font.weight = FontWeight::BOLD;
    }
    if look.italic {
        font.style = FontStyle::Italic;
    }
    let tone = if look.mark {
        theme::STONE
    } else if look.code {
        theme::ACCENT
    } else if look.quote {
        theme::MUTE
    } else if look.bold || look.italic {
        theme::INK
    } else {
        theme::BODY
    };
    TextRun {
        len,
        font,
        color: if look.bullet {
            gpui::transparent_black()
        } else {
            hsla(tone)
        },
        background_color: None,
        // The window has no italic font: the line says it.
        underline: (look.italic && !look.mark).then(|| UnderlineStyle {
            color: Some(hsla(theme::STONE)),
            thickness: px(1.),
            wavy: false,
        }),
        strikethrough: (look.struck && !look.mark).then(|| StrikethroughStyle {
            color: Some(hsla(theme::MUTE)),
            thickness: px(1.),
        }),
    }
}

/// Shapes `text`, without line breaks, and adds it to `laid`. Its rows.
fn lay(
    laid: &mut Vec<LaidLine>,
    text: SharedString,
    runs: &[TextRun],
    width: Option<Pixels>,
    (start, at): (usize, Point<Pixels>),
    metrics: Metrics,
    window: &Window,
) -> usize {
    let shaped = window
        .text_system()
        .shape_text(text, metrics.font, runs, width, None)
        .unwrap_or_default();
    let mut rows = 0;
    for line in shaped {
        let top = at.y + metrics.line * rows as f32;
        rows += line.wrap_boundaries().len() + 1;
        laid.push(LaidLine {
            line,
            height: metrics.line,
            start,
            top,
            left: at.x,
        });
    }
    rows
}

/// The layout of the whole text and its rows. A field of one line shows
/// its text as it is, without markdown nor wrapping.
fn lay_out(
    content: &ComposerText,
    single: bool,
    font: &Font,
    width: Pixels,
    metrics: Metrics,
    window: &Window,
) -> (Vec<LaidLine>, usize) {
    let text = &content.text;
    let mut laid = Vec::new();
    if single {
        let runs = [run(text.len(), font, Look::default())];
        let runs = with_composition(&runs, 0, content);
        let rows = lay(
            &mut laid,
            text.clone().into(),
            &runs,
            None,
            (0, Point::default()),
            metrics,
            window,
        );
        return (laid, rows);
    }
    let (mut start, mut rows) = (0, 0);
    for (line, marked) in text.split('\n').zip(marked_lines(text)) {
        let runs: Vec<TextRun> = marked
            .runs
            .iter()
            .map(|(len, look)| run(*len, font, *look))
            .collect();
        let runs = with_composition(&runs, start, content);
        let mut at = point(px(0.), metrics.line * rows as f32);
        let (prefix, rest) = cut(&runs, marked.hang);
        let mut from = 0;
        if marked.hang > 0 {
            let text = line[..marked.hang].to_string().into();
            lay(&mut laid, text, &prefix, None, (start, at), metrics, window);
            at.x = laid
                .last()
                .map_or(px(0.), |l| l.line.size(metrics.line).width);
            from = marked.hang;
        }
        rows += lay(
            &mut laid,
            line[from..].to_string().into(),
            if from > 0 { &rest } else { &runs },
            Some((width - at.x).max(metrics.font)),
            (start + from, at),
            metrics,
            window,
        );
        start += line.len() + 1;
    }
    (laid, rows)
}

/// The runs of a line that starts at `start`, with what the input method
/// is composing underlined.
fn with_composition(runs: &[TextRun], start: usize, content: &ComposerText) -> Vec<TextRun> {
    let len: usize = runs.iter().map(|r| r.len).sum();
    let Some(marked) = &content.marked else {
        return runs.to_vec();
    };
    let from = marked.start.saturating_sub(start).min(len);
    let to = marked.end.saturating_sub(start).min(len);
    let (before, rest) = cut(runs, from);
    let (composed, after) = cut(&rest, to - from);
    let composed = composed.into_iter().map(|run| TextRun {
        underline: Some(UnderlineStyle {
            color: Some(run.color),
            thickness: px(1.),
            wavy: false,
        }),
        ..run
    });
    before.into_iter().chain(composed).chain(after).collect()
}

/// The runs of the first `at` bytes and those of the rest.
fn cut(runs: &[TextRun], at: usize) -> (Vec<TextRun>, Vec<TextRun>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut start = 0;
    for run in runs {
        let left = at.saturating_sub(start).min(run.len);
        if left > 0 {
            before.push(TextRun {
                len: left,
                ..run.clone()
            });
        }
        if left < run.len {
            after.push(TextRun {
                len: run.len - left,
                ..run.clone()
            });
        }
        start += run.len;
    }
    (before, after)
}

/// A dot in place of the dash of each item.
fn bullets(text: &str, laid: &[LaidLine], origin: Point<Pixels>) -> Vec<PaintQuad> {
    let mut start = 0;
    let mut out = Vec::new();
    for (line, marked) in text.split('\n').zip(marked_lines(text)) {
        let mut at = start;
        for (len, look) in &marked.runs {
            if look.bullet
                && let (Some(a), Some(b)) = (position(laid, at), position(laid, at + len))
            {
                let center = point((a.x + b.x) / 2., a.y + laid[0].height / 2.);
                let corner = origin + center - point(px(BULLET / 2.), px(BULLET / 2.));
                let dot = Bounds::new(corner, size(px(BULLET), px(BULLET)));
                out.push(fill(dot, color(theme::INK)).corner_radii(px(BULLET / 2.)));
            }
            at += len;
        }
        start += line.len() + 1;
    }
    out
}

pub(super) struct ComposerElement {
    pub(super) input: gpui::Entity<Composer>,
}

pub(super) struct Prepainted {
    selection: Vec<PaintQuad>,
    /// The bullets of the lists.
    bullets: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
}

impl IntoElement for ComposerElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for ComposerElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepainted {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let empty = content.text.is_empty();
        // A field that wraps is laid out like one of several lines.
        let single = input.single && !input.wrap;
        let font = window.text_style().font();
        let metrics = input.metrics();
        let line_height = metrics.line;
        let (laid, rows) = if empty {
            let look = run(input.placeholder.len(), &font, Look::default());
            let look = TextRun {
                color: hsla(theme::STONE),
                ..look
            };
            let mut laid = Vec::new();
            let text = input.placeholder.clone();
            let rows = lay(
                &mut laid,
                text,
                &[look],
                Some(bounds.size.width),
                (0, Point::default()),
                metrics,
                window,
            );
            (laid, rows)
        } else {
            lay_out(&content, single, &font, bounds.size.width, metrics, window)
        };
        let height = line_height * rows as f32;

        let focused = input.focus.is_focused(window);
        let mut scroll = input.scroll;
        let cursor_offset = if empty { 0 } else { content.cursor() };
        // Keep the cursor visible.
        let cursor_at = position(&laid, cursor_offset);
        if let Some(at) = cursor_at.filter(|_| input.reveal) {
            if at.y < scroll {
                scroll = at.y;
            } else if at.y + line_height > scroll + bounds.size.height {
                scroll = at.y + line_height - bounds.size.height;
            }
        }
        let max_scroll = (height - bounds.size.height).max(px(0.));
        scroll = scroll.clamp(px(0.), max_scroll);
        // One line wider than its field: its cursor stays in view.
        let aside = cursor_at
            .filter(|_| single)
            .map_or(px(0.), |at| (at.x + px(2.) - bounds.size.width).max(px(0.)));
        let origin = point(bounds.origin.x - aside, bounds.origin.y - scroll);

        let bullets = if empty {
            Vec::new()
        } else {
            bullets(&content.text, &laid, origin)
        };
        let mut selection = Vec::new();
        if !empty && !content.selection.is_empty() {
            let (Some(a), Some(b)) = (
                position(&laid, content.selection.start),
                position(&laid, content.selection.end),
            ) else {
                return Prepainted {
                    selection,
                    bullets,
                    cursor: None,
                };
            };
            let highlight = color(theme::ACCENT).alpha(0.35);
            let mut y = a.y;
            while y <= b.y {
                let left = if y == a.y { a.x } else { px(0.) };
                let right = if y == b.y { b.x } else { bounds.size.width };
                if right > left {
                    selection.push(fill(
                        Bounds::from_corners(
                            origin + point(left, y),
                            origin + point(right, y + line_height),
                        ),
                        highlight,
                    ));
                }
                y += line_height;
            }
        }
        let cursor = (focused && content.marked.is_none())
            .then_some(cursor_at)
            .flatten()
            .map(|at| {
                fill(
                    Bounds::new(origin + at, size(px(2.), line_height)),
                    color(theme::ACCENT),
                )
            });

        self.input.update(cx, |input, cx| {
            input.lines = laid;
            input.origin = origin;
            input.bounds = Some(bounds);
            input.scroll = scroll;
            input.reveal = false;
            if input.visual_lines != rows {
                input.visual_lines = rows;
                cx.notify();
            }
        });
        Prepainted {
            selection,
            bullets,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepainted: &mut Prepainted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus.clone();
        let origin = self.input.read(cx).origin;
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
            for quad in prepainted.selection.drain(..) {
                window.paint_quad(quad);
            }
            self.input.update(cx, |input, cx| {
                // The placeholder starts after the caret instead of under it.
                let indent = if input.content.text.is_empty() {
                    px(4.)
                } else {
                    px(0.)
                };
                for laid in &input.lines {
                    let _ = laid.line.paint(
                        origin + point(indent + laid.left, laid.top),
                        laid.height,
                        gpui::TextAlign::Left,
                        Some(bounds),
                        window,
                        cx,
                    );
                }
            });
            for bullet in prepainted.bullets.drain(..) {
                window.paint_quad(bullet);
            }
            if let Some(cursor) = prepainted.cursor.take() {
                window.paint_quad(cursor);
            }
        });
    }
}
