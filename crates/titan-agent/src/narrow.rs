//! The narrow layout of the window (docs/Decisiones visuales/Ventana
//! estrecha con pestañas abajo y bandeja de peticiones.md): below
//! [`NARROW_BELOW`] px the window shows one view at a time with four tabs at
//! the bottom. The window never knows it is on a phone: it only looks at its
//! width and at the input it gets.
//!
//! What the narrow views decide, without a window: which layout a width
//! gets, where Esc goes back to, the filter chips and rows of the sessions,
//! the requests inbox and the team cards. The views in `app/narrow/` paint
//! these.

use titan_agent_core::chat::{ChatAnswer, RequestKind};
use titan_agent_core::monitor::{Board, TaskId};
use titan_agent_core::protocol::{PendingRequest, TeamTask};
use titan_agent_core::session::{Session, SessionState};

use crate::composer::EnterMode;

// The four values still to be confirmed by the user, in one place.

/// Below this window width (logical px) the layout is narrow.
pub const NARROW_BELOW: f32 = 700.0;
/// Text size of the chat in the narrow layout.
pub const NARROW_CHAT_TEXT: f32 = 15.0;
/// Line height of the chat in the narrow layout.
pub const NARROW_CHAT_LINE: f32 = 22.0;
/// What Enter does in the narrow editor (the wide field keeps sending).
pub const EDITOR_ENTER: EnterMode = EnterMode::Newline;
/// Which teams the «equipos» tab shows.
pub const TEAMS_SCOPE: TeamsScope = TeamsScope::All;

/// The smallest touch target of the narrow layout.
pub const TOUCH_MIN: f32 = 44.0;
/// Answers kept at the end of the inbox.
pub const ANSWERED_KEPT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Wide,
    Narrow,
}

/// The layout of a window `width` px wide.
pub fn layout_for(_width: f32) -> Layout {
    todo!()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Sessions,
    Inbox,
    Teams,
    New,
}

/// What the narrow window shows under its tab bar.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Screen {
    /// The tab itself.
    #[default]
    Root,
    Conversation(String),
    Detail(String),
}

/// The step Esc went back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    Menu,
    Editor,
    Detail,
    Conversation,
    Nothing,
}

/// What the wide window shows when the window grows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WideTarget {
    Session(String),
    New,
    Keep,
}

/// Where the narrow window is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NarrowNav {
    pub tab: Tab,
    pub screen: Screen,
    /// Session whose editor is open over `screen`.
    pub editor: Option<String>,
}

impl NarrowNav {
    /// The window became narrow with this selection.
    pub fn entering(_selected_session: Option<&str>, _new_open: bool) -> NarrowNav {
        todo!()
    }

    pub fn open_tab(&mut self, _tab: Tab) {
        todo!()
    }

    pub fn open_session(&mut self, _key: &str) {
        todo!()
    }

    pub fn open_detail(&mut self) -> bool {
        todo!()
    }

    pub fn open_editor(&mut self, _key: &str) {
        todo!()
    }

    /// One step back.
    pub fn escape(&mut self, _menu_open: bool) -> Back {
        todo!()
    }

    pub fn session(&self) -> Option<&str> {
        todo!()
    }

    pub fn tabs_visible(&self, _field_focused: bool) -> bool {
        todo!()
    }

    /// What the wide window shows if the window grows now.
    pub fn wide(&self) -> WideTarget {
        todo!()
    }
}

/// A filter chip of the sessions tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chip {
    All,
    Working,
    NeedsYou,
    Waiting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChipCounts {
    pub all: usize,
    pub working: usize,
    pub needs_you: usize,
    pub waiting: usize,
}

pub fn chip_counts(_sessions: &[Session]) -> ChipCounts {
    todo!()
}

pub fn chip_keeps(_chip: Chip, _state: SessionState) -> bool {
    todo!()
}

/// The third line of a session's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Third {
    /// What it asks (in `warning`).
    Asks(String),
    Plain(String),
}

/// Lines 1 to 3 of a session's row, besides its marker and name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowLines {
    pub since: String,
    pub context: String,
    pub third: Third,
}

pub fn row_lines(
    _session: &Session,
    _sessions: &[Session],
    _requests: &[PendingRequest],
    _team_size: Option<usize>,
    _now_ms: i64,
) -> RowLines {
    todo!()
}

/// What a request asks, in one line.
pub fn request_summary(_kind: &RequestKind) -> String {
    todo!()
}

/// The requests of the inbox, oldest first.
pub fn inbox(_requests: &[PendingRequest]) -> Vec<PendingRequest> {
    todo!()
}

/// An answer, in a word or two.
pub fn answer_word(_answer: &ChatAnswer) -> String {
    todo!()
}

/// A request answered from the inbox, listed at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub session: String,
    /// Name of the session, as shown.
    pub name: String,
    /// `request_summary` of what it asked.
    pub summary: String,
    /// `answer_word` of the answer.
    pub answer: String,
    pub at_ms: i64,
}

pub fn remember_answer(_list: &mut Vec<Answered>, _item: Answered) {
    todo!()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamsScope {
    /// Every project.
    All,
    /// The project of the session shown.
    Project,
}

/// A card of the «equipos» tab: one open team task.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamCard {
    pub id: TaskId,
    pub project_root: String,
    pub project: String,
    pub director: Option<String>,
    pub director_name: Option<String>,
    pub board: Board,
}

pub fn team_cards(
    _teams: &[TeamTask],
    _sessions: &[Session],
    _scope: TeamsScope,
    _project: Option<&str>,
    _now_ms: i64,
) -> Vec<TeamCard> {
    todo!()
}

/// Who talks to whom now, in a card's «ahora» strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowLine {
    pub from: String,
    pub to: String,
    pub text: String,
    pub live: bool,
}

pub fn now_line(_board: &Board, _now_ms: i64) -> Option<NowLine> {
    todo!()
}
