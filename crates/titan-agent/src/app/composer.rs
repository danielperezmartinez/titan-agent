//! The common text field of the conversation view (docs/Decisiones
//! visuales/Conversación de sesión y campo de texto común.md): a small
//! multi-line text editor. What each editing key does, its height and the
//! drafts live in the pure model `titan_agent::composer`; this component
//! paints it and routes the keys.
//!
//! GPUI ships no text field (ADR-0003), so this follows its `input.rs`
//! example: the platform input handler delivers typed text and IME
//! composition, key presses handle editing and movement, and a custom element
//! ([`paint`]) shapes the text with wrapping and gives its markdown a look.
//! The text is only ever what the user typed (ADR-0016): nothing here
//! completes or rewrites it.

use titan_agent::composer::{
    ComposerText, EditKey, Effect, EnterMode, MAX_ROWS, MIN_ROWS, edit_key, edit_key_in,
    normalize_paste, rows_shown,
};
use titan_agent::undo::History;

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, Context, CursorStyle, EntityInputHandler,
    EventEmitter, ExternalPaths, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent, SharedString, UTF16Selection, Window,
    point, prelude::*, px, size,
};

use crate::theme::{self, color, hairline};

use super::images::{ATTACHED_ROW, Attached, Source, attached_row};

mod paint;

use paint::{ComposerElement, LaidLine, Metrics};

pub const FONT_SIZE: f32 = 13.;
pub const LINE_HEIGHT: f32 = 19.;

/// Events for the view that owns the field.
pub enum ComposerEvent {
    Changed,
    /// Enter with some text: the user asks to launch (or send) it.
    Submit,
    /// Escape without a selection: the field gives up the focus.
    Blurred,
    /// A key for the menu of the field, while it is open.
    MenuKey(MenuKey),
    /// The user pasted or dropped images.
    Attach(Vec<Source>),
}

/// The keys the open menu takes from the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKey {
    Up,
    Down,
    /// Tab or Enter.
    Accept,
    /// Escape.
    Close,
}

pub struct Composer {
    focus: FocusHandle,
    pub content: ComposerText,
    /// The text as of the last change or move, and the steps before it.
    settled: ComposerText,
    history: History,
    /// One line only (a name): Enter accepts it and Escape leaves it.
    single: bool,
    /// A field of one line whose text wraps (and grows) instead of
    /// scrolling sideways: a long answer is read whole.
    wrap: bool,
    placeholder: SharedString,
    lines: Vec<LaidLine>,
    /// Content origin on screen (bounds origin minus the scroll).
    origin: Point<Pixels>,
    bounds: Option<Bounds<Pixels>>,
    visual_lines: usize,
    scroll: Pixels,
    selecting: bool,
    /// Wanted x while moving up and down.
    goal_x: Option<Pixels>,
    /// Scroll to the cursor on the next paint (after an edit or a move,
    /// not after the wheel).
    reveal: bool,
    /// The last text sent from this field, for ↑ on an empty field.
    pub last_sent: Option<String>,
    /// A menu is open over the field: ↑, ↓, Tab, Enter and Esc go to it.
    pub menu: bool,
    /// Images that go with the text.
    pub(super) attached: Vec<Attached>,
    /// Text size and line height (the narrow window's are bigger).
    pub size: (f32, f32),
    /// What Enter does (the narrow editor breaks the line).
    pub enter: EnterMode,
    /// The field takes the whole height of its parent (the narrow editor)
    /// instead of growing with its text.
    pub fill: bool,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    pub fn new(placeholder: &str, cx: &mut Context<Self>) -> Composer {
        Composer {
            focus: cx.focus_handle(),
            content: ComposerText::default(),
            settled: ComposerText::default(),
            history: History::default(),
            single: false,
            wrap: false,
            placeholder: placeholder.to_string().into(),
            lines: Vec::new(),
            origin: Point::default(),
            bounds: None,
            visual_lines: MIN_ROWS,
            scroll: px(0.),
            selecting: false,
            goal_x: None,
            reveal: true,
            last_sent: None,
            menu: false,
            attached: Vec::new(),
            size: (FONT_SIZE, LINE_HEIGHT),
            enter: EnterMode::Send,
            fill: false,
        }
    }

    fn metrics(&self) -> Metrics {
        Metrics {
            font: px(self.size.0),
            line: px(self.size.1),
        }
    }

    /// A field of one line with `text` selected, to write over it.
    pub fn single_line(text: &str, cx: &mut Context<Self>) -> Composer {
        let mut field = Composer::new("", cx);
        field.single = true;
        field.set_text(text);
        field.content.select_all();
        field.settled = field.content.clone();
        field
    }

    /// An empty field of one line whose text wraps, with `placeholder`.
    pub fn wrapping_line(placeholder: &str, cx: &mut Context<Self>) -> Composer {
        let mut field = Composer::single_line("", cx);
        field.wrap = true;
        field.visual_lines = 1;
        field.set_placeholder(placeholder);
        field
    }

    /// Another text from outside (a draft, another session): there is
    /// nothing to undo in it.
    pub fn set_text(&mut self, text: &str) {
        self.content = ComposerText::default();
        self.content.replace(None, text);
        self.settled = self.content.clone();
        self.history = History::default();
        self.scroll = px(0.);
        self.reveal = true;
    }

    /// Puts `text` in place of `range`, as one step to undo.
    pub fn insert(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        self.content.replace(Some(range), text);
        self.record();
        cx.emit(ComposerEvent::Changed);
        cx.notify();
    }

    fn record(&mut self) {
        self.history.edited(&self.settled, &self.content);
        self.settled = self.content.clone();
        self.reveal = true;
    }

    /// The help shown while the field is empty.
    pub fn set_placeholder(&mut self, text: &str) {
        if self.placeholder.as_ref() != text {
            self.placeholder = text.to_string().into();
        }
    }

    pub fn text(&self) -> &str {
        &self.content.text
    }

    /// The attached images are others.
    pub(super) fn attached_changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(ComposerEvent::Changed);
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("");
        cx.emit(ComposerEvent::Changed);
        cx.notify();
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.record();
        window.notify_text_input_changed(&self.focus);
        cx.emit(ComposerEvent::Changed);
        cx.notify();
    }

    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal = true;
        self.history.moved();
        self.settled = self.content.clone();
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let plain = !keystroke.modifiers.shift
            && !keystroke.modifiers.control
            && !keystroke.modifiers.alt
            && !keystroke.modifiers.platform;
        if self.menu && plain {
            let key = match keystroke.key.as_str() {
                "up" => Some(MenuKey::Up),
                "down" => Some(MenuKey::Down),
                "tab" | "enter" => Some(MenuKey::Accept),
                "escape" => Some(MenuKey::Close),
                _ => None,
            };
            if let Some(key) = key {
                cx.emit(ComposerEvent::MenuKey(key));
                cx.stop_propagation();
                return;
            }
        }
        if self.single {
            let left = match edit_key(keystroke) {
                Some(EditKey::Enter | EditKey::ShiftEnter) => Some(ComposerEvent::Submit),
                Some(EditKey::Escape) => Some(ComposerEvent::Blurred),
                // No tabs in it, and no focus to pass on.
                Some(EditKey::Tab | EditKey::ShiftTab) => {
                    cx.stop_propagation();
                    return;
                }
                Some(EditKey::Up) | None => return self.unhandled(event, window, cx),
            };
            if let Some(left) = left {
                cx.emit(left);
            }
            cx.stop_propagation();
            return;
        }
        // Only images: Ctrl+Enter sends them where Enter breaks the line.
        if self.enter == EnterMode::Newline
            && !self.attached.is_empty()
            && self.content.text.trim().is_empty()
            && self.content.marked.is_none()
            && edit_key_in(keystroke, self.enter) == Some(EditKey::Enter)
        {
            cx.emit(ComposerEvent::Submit);
            cx.stop_propagation();
            return;
        }
        // Without text, the keys of a message act on its images.
        if plain && !self.attached.is_empty() && self.content.text.trim().is_empty() {
            match keystroke.key.as_str() {
                "enter" if self.content.marked.is_none() && self.enter == EnterMode::Send => {
                    cx.emit(ComposerEvent::Submit);
                    cx.stop_propagation();
                    return;
                }
                "backspace" if self.content.text.is_empty() => {
                    self.attached.pop();
                    self.attached_changed(cx);
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
        }
        if let Some(key) = edit_key_in(keystroke, self.enter) {
            match self.content.press(key, self.last_sent.as_deref()) {
                Effect::Nothing => {}
                Effect::Edited => {
                    self.goal_x = None;
                    self.changed(window, cx);
                }
                Effect::Submit(_) => cx.emit(ComposerEvent::Submit),
                // The owner takes the focus; Escape again closes its view.
                Effect::Blur => cx.emit(ComposerEvent::Blurred),
                Effect::Unhandled => return self.unhandled(event, window, cx),
            }
            cx.stop_propagation();
            return;
        }
        self.unhandled(event, window, cx);
    }

    /// The keys the model leaves to the view: movement, deletion and the
    /// clipboard.
    fn unhandled(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let m = keystroke.modifiers;
        let ctrl = m.control || m.platform;
        let shift = m.shift;
        let text = &mut self.content;
        let cursor = text.cursor();
        let mut keep_goal = false;
        match keystroke.key.as_str() {
            "backspace" | "delete" => {
                let forward = keystroke.key == "delete";
                if !forward && !ctrl && !self.single && text.leave_item() {
                    self.changed(window, cx);
                    self.goal_x = None;
                    cx.stop_propagation();
                    return;
                }
                if ctrl && text.selection.is_empty() {
                    let other = if forward {
                        text.next_word(cursor)
                    } else {
                        text.previous_word(cursor)
                    };
                    text.selection = cursor.min(other)..cursor.max(other);
                }
                text.delete(forward);
                self.changed(window, cx);
            }
            "left" => {
                let to = if ctrl {
                    text.previous_word(cursor)
                } else if !shift && !text.selection.is_empty() {
                    text.selection.start
                } else {
                    text.previous_boundary(cursor)
                };
                text.go(to, shift);
                self.moved(window, cx);
            }
            "right" => {
                let to = if ctrl {
                    text.next_word(cursor)
                } else if !shift && !text.selection.is_empty() {
                    text.selection.end
                } else {
                    text.next_boundary(cursor)
                };
                text.go(to, shift);
                self.moved(window, cx);
            }
            "up" | "down" => {
                let down = keystroke.key == "down";
                if let Some(to) = self.vertical(down) {
                    self.content.go(to, shift);
                }
                keep_goal = true;
                self.moved(window, cx);
            }
            "home" => {
                let to = if ctrl { 0 } else { text.line_start(cursor) };
                text.go(to, shift);
                self.moved(window, cx);
            }
            "end" => {
                let to = if ctrl {
                    text.text.len()
                } else {
                    text.line_end(cursor)
                };
                text.go(to, shift);
                self.moved(window, cx);
            }
            "z" | "y" if ctrl => {
                let redo = shift || keystroke.key == "y";
                let step = if redo {
                    self.history.redo(&self.content)
                } else {
                    self.history.undo(&self.content)
                };
                if let Some(step) = step {
                    self.content = step;
                    // Not a step of its own.
                    self.settled = self.content.clone();
                    self.changed(window, cx);
                }
            }
            "b" | "i" | "e" if ctrl && !shift && !self.single => {
                text.toggle_mark(match keystroke.key.as_str() {
                    "b" => "**",
                    "i" => "*",
                    _ => "`",
                });
                self.changed(window, cx);
            }
            "a" if ctrl => {
                text.select_all();
                self.moved(window, cx);
            }
            "c" | "x" if ctrl => {
                if !text.selection.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        text.selected_text().to_string(),
                    ));
                    if keystroke.key == "x" {
                        text.replace(None, "");
                        self.changed(window, cx);
                    }
                }
            }
            "v" if ctrl => {
                let item = cx.read_from_clipboard();
                let images = item.as_ref().map(pasted_images).unwrap_or_default();
                if !images.is_empty() {
                    // A field of one line has no room for them.
                    if !self.single {
                        cx.emit(ComposerEvent::Attach(images));
                    }
                } else if let Some(paste) = item.and_then(|item| item.text()) {
                    let mut paste = normalize_paste(&paste);
                    if self.single {
                        paste = paste.replace('\n', " ");
                    }
                    text.replace(None, &paste);
                    self.changed(window, cx);
                }
            }
            // Plain text goes through the platform input handler.
            _ => return,
        }
        if !keep_goal {
            self.goal_x = None;
        }
        cx.stop_propagation();
    }

    /// Offset one visual line above or below the cursor, keeping its x.
    fn vertical(&mut self, down: bool) -> Option<usize> {
        let line_height = px(self.size.1);
        let position = self.position_for_offset(self.content.cursor())?;
        let x = *self.goal_x.get_or_insert(position.x);
        let y = if down {
            position.y + line_height * 1.5
        } else {
            position.y - line_height * 0.5
        };
        if y < px(0.) {
            return Some(0);
        }
        let total = line_height * self.visual_lines as f32;
        if y >= total {
            return Some(self.content.text.len());
        }
        Some(self.offset_for_content_point(point(x, y)))
    }

    /// Top-left of the char at `offset`, in content coordinates.
    fn position_for_offset(&self, offset: usize) -> Option<Point<Pixels>> {
        paint::position(&self.lines, offset)
    }

    fn offset_for_content_point(&self, p: Point<Pixels>) -> usize {
        paint::offset_at(&self.lines, p).min(self.content.text.len())
    }

    fn offset_for_mouse(&self, position: Point<Pixels>) -> usize {
        self.offset_for_content_point(position - self.origin)
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        // A word or a line stays as it is until the next click.
        self.selecting = event.click_count < 2;
        let offset = self.offset_for_mouse(event.position);
        if event.click_count > 2 && !event.modifiers.shift {
            // The whole line.
            self.content.selection = self.content.line_start(offset)..self.content.line_end(offset);
            self.content.reversed = false;
        } else if event.click_count == 2 && !event.modifiers.shift {
            let start = self
                .content
                .previous_word(self.content.next_boundary(offset));
            let end = self.content.next_word(start);
            self.content.selection = start..end;
            self.content.reversed = false;
        } else {
            self.content.go(offset, event.modifiers.shift);
        }
        self.goal_x = None;
        self.moved(window, cx);
    }

    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            let offset = self.offset_for_mouse(event.position);
            self.content.select_to(offset);
            self.moved(window, cx);
        }
    }

    fn scroll_wheel(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(self.size.1)).y;
        self.scroll = (self.scroll - delta).clamp(px(0.), self.max_scroll());
        cx.stop_propagation();
        cx.notify();
    }

    fn rows(&self) -> usize {
        if self.single && self.wrap {
            self.visual_lines.clamp(1, MAX_ROWS)
        } else if self.single {
            1
        } else {
            rows_shown(self.visual_lines)
        }
    }

    fn max_scroll(&self) -> Pixels {
        let all = px(self.size.1) * self.visual_lines as f32;
        if self.fill {
            let shown = self.bounds.map_or(all, |b| b.size.height);
            return (all - shown).max(px(0.));
        }
        let shown = self.rows();
        px(self.size.1) * self.visual_lines.saturating_sub(shown) as f32
    }
}

/// The images of the clipboard: copied as such, or as files.
fn pasted_images(item: &ClipboardItem) -> Vec<Source> {
    item.entries()
        .iter()
        .flat_map(|entry| match entry {
            ClipboardEntry::Image(image) => vec![Source::Bytes(image.bytes.clone())],
            ClipboardEntry::ExternalPaths(paths) => image_files(paths),
            ClipboardEntry::String(_) => Vec::new(),
        })
        .collect()
}

/// The files that are images, by their extension.
fn image_files(paths: &ExternalPaths) -> Vec<Source> {
    let image = |path: &&std::path::PathBuf| {
        path.extension().is_some_and(|extension| {
            ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
    };
    paths
        .paths()
        .iter()
        .filter(image)
        .map(|path| Source::File(path.clone()))
        .collect()
}

impl EntityInputHandler for Composer {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.content.range_from_utf16(&range_utf16);
        actual_range.replace(self.content.range_to_utf16(&range));
        Some(self.content.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.content.range_to_utf16(&self.content.selection),
            reversed: self.content.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.content
            .marked
            .as_ref()
            .map(|range| self.content.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.content.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16.map(|r| self.content.range_from_utf16(&r));
        self.content.replace(range, new_text);
        self.goal_x = None;
        self.changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|r| self.content.range_from_utf16(&r))
            .or(self.content.marked.clone())
            .unwrap_or(self.content.selection.clone());
        self.content.text.replace_range(range.clone(), new_text);
        self.content.marked =
            (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        let start16 = self.content.offset_to_utf16(range.start);
        let len16 = new_text.encode_utf16().count();
        self.content.selection = match new_selected_range_utf16 {
            Some(sel) => self
                .content
                .range_from_utf16(&(start16 + sel.start.min(len16)..start16 + sel.end.min(len16))),
            None => range.start + new_text.len()..range.start + new_text.len(),
        };
        self.content.reversed = false;
        self.changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.content.range_from_utf16(&range_utf16);
        let start = self.position_for_offset(range.start)?;
        Some(Bounds::new(
            self.origin + start,
            size(px(2.), px(self.size.1)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let offset = self.offset_for_mouse(p);
        Some(self.content.offset_to_utf16(offset))
    }
}

impl Focusable for Composer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.rows();
        // Padding and border, above and below.
        let (pad_x, pad_y) = if self.single { (6., 3.) } else { (12., 10.) };
        let focused = self.focus.is_focused(window);
        let images = (!self.attached.is_empty()).then(|| attached_row(&self.attached, cx));
        let row = if images.is_some() { ATTACHED_ROW } else { 0. };
        gpui::div()
            .id("composer")
            .key_context("Composer")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_scroll(cx.listener(Self::scroll_wheel))
            .px(px(pad_x))
            .py(px(pad_y))
            .w_full()
            .map(|d| {
                if self.fill {
                    d.h_full()
                        .min_h(px(self.size.1 * 2. + row + 2. * pad_y + 2.))
                } else {
                    d.h(px(self.size.1 * shown as f32 + row + 2. * pad_y + 2.))
                }
            })
            .border_1()
            .border_color(if focused {
                color(theme::ACCENT)
            } else {
                hairline()
            })
            .rounded(px(4.))
            .bg(color(theme::SURFACE))
            .text_size(px(self.size.0))
            .line_height(px(self.size.1))
            .when(!self.single, |d| {
                d.drag_over::<ExternalPaths>(|d, _, _, _| d.border_color(color(theme::ACCENT)))
                    .on_drop(cx.listener(|_, paths: &ExternalPaths, _, cx| {
                        let images = image_files(paths);
                        if !images.is_empty() {
                            cx.emit(ComposerEvent::Attach(images));
                        }
                    }))
            })
            .children(images)
            .child(ComposerElement { input: cx.entity() })
    }
}
