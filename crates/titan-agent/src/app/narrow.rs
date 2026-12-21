//! The narrow layout (docs/Decisiones visuales/Ventana estrecha con pestañas
//! abajo y bandeja de peticiones.md): below `NARROW_BELOW` px the window
//! shows one view at a time with four tabs at the bottom, for the finger
//! and with nothing that needs a mouse. Where the window is, and where Esc
//! goes back to, is the pure model `titan_agent::narrow::NarrowNav`; this
//! module switches layouts live, routes Esc and paints the tab bar. Each
//! view lives in its own submodule: `sessions`, `conversation` (with the
//! detail), `editor`, `inbox`, `teams` and `new`. The wide window does not
//! change.

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, Focusable, FontWeight, Role, ScrollHandle,
    SharedString, Stateful, Subscription, Window, div, prelude::*, px,
};
use titan_agent::chat::Pick;
use titan_agent::composer::EnterMode;
use titan_agent::narrow::{
    Answered, Chip, EDITOR_ENTER, Layout, NARROW_CHAT_LINE, NARROW_CHAT_TEXT, NarrowNav, TOUCH_MIN,
    Tab, WideTarget, layout_for,
};

use crate::theme::{self, color, hairline};

use super::composer::{Composer, ComposerEvent, FONT_SIZE, LINE_HEIGHT};
use super::{MainView, Selection};

mod conversation;
mod editor;
mod inbox;
mod new;
mod sessions;
mod teams;

/// Height of the bar on top of each view.
const TOP_BAR: f32 = 52.;
/// Height of the tab bar.
const TAB_BAR: f32 = 64.;

/// What the editor writes: a message to the session, or the user's own
/// answer to a question («otra…») or the reason to reject a plan, from the
/// inbox.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(super) enum EditorFor {
    #[default]
    Message,
    Other {
        request: String,
        question: String,
    },
    Reject {
        request: String,
    },
}

impl EditorFor {
    /// The request it answers, if it answers one.
    pub(super) fn request(&self) -> Option<&str> {
        match self {
            EditorFor::Message => None,
            EditorFor::Other { request, .. } | EditorFor::Reject { request } => Some(request),
        }
    }
}

/// A question of a request of a session: (session, request, question).
pub(super) type InboxAt = (String, String, String);

/// The state of the narrow layout.
pub(super) struct NarrowUi {
    pub nav: NarrowNav,
    /// The layout of the last painting, to notice a change.
    pub layout: Layout,
    pub chip: Chip,
    /// The filter field of the sessions tab is shown.
    pub filter_open: bool,
    /// Answers given from the inbox, newest first.
    pub answered: Vec<Answered>,
    /// What is picked in each question of the inbox.
    pub choices: HashMap<InboxAt, Pick>,
    /// Requests of the inbox whose diff or plan is unfolded, as
    /// `session/request`.
    pub unfolded: HashSet<String>,
    pub editor_for: EditorFor,
    /// What was written for each answer of the inbox and not sent yet, by
    /// (session, what it writes): cancelling the editor keeps it.
    pub answer_drafts: HashMap<(String, EditorFor), String>,
    /// Answers of the inbox on their way, as (session, request).
    pub sending: HashSet<(String, String)>,
    /// Why the daemon refused the last answer of the inbox.
    pub inbox_error: Option<String>,
    /// The field of the editor when it writes an answer.
    pub answer: Entity<Composer>,
    /// The selection seen in the last painting: a session selected from
    /// elsewhere (a launch, the monitor) opens its conversation.
    pub seen: Option<String>,
    pub sessions_scroll: ScrollHandle,
    pub inbox_scroll: ScrollHandle,
    pub teams_scroll: ScrollHandle,
    /// Screenshots only (`TITAN_AGENT_DEMO_NARROW`): the tab (`inbox`,
    /// `teams`) or layer of the selected session (`detail`, `editor`)
    /// opened once the window is narrow.
    demo: Option<String>,
    /// An Escape that a field took: it goes one step back on the next
    /// frame (see `field_blurred`).
    pub escape_pending: bool,
    _answer_events: Subscription,
}

impl NarrowUi {
    pub(super) fn new(cx: &mut Context<MainView>) -> NarrowUi {
        let answer = cx.new(|cx| {
            let mut field = Composer::new("tu respuesta…", cx);
            field.size = (NARROW_CHAT_TEXT, NARROW_CHAT_LINE);
            field.enter = EDITOR_ENTER;
            field.fill = true;
            field
        });
        let events = cx.subscribe(&answer, |this, _, event: &ComposerEvent, cx| {
            match event {
                ComposerEvent::Submit => this.editor_send(cx),
                ComposerEvent::Blurred => this.field_blurred(cx),
                _ => {}
            }
            cx.notify();
        });
        NarrowUi {
            nav: NarrowNav::default(),
            layout: Layout::Wide,
            chip: Chip::All,
            filter_open: false,
            answered: Vec::new(),
            choices: HashMap::new(),
            unfolded: HashSet::new(),
            editor_for: EditorFor::Message,
            answer_drafts: HashMap::new(),
            sending: HashSet::new(),
            inbox_error: None,
            answer,
            seen: None,
            sessions_scroll: ScrollHandle::new(),
            inbox_scroll: ScrollHandle::new(),
            teams_scroll: ScrollHandle::new(),
            demo: std::env::var("TITAN_AGENT_DEMO_NARROW").ok(),
            escape_pending: false,
            _answer_events: events,
        }
    }
}

impl MainView {
    pub(super) fn is_narrow(&self) -> bool {
        self.narrow.layout == Layout::Narrow
    }

    fn selected_session(&self) -> Option<String> {
        match &self.selection {
            Selection::Session(key) => Some(key.clone()),
            _ => None,
        }
    }

    /// Before painting: the layout of this width, switched live when the
    /// window crossed the threshold, keeping the session and its draft.
    pub(super) fn settle_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let layout = layout_for(self.viewport_w);
        if layout != self.narrow.layout {
            self.narrow.layout = layout;
            let (size, enter, fill) = match layout {
                Layout::Narrow => ((NARROW_CHAT_TEXT, NARROW_CHAT_LINE), EDITOR_ENTER, true),
                Layout::Wide => ((FONT_SIZE, LINE_HEIGHT), EnterMode::Send, false),
            };
            self.new.brief.update(cx, |brief, cx| {
                brief.size = size;
                brief.enter = enter;
                brief.fill = fill;
                cx.notify();
            });
            match layout {
                Layout::Narrow => {
                    let session = self.selected_session();
                    let new = self.selection == Selection::New;
                    self.narrow.nav = NarrowNav::entering(session.as_deref(), new);
                    self.narrow.seen = session;
                    self.context_menu = None;
                }
                Layout::Wide => {
                    // Where to go is decided before the editor closes: it
                    // names the session it writes to.
                    let target = self.narrow.nav.wide();
                    self.close_editor(cx);
                    match target {
                        WideTarget::Session(key) => {
                            if self.selection != Selection::Session(key.clone()) {
                                self.select_session(key, Some(window), cx);
                            }
                        }
                        WideTarget::New => self.selection = Selection::New,
                        WideTarget::Keep => {}
                    }
                    self.focus_brief = self.selection == Selection::New;
                }
            }
        }
        if layout == Layout::Narrow {
            // The tab bar stays until the user touches the brief.
            self.focus_brief = false;
        }
        if layout == Layout::Narrow && std::mem::take(&mut self.narrow.escape_pending) {
            self.narrow_escape(window, cx);
        }
        if layout == Layout::Narrow {
            // A session selected from elsewhere opens its conversation.
            let session = self.selected_session();
            if session != self.narrow.seen {
                if let Some(key) = &session
                    && self.narrow.nav.session() != Some(key.as_str())
                {
                    self.narrow.nav.open_session(key);
                }
                self.narrow.seen = session;
            }
            self.demo_narrow(window, cx);
            // Only the editor writes to the session: the chat's field is
            // not painted elsewhere and must not keep the focus.
            if self.narrow.nav.editor.is_none() {
                let field = self.chat_composer.read(cx).focus_handle(cx);
                if field.is_focused(window) {
                    self.focus.focus(window, cx);
                }
            }
        }
    }

    /// Screenshots only: what `TITAN_AGENT_DEMO_NARROW` asks for, once
    /// it can be opened.
    fn demo_narrow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(demo) = self.narrow.demo.clone() else {
            return;
        };
        let session = self.narrow.nav.session().map(str::to_string);
        match (demo.as_str(), session) {
            ("inbox", _) => self.open_tab(Tab::Inbox, window, cx),
            ("teams", _) => self.open_tab(Tab::Teams, window, cx),
            ("detail", Some(_)) => {
                self.narrow.nav.open_detail();
            }
            ("editor", Some(key)) => self.open_editor(&key, window, cx),
            // The session is not there yet.
            ("detail" | "editor", None) => return,
            _ => {}
        }
        self.narrow.demo = None;
    }

    /// A field of the narrow window has the focus: the tab bar hides.
    fn field_focused(&self, window: &Window, cx: &Context<Self>) -> bool {
        let handles = [
            Some(self.new.brief.read(cx).focus_handle(cx)),
            Some(self.filter_focus.clone()),
            self.renames
                .field_of_editing()
                .map(|f| f.read(cx).focus_handle(cx)),
        ];
        handles.into_iter().flatten().any(|h| h.is_focused(window))
    }

    /// The whole narrow window.
    pub(super) fn narrow_body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.narrow.nav.editor.is_some() {
            return self.editor_view(window, cx);
        }
        let content: AnyElement = if self.selection == Selection::Settings {
            self.narrow_settings(cx).into_any_element()
        } else {
            match self.narrow.nav.screen.clone() {
                titan_agent::narrow::Screen::Conversation(key) => self
                    .narrow_conversation(&key, window, cx)
                    .into_any_element(),
                titan_agent::narrow::Screen::Detail(key) => {
                    self.narrow_detail(&key, window, cx).into_any_element()
                }
                titan_agent::narrow::Screen::Root => match self.narrow.nav.tab {
                    Tab::Sessions => self.sessions_tab(window, cx).into_any_element(),
                    Tab::Inbox => self.inbox_tab(cx).into_any_element(),
                    Tab::Teams => self.teams_tab(cx).into_any_element(),
                    Tab::New => self.new_tab(window, cx).into_any_element(),
                },
            }
        };
        let tabs = self
            .narrow
            .nav
            .tabs_visible(self.field_focused(window, cx))
            .then(|| self.tab_bar(cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .child(content),
            )
            .children(tabs)
    }

    /// `[*]` of the sessions bar: the settings, with `[<]` to go back.
    fn narrow_settings(&mut self, cx: &mut Context<Self>) -> Div {
        let back =
            back_button("settings-back").on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.selection = Selection::None;
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(Some(back), title("configuración"), Vec::new()))
            .child(
                div()
                    .id("narrow-settings")
                    .flex_grow_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(self.settings_view(cx)),
            )
    }

    fn tab_bar(&self, cx: &mut Context<Self>) -> Div {
        let needs = self.requests.len();
        let live = !self.teams.is_empty();
        let tab =
            |id: &'static str,
             which: Tab,
             marker: &'static str,
             marker_tone: Option<u32>,
             count: Option<usize>,
             name: &'static str,
             cx: &mut Context<Self>| {
                let active = self.narrow.nav.tab == which;
                let tone = if active { theme::ACCENT } else { theme::MUTE };
                let label = match count {
                    Some(n) => format!("{n} {name}"),
                    None => name.to_string(),
                };
                div()
                    .id(id)
                    .role(Role::Tab)
                    .aria_label(SharedString::from(label))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap(px(2.))
                    .h_full()
                    .border_t_2()
                    .border_color(if active {
                        color(theme::ACCENT)
                    } else {
                        gpui::rgba(0)
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_tab(which, window, cx);
                    }))
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(color(marker_tone.unwrap_or(tone)))
                            .child(marker),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(4.))
                            .text_size(px(12.))
                            .text_color(color(tone))
                            .whitespace_nowrap()
                            .children(count.map(|n| {
                                div().text_color(color(theme::WARNING)).child(n.to_string())
                            }))
                            .child(name),
                    )
            };
        div()
            .flex()
            .flex_none()
            .h(px(TAB_BAR))
            .border_t_1()
            .border_color(hairline())
            .bg(color(theme::CANVAS))
            .child(tab(
                "tab-sessions",
                Tab::Sessions,
                "[#]",
                None,
                None,
                "sesiones",
                cx,
            ))
            .child(tab(
                "tab-inbox",
                Tab::Inbox,
                "[?]",
                None,
                (needs > 0).then_some(needs),
                "te necesita",
                cx,
            ))
            .child(tab(
                "tab-teams",
                Tab::Teams,
                "[*]",
                live.then_some(theme::SUCCESS),
                None,
                "equipos",
                cx,
            ))
            .child(tab("tab-new", Tab::New, "[+]", None, None, "nueva", cx))
    }

    /// A tab of the bar: its own view, whatever was open there.
    pub(super) fn open_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let was_new = self.narrow.nav.tab == Tab::New;
        self.narrow.nav.open_tab(tab);
        if self.selection == Selection::Settings {
            self.selection = Selection::None;
        }
        if tab == Tab::New {
            self.open_new_narrow(None, cx);
        } else if was_new && self.selection == Selection::New {
            self.new.menu = None;
            self.selection = std::mem::replace(&mut self.before_draft, Selection::None);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// A session's conversation, over the current tab.
    pub(super) fn narrow_open_session(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.narrow.nav.open_session(key);
        self.narrow.seen = Some(key.to_string());
        if self.selection != Selection::Session(key.to_string()) {
            self.select_session(key.to_string(), Some(window), cx);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn menu_open(&self) -> bool {
        let chat_menu = self.chat.as_ref().is_some_and(|c| c.menu.is_some());
        self.new.menu.is_some()
            || self.task_menu
            || chat_menu
            || self.update.confirm
            || self.settings_menu.is_some()
    }

    /// Esc in the narrow window: one step back (`NarrowNav::escape`).
    pub(super) fn narrow_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_open() {
            self.new.menu = None;
            self.task_menu = false;
            self.settings_menu = None;
            self.update_cancel();
            if let Some(chat) = self.chat.as_mut() {
                chat.menu = None;
            }
            self.chat_composer.update(cx, |c, _| c.menu = false);
        } else if self.selection == Selection::Settings {
            self.selection = Selection::None;
        } else if self.narrow.nav.editor.is_some() {
            self.close_editor(cx);
        } else {
            self.narrow.nav.escape(false);
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// A field gave up the focus (Escape): the window keeps it. In the
    /// narrow window the same Escape also goes one step back
    /// (`narrow_escape` on the next frame): it closes the open menu, or
    /// the editor (its draft stays).
    pub(super) fn field_blurred(&mut self, cx: &mut Context<Self>) {
        self.blur_composer = true;
        if self.is_narrow() && (self.narrow.nav.editor.is_some() || self.menu_open()) {
            self.narrow.escape_pending = true;
        }
        cx.notify();
    }

    /// The chat's field back to the wide window's way. What was written
    /// for an answer stays for the next time.
    pub(super) fn close_editor(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.narrow.nav.editor.take()
            && self.narrow.editor_for != EditorFor::Message
        {
            let text = self.narrow.answer.read(cx).text().to_string();
            let key = (session, std::mem::take(&mut self.narrow.editor_for));
            if text.trim().is_empty() {
                self.narrow.answer_drafts.remove(&key);
            } else {
                self.narrow.answer_drafts.insert(key, text);
            }
        }
        self.narrow.editor_for = EditorFor::Message;
        self.chat_composer.update(cx, |c, cx| {
            c.size = (FONT_SIZE, LINE_HEIGHT);
            c.enter = EnterMode::Send;
            c.fill = false;
            cx.notify();
        });
    }
}

/// The bar on top of a view: `[<]` when it was opened from another, its
/// title and its buttons on the right.
pub(super) fn top_bar(
    back: Option<Stateful<Div>>,
    title: impl IntoElement,
    buttons: Vec<Stateful<Div>>,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .h(px(TOP_BAR))
        .px(px(4.))
        .border_b_1()
        .border_color(hairline())
        .children(back)
        .child(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .flex_grow_1()
                .min_w(px(0.))
                .px(px(8.))
                .child(title),
        )
        .children(buttons)
}

/// A view's title.
pub(super) fn title(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(16.))
        .font_weight(FontWeight::BOLD)
        .text_color(color(theme::INK))
        .whitespace_nowrap()
        .overflow_hidden()
        .text_ellipsis()
        .child(text.into())
}

/// A button of a bar: at least 44 × 44 px.
pub(super) fn touch(id: impl Into<SharedString>, label: &'static str, tone: u32) -> Stateful<Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(TOUCH_MIN))
        .h(px(TOUCH_MIN))
        .px(px(8.))
        .text_size(px(14.))
        .text_color(color(tone))
        .cursor_pointer()
        .child(label)
}

pub(super) fn back_button(id: &'static str) -> Stateful<Div> {
    touch(id, "[<]", theme::BODY)
}

/// A wide button of the narrow window, `h` px high.
pub(super) fn wide_button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    h: f32,
    primary: bool,
    tone: u32,
) -> Stateful<Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .role(Role::Button)
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(px(h))
        .px(px(12.))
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
        .text_size(px(14.))
        .text_color(color(tone))
        .cursor_pointer()
        .child(label.into())
}
