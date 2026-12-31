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
use titan_agent_core::monitor::{
    Board, MESSAGE_LIVE_MS, TaskId, board, director_of, run_of, team_project,
};
use titan_agent_core::protocol::{PendingRequest, TeamTask};
use titan_agent_core::session::{Session, SessionState};
use titan_agent_core::time::ago;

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
pub fn layout_for(width: f32) -> Layout {
    if width < NARROW_BELOW {
        Layout::Narrow
    } else {
        Layout::Wide
    }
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
    pub fn entering(selected_session: Option<&str>, new_open: bool) -> NarrowNav {
        match selected_session {
            Some(key) => NarrowNav {
                tab: Tab::Sessions,
                screen: Screen::Conversation(key.to_string()),
                editor: None,
            },
            None if new_open => NarrowNav {
                tab: Tab::New,
                ..NarrowNav::default()
            },
            None => NarrowNav::default(),
        }
    }

    /// A tab of the bar: its own view, whatever was open.
    pub fn open_tab(&mut self, tab: Tab) {
        *self = NarrowNav {
            tab,
            ..NarrowNav::default()
        };
    }

    /// A session's conversation, over the current tab.
    pub fn open_session(&mut self, key: &str) {
        self.screen = Screen::Conversation(key.to_string());
        self.editor = None;
    }

    /// The detail of the conversation shown, if one is.
    pub fn open_detail(&mut self) -> bool {
        match &self.screen {
            Screen::Conversation(key) => {
                self.screen = Screen::Detail(key.clone());
                true
            }
            _ => false,
        }
    }

    /// The editor of `key`, over what is shown.
    pub fn open_editor(&mut self, key: &str) {
        self.editor = Some(key.to_string());
    }

    /// One step back.
    pub fn escape(&mut self, menu_open: bool) -> Back {
        if menu_open {
            return Back::Menu;
        }
        if self.editor.take().is_some() {
            return Back::Editor;
        }
        match std::mem::take(&mut self.screen) {
            Screen::Detail(key) => {
                self.screen = Screen::Conversation(key);
                Back::Detail
            }
            Screen::Conversation(_) => Back::Conversation,
            Screen::Root => Back::Nothing,
        }
    }

    /// The session of the conversation or detail shown.
    pub fn session(&self) -> Option<&str> {
        match &self.screen {
            Screen::Conversation(key) | Screen::Detail(key) => Some(key),
            Screen::Root => None,
        }
    }

    /// The tab bar hides in the editor and while a field has the focus.
    pub fn tabs_visible(&self, field_focused: bool) -> bool {
        self.editor.is_none() && !field_focused
    }

    /// What the wide window shows if the window grows now.
    pub fn wide(&self) -> WideTarget {
        if let Some(key) = self.session().or(self.editor.as_deref()) {
            WideTarget::Session(key.to_string())
        } else if self.tab == Tab::New {
            WideTarget::New
        } else {
            WideTarget::Keep
        }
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

pub fn chip_counts(sessions: &[Session]) -> ChipCounts {
    let mut counts = ChipCounts {
        all: sessions.len(),
        ..ChipCounts::default()
    };
    for session in sessions {
        match session.state {
            SessionState::Working => counts.working += 1,
            SessionState::NeedsYou => counts.needs_you += 1,
            SessionState::Waiting => counts.waiting += 1,
            SessionState::Finished { .. } => {}
        }
    }
    counts
}

/// Whether a session in `state` is listed under `chip`.
pub fn chip_keeps(chip: Chip, state: SessionState) -> bool {
    match chip {
        Chip::All => true,
        Chip::Working => state == SessionState::Working,
        Chip::NeedsYou => state == SessionState::NeedsYou,
        Chip::Waiting => state == SessionState::Waiting,
    }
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
    session: &Session,
    sessions: &[Session],
    requests: &[PendingRequest],
    team_size: Option<usize>,
    now_ms: i64,
) -> RowLines {
    let since = session
        .state_since_ms
        .or(session.started_at_ms)
        .map(|t| ago(t, now_ms))
        .unwrap_or_default();
    let parent = session
        .parent
        .as_ref()
        .and_then(|p| sessions.iter().find(|s| &s.key == p));
    let context = match (session.state, team_size, parent) {
        (SessionState::Finished { failed: false }, _, _) => "terminada".to_string(),
        (SessionState::Finished { failed: true }, _, _) => "falló".to_string(),
        (_, Some(n), _) => format!("equipo de {n}"),
        (_, None, Some(parent)) => format!("de {}", parent.name),
        _ => session.model.clone().unwrap_or_default(),
    };
    let asked = requests
        .iter()
        .filter(|r| r.session == session.key)
        .min_by_key(|r| r.since_ms);
    let third = match asked {
        Some(request) => Third::Asks(request_summary(&request.request.kind)),
        None if session.state == SessionState::NeedsYou => Third::Asks("te necesita".into()),
        None => {
            let folder = last_part(&session.cwd).to_string();
            Third::Plain(match &session.facts.branch {
                Some(branch) => format!("{folder} · {branch}"),
                None => folder,
            })
        }
    };
    RowLines {
        since,
        context,
        third,
    }
}

/// The last component of a path, whatever its separator.
fn last_part(path: &str) -> &str {
    let trimmed = path.trim_end_matches(['/', '\\']);
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .filter(|part| !part.is_empty())
        .unwrap_or(trimmed)
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// What a request asks, in one line.
pub fn request_summary(kind: &RequestKind) -> String {
    match kind {
        RequestKind::Command { command, .. } => format!("$ {}", first_line(command)),
        RequestKind::Files { paths, .. } => match paths.as_slice() {
            [one] => format!("editar {}", last_part(one)),
            many => format!("editar {} ficheros", many.len()),
        },
        RequestKind::Question { questions } => questions
            .first()
            .map(|q| first_line(&q.question).to_string())
            .unwrap_or_else(|| "pregunta".into()),
        RequestKind::Elicitation { server, message } => {
            format!("{server}: {}", first_line(message))
        }
        RequestKind::Plan { .. } => "aprobar un plan".into(),
    }
}

/// The requests of the inbox, oldest first.
pub fn inbox(requests: &[PendingRequest]) -> Vec<PendingRequest> {
    let mut sorted = requests.to_vec();
    sorted.sort_by(|a, b| {
        (a.since_ms, &a.session, &a.request.id).cmp(&(b.since_ms, &b.session, &b.request.id))
    });
    sorted
}

/// An answer, in a word or two.
pub fn answer_word(answer: &ChatAnswer) -> String {
    match answer {
        ChatAnswer::Allow { session: false } => "permitido".into(),
        ChatAnswer::Allow { session: true } => "permitido en esta sesión".into(),
        ChatAnswer::Deny => "denegado".into(),
        ChatAnswer::Cancel => "cancelado".into(),
        ChatAnswer::Answers { answers } => {
            let values: Vec<&str> = answers.values().map(String::as_str).collect();
            format!("respondido: {}", values.join(", "))
        }
        ChatAnswer::Reject { .. } => "rechazado".into(),
        ChatAnswer::Terminal => "al terminal".into(),
    }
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

/// The newest answer first, and [`ANSWERED_KEPT`] at most.
pub fn remember_answer(list: &mut Vec<Answered>, item: Answered) {
    list.insert(0, item);
    list.truncate(ANSWERED_KEPT);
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
    teams: &[TeamTask],
    sessions: &[Session],
    scope: TeamsScope,
    project: Option<&str>,
    now_ms: i64,
) -> Vec<TeamCard> {
    let mut open: Vec<_> = teams
        .iter()
        .filter(|task| match scope {
            TeamsScope::All => true,
            TeamsScope::Project => project == Some(task.project_root.as_str()),
        })
        .filter_map(|task| run_of(task).map(|run| (task, run)))
        .filter(|(_, run)| !run.closed)
        .collect();
    open.sort_by_key(|(_, run)| std::cmp::Reverse(run.last_ts_ms));
    open.into_iter()
        .map(|(task, run)| {
            let director = director_of(task, &run, sessions);
            TeamCard {
                id: TaskId::of(task),
                project_root: task.project_root.clone(),
                project: team_project(task),
                director: director.map(|s| s.key.clone()),
                director_name: director.map(|s| s.name.clone()),
                board: board(task, &run, sessions, now_ms),
            }
        })
        .collect()
}

/// Who talks to whom now, in a card's «ahora» strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowLine {
    pub from: String,
    pub to: String,
    pub text: String,
    pub live: bool,
}

pub fn now_line(board: &Board, now_ms: i64) -> Option<NowLine> {
    let last = board.messages.iter().max_by_key(|m| m.at_ms)?;
    Some(NowLine {
        from: last.from.clone(),
        to: last.to.clone(),
        text: last.text.clone(),
        live: now_ms - last.at_ms <= MESSAGE_LIVE_MS,
    })
}

/// Where a button of the narrow editor writes `insert` in `text` with
/// this selection (byte offsets): over the selection, or with
/// `line_start` at the start of the cursor's line (`- lista`). `None` when
/// that line already starts with it.
pub fn tool_insert(
    text: &str,
    selection: std::ops::Range<usize>,
    insert: &str,
    line_start: bool,
) -> Option<std::ops::Range<usize>> {
    if !line_start {
        return Some(selection);
    }
    let cursor = selection.end.min(text.len());
    let at = text[..cursor].rfind('\n').map_or(0, |i| i + 1);
    (!text[at..].starts_with(insert)).then_some(at..at)
}
