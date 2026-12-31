//! Selecting and copying the text of the conversation. Every text of it is
//! painted through [`Painter`], which keeps where it is and marks what is
//! selected; the rules live in `titan_agent::selection`. Dragging selects,
//! a double click takes a word and a triple click a whole piece; Ctrl+C
//! copies, and on Linux the selection is also the primary one.

use std::collections::HashMap;
use std::ops::Range;

use gpui::{
    ClipboardItem, Context, Focusable, HighlightStyle, KeyDownEvent, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, StyledText, TextLayout, Window, combine_highlights, point, px,
};
use titan_agent::selection::{Piece, Selection, Span, Spot, copied, word_at};

use crate::theme;

use super::MainView;

/// How near the edge a drag scrolls, and how much each time.
const EDGE: f32 = 24.;
const STEP: f32 = 20.;

/// A painted piece and where it is (known once it is on screen).
pub(super) struct Laid {
    piece: Piece,
    layout: TextLayout,
}

/// What the conversation last painted, and what is selected in it.
#[derive(Default)]
pub(super) struct Selecting {
    pieces: Vec<Laid>,
    rows: HashMap<String, usize>,
    selection: Option<Selection>,
    dragging: bool,
}

impl Selecting {
    pub(super) fn clear(&mut self) {
        self.selection = None;
        self.dragging = false;
    }

    /// Starts a new painting, with the ids of its items in order.
    pub(super) fn painter(&mut self, ids: impl Iterator<Item = String>) -> Painter {
        self.rows = ids.enumerate().map(|(row, id)| (id, row)).collect();
        Painter {
            span: self.selection.as_ref().and_then(|s| s.span(&self.rows)),
            pieces: Vec::new(),
            item: String::new(),
            row: 0,
            part: 0,
            lead: String::new(),
            wrap: false,
        }
    }

    pub(super) fn painted(&mut self, painter: Painter) {
        self.pieces = painter.pieces;
    }

    fn copied(&self) -> Option<String> {
        let pieces: Vec<Piece> = self.pieces.iter().map(|l| l.piece.clone()).collect();
        copied(&pieces, self.selection.as_ref()?, &self.rows)
    }

    /// The piece at `position` and its nearest byte: above the first one,
    /// its start; between two, the start of the next; under all, the end.
    fn hit(&self, position: Point<Pixels>) -> Option<(&Piece, usize)> {
        for laid in &self.pieces {
            let bounds = laid.layout.bounds();
            if position.y < bounds.top() {
                return Some((&laid.piece, 0));
            }
            if position.y < bounds.bottom() {
                return Some((&laid.piece, nearest(&laid.layout, position)));
            }
        }
        self.pieces
            .last()
            .map(|laid| (&laid.piece, laid.piece.text.len()))
    }
}

/// The byte whose edge is nearest to `position`, which is at the height of
/// the text.
fn nearest(layout: &TextLayout, position: Point<Pixels>) -> usize {
    let line_height = layout.line_height();
    let local = position - layout.bounds().origin;
    let mut top = px(0.);
    let mut start = 0;
    for line in layout.line_layouts() {
        let height = line.size(line_height).height;
        if local.y < top + height {
            let inside = point(local.x.max(px(0.)), local.y - top);
            return start
                + match line.closest_index_for_position(inside, line_height) {
                    Ok(index) | Err(index) => index,
                };
        }
        top += height;
        start += line.len() + 1;
    }
    layout.len()
}

/// Paints the texts of the conversation in reading order.
pub(super) struct Painter {
    span: Option<Span>,
    pieces: Vec<Laid>,
    item: String,
    row: usize,
    part: usize,
    lead: String,
    /// The narrow window: nothing scrolls sideways (tables wrap).
    pub(super) wrap: bool,
}

impl Painter {
    /// The texts from here on are of the item `id`, the one in `row`.
    pub(super) fn item(&mut self, id: &str, row: usize) {
        self.item = id.to_string();
        self.row = row;
        self.part = 0;
        self.lead = if row > 0 { "\n".into() } else { String::new() };
    }

    /// The item being painted.
    pub(super) fn id(&self) -> &str {
        &self.item
    }

    /// An empty line before the next text.
    pub(super) fn blank(&mut self) {
        self.lead.push('\n');
    }

    /// A selectable text. `marker` is copied before it (`- `).
    pub(super) fn text(
        &mut self,
        marker: &str,
        text: String,
        highlights: Vec<(Range<usize>, HighlightStyle)>,
    ) -> StyledText {
        let selected = self
            .span
            .and_then(|span| span.of(self.row, self.part, &text))
            .filter(|range| !range.is_empty())
            .map(|range| {
                let style = HighlightStyle {
                    background_color: Some(theme::selection()),
                    ..HighlightStyle::default()
                };
                (range, style)
            });
        let styled = StyledText::new(text.clone())
            .with_highlights(combine_highlights(highlights, selected).collect::<Vec<_>>());
        let mut lead = std::mem::take(&mut self.lead);
        lead.push_str(marker);
        self.pieces.push(Laid {
            piece: Piece {
                item: self.item.clone(),
                part: self.part,
                lead,
                text,
            },
            layout: styled.layout().clone(),
        });
        self.part += 1;
        styled
    }
}

impl MainView {
    pub(super) fn select_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Ctrl+C reaches the conversation through its field.
        let field = self.chat_composer.read(cx).focus_handle(cx);
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let select = &mut chat.select;
        let Some((piece, byte)) = select.hit(event.position) else {
            return;
        };
        let spot = |byte: usize| Spot {
            item: piece.item.clone(),
            part: piece.part,
            byte,
        };
        let range = match event.click_count {
            2 => word_at(&piece.text, byte),
            n if n > 2 => 0..piece.text.len(),
            _ => byte..byte,
        };
        let anchor = match &select.selection {
            Some(old) if event.modifiers.shift => old.anchor.clone(),
            _ => spot(range.start),
        };
        select.selection = Some(Selection {
            anchor,
            head: spot(range.end),
        });
        // A word or a piece stays as it is until the next click.
        select.dragging = event.click_count < 2;
        field.focus(window, cx);
        // Otherwise the window's root takes the focus after this.
        window.prevent_default();
        cx.notify();
    }

    pub(super) fn select_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.as_mut().filter(|c| c.select.dragging) else {
            return;
        };
        if !event.dragging() {
            chat.select.dragging = false;
            return;
        }
        let Some((piece, byte)) = chat.select.hit(event.position) else {
            return;
        };
        let head = Spot {
            item: piece.item.clone(),
            part: piece.part,
            byte,
        };
        if let Some(selection) = chat.select.selection.as_mut() {
            selection.head = head;
        }
        // Near an edge, the conversation follows the pointer.
        let bounds = chat.scroll.bounds();
        let step = if event.position.y < bounds.top() + px(EDGE) {
            px(STEP)
        } else if event.position.y > bounds.bottom() - px(EDGE) {
            px(-STEP)
        } else {
            px(0.)
        };
        if step != px(0.) {
            let offset = chat.scroll.offset();
            let y = (offset.y + step).clamp(-chat.scroll.max_offset().y, px(0.));
            chat.scroll.set_offset(point(offset.x, y));
        }
        cx.notify();
    }

    pub(super) fn select_up(&mut self, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        chat.select.dragging = false;
        #[cfg(target_os = "linux")]
        if let Some(text) = chat.select.copied() {
            cx.write_to_primary(ClipboardItem::new_string(text));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = cx;
    }

    /// Ctrl+C with something selected in the conversation copies it, before
    /// the field sees the key.
    pub(super) fn select_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.key != "c" || !(key.modifiers.control || key.modifiers.platform) {
            return;
        }
        if let Some(text) = self.chat.as_ref().and_then(|c| c.select.copied()) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            cx.stop_propagation();
        }
    }
}
