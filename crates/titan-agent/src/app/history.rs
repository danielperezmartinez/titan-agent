//! The sessions of a project's summary (docs/Decisiones visuales/Historial
//! en el resumen del proyecto.md, ADR-0025): a search field, the active
//! ones and, after the ANTERIORES separator, the stopped, finished and
//! archived ones. The daemon gives the past ones on request; they are asked
//! for again every [`REFRESH_MS`] and whenever the active ones change.
//!
//! A project may have hundreds of past sessions: they are filtered and made
//! searchable once per project and answer ([`Shown`]), not on every frame,
//! and only the first [`PAGE`] are drawn until «mostrar más» asks for more.

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{
    ClickEvent, Context, Div, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Point, SharedString, Stateful, Window, div, prelude::*, px,
};
use titan_agent::conversation::crumb_name;
use titan_agent_core::history::{
    PastSession, PastState, project_history, search_fields, search_matches, search_text,
    text_matches,
};
use titan_agent_core::protocol::{HistoryResult, Request};
use titan_agent_core::session::{AgentCli, Session};
use titan_agent_core::time::{ago, day_label};

use crate::theme::{self, color, hairline};

use super::context_menu::ContextAction;
use super::widgets::{agent_pill, caret, state_mark};
use super::{MainView, Pending, Selection};

/// How old the history may get while the window is open.
const REFRESH_MS: i64 = 30_000;

/// How many past sessions are drawn at first, and how many more each
/// «mostrar más» adds.
const PAGE: usize = 25;

/// The past sessions of the project in the summary, ready to draw and
/// search, and what they were worked out from.
struct Shown {
    root: String,
    version: u64,
    archived: usize,
    live: usize,
    rows: Vec<PastRow>,
}

struct PastRow {
    past: PastSession,
    /// Its fields, state and day, as the search looks at them.
    text: String,
    /// Its worktree is gone.
    gone: bool,
}

/// The history as the window knows it, and its search field.
pub(super) struct HistoryUi {
    list: Vec<PastSession>,
    /// When the last answer came, and whether a request is out.
    at_ms: Option<i64>,
    asking: bool,
    /// The active sessions when it was last asked for.
    live: Vec<String>,
    query: String,
    focus: FocusHandle,
    /// Local time, in seconds east of UTC.
    offset_s: i64,
    /// Goes up whenever `list` changes, so that `shown` is worked out again.
    version: u64,
    shown: RefCell<Option<Shown>>,
    /// The project whose summary shows more than [`PAGE`], and how many.
    more: Option<(String, usize)>,
}

impl HistoryUi {
    pub(super) fn new(cx: &mut Context<MainView>) -> HistoryUi {
        HistoryUi {
            list: Vec::new(),
            at_ms: None,
            asking: false,
            live: Vec::new(),
            query: String::new(),
            focus: cx.focus_handle(),
            offset_s: local_offset(),
            version: 0,
            shown: RefCell::new(None),
            more: None,
        }
    }

    fn changed(&mut self) {
        self.version += 1;
    }

    /// How many past sessions of `root` are drawn.
    fn limit(&self, root: &str) -> usize {
        match &self.more {
            Some((more, limit)) if more == root => *limit,
            _ => PAGE,
        }
    }

    /// The connection was lost: whatever was asked never comes.
    pub(super) fn lost(&mut self) {
        self.asking = false;
        self.at_ms = None;
    }
}

fn local_offset() -> i64 {
    i64::from(chrono::Local::now().offset().local_minus_utc())
}

/// An action of a row: `[x] text` with a hairline border.
fn row_action(id: String, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(120.))
        .h(px(30.))
        .border_1()
        .border_color(hairline())
        .rounded(px(4.))
        .text_size(px(12.))
        .text_color(color(theme::BODY))
        .whitespace_nowrap()
        .cursor_pointer()
        .child(label.into())
}

/// Name over a smaller line (branch or folder, brief).
fn two_lines(name: String, ink: u32, below: String) -> Div {
    let line = |text: String| {
        div()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(text)
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(line(name).text_color(color(ink)))
        .when(!below.is_empty(), |d| {
            d.child(
                line(below)
                    .text_size(px(11.))
                    .text_color(color(theme::MUTE)),
            )
        })
}

/// Where a session works and what it was asked: «rama x · «brief»».
fn place(session: &Session, prompt: Option<&str>) -> String {
    let folder = session.cwd.trim_end_matches('/').rsplit('/').next();
    let mut parts = Vec::new();
    match (&session.facts.branch, folder) {
        (Some(branch), _) => parts.push(format!("rama {branch}")),
        (None, Some(folder)) if !folder.is_empty() => parts.push(folder.to_string()),
        _ => {}
    }
    if let Some(prompt) = prompt.filter(|p| !p.is_empty()) {
        parts.push(format!("«{prompt}»"));
    }
    parts.join(" · ")
}

impl MainView {
    fn ask_history(&mut self) {
        if self.history.asking || !self.connected {
            return;
        }
        let id = self.client.request(Request::SessionHistory);
        self.pending.insert(id, Pending::History);
        self.history.asking = true;
        self.history.live = self.live_keys();
    }

    fn live_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.sessions.iter().map(|s| s.key.clone()).collect();
        keys.sort();
        keys
    }

    /// Every second: asks for the history when it is old.
    pub(super) fn history_tick(&mut self) {
        let old = self
            .history
            .at_ms
            .is_none_or(|at| self.now_ms - at >= REFRESH_MS);
        if old {
            self.history.offset_s = local_offset();
            self.ask_history();
        }
    }

    /// A new snapshot: a session that left the active ones is in the
    /// history now.
    pub(super) fn history_snapshot(&mut self) {
        if self.history.live != self.live_keys() {
            self.ask_history();
        }
    }

    pub(super) fn history_answer(&mut self, answer: Result<serde_json::Value, String>) {
        self.history.asking = false;
        self.history.at_ms = Some(self.now_ms);
        match answer
            .and_then(|v| serde_json::from_value::<HistoryResult>(v).map_err(|e| e.to_string()))
        {
            Ok(result) => {
                self.history.list = result.sessions;
                self.history.changed();
            }
            Err(error) => {
                self.tree_refused = Some(format!("no se ha podido leer el historial: {error}"))
            }
        }
    }

    /// Works out the past sessions of `root`, the most recent first, unless
    /// they already are for the same list, archive and active sessions.
    fn shown(&self, root: &str) -> std::cell::Ref<'_, Shown> {
        let history = &self.history;
        let fresh = history.shown.borrow().as_ref().is_some_and(|s| {
            s.root == root
                && s.version == history.version
                && s.archived == self.archived.len()
                && s.live == self.sessions.len()
        });
        if !fresh {
            let mut folders: HashMap<String, bool> = HashMap::new();
            let rows = project_history(root, &history.list, &self.archived, &self.sessions)
                .into_iter()
                .map(|past| {
                    let session = &past.session;
                    let gone = session.agent == AgentCli::ClaudeCode
                        && session.cwd != session.project_root
                        && !*folders
                            .entry(session.cwd.clone())
                            .or_insert_with(|| std::path::Path::new(&session.cwd).is_dir());
                    let mut fields = search_fields(session, past.prompt.as_deref());
                    fields.push(past.state.label().to_string());
                    if let Some(at) = past.last_ms {
                        fields.push(day_label(at, self.now_ms, history.offset_s));
                    }
                    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
                    PastRow {
                        text: search_text(&fields),
                        gone,
                        past,
                    }
                })
                .collect();
            *history.shown.borrow_mut() = Some(Shown {
                root: root.to_string(),
                version: history.version,
                archived: self.archived.len(),
                live: self.sessions.len(),
                rows,
            });
        }
        std::cell::Ref::map(history.shown.borrow(), |s| {
            s.as_ref().expect("worked out above")
        })
    }

    /// «mostrar más»: [`PAGE`] more past sessions of `root`.
    fn show_more(&mut self, root: &str, cx: &mut Context<Self>) {
        let limit = self.history.limit(root) + PAGE;
        self.history.more = Some((root.to_string(), limit));
        cx.notify();
    }

    /// A past session, as it is shown when opened.
    pub(super) fn past_session(&self, key: &str) -> Option<Session> {
        self.history
            .list
            .iter()
            .find(|p| p.key() == key)
            .map(|p| p.session.clone())
    }

    /// Opens a past session: its conversation, which a message resumes.
    fn open_past(&mut self, past: &PastSession, window: &mut Window, cx: &mut Context<Self>) {
        if self.session(past.key()).is_none() {
            self.role_session = Some(past.session.clone());
        }
        self.select_session(past.key().to_string(), Some(window), cx);
    }

    /// `[<] reanudar`: Claude Code wakes it without a turn; it is selected
    /// once it is listed as active.
    fn resume_session(&mut self, key: &str, cx: &mut Context<Self>) {
        let id = self.client.request(Request::SessionResume {
            session: key.to_string(),
        });
        self.pending.insert(id, Pending::Resume(key.to_string()));
        self.archiving.insert(key.to_string());
        self.notice = None;
        cx.notify();
    }

    pub(super) fn resumed(&mut self, key: &str, error: Option<String>) {
        self.archiving.remove(key);
        match error {
            Some(error) => {
                self.notice = Some((format!("no se ha podido reanudar: {error}"), true));
            }
            None => {
                self.coming_back = Some(key.to_string());
                self.history.list.retain(|p| p.key() != key);
                self.history.changed();
            }
        }
    }

    /// The menu of a past session's row.
    fn past_menu(&mut self, past: &PastSession, at: Point<Pixels>, cx: &mut Context<Self>) {
        let mut actions = Vec::new();
        let key = past.key().to_string();
        if past.resumable() {
            let key = key.clone();
            actions.push(ContextAction::new("[<]", "reanudar", move |this, _, cx| {
                this.resume_session(&key, cx);
            }));
        }
        if past.state == PastState::Archived {
            let key = key.clone();
            actions.push(ContextAction::new(
                "[<]",
                "recuperar",
                move |this, _, cx| {
                    this.restore_session(&key, cx);
                },
            ));
        } else {
            actions.push(
                ContextAction::new("[a]", "archivar", move |this, _, cx| {
                    this.ask_archive(&key, at, cx);
                })
                .danger(),
            );
        }
        self.open_context_menu(
            at,
            crumb_name(&past.session.name, &past.session.project).to_string(),
            actions,
            cx,
        );
    }

    /// `/` in a project's summary goes to its search field.
    pub(super) fn focus_history_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !matches!(self.selection, Selection::Project(_)) {
            return false;
        }
        self.history.focus.focus(window, cx);
        cx.notify();
        true
    }

    fn search_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let query = &mut self.history.query;
        match keystroke.key.as_str() {
            "backspace" if keystroke.modifiers.control => query.clear(),
            "backspace" => {
                query.pop();
            }
            "escape" => {
                query.clear();
                self.focus.focus(window, cx);
            }
            "enter" | "tab" => {}
            _ if keystroke.modifiers.control || keystroke.modifiers.platform => return,
            _ => match &keystroke.key_char {
                Some(text) => query.push_str(text),
                None => return,
            },
        }
        self.history.more = None;
        cx.stop_propagation();
        cx.notify();
    }

    fn search_field(&self, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let focused = self.history.focus.is_focused(window);
        let query = &self.history.query;
        let text = if query.is_empty() {
            div()
                .text_color(color(theme::MUTE))
                .child("buscar: nombre, encargo, carpeta, rama, CLI o fecha")
        } else {
            div().text_color(color(theme::INK)).child(query.clone())
        };
        div()
            .id("history-search")
            .track_focus(&self.history.focus)
            .on_key_down(cx.listener(Self::search_key))
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .h(px(32.))
            .bg(color(theme::SURFACE))
            .rounded(px(4.))
            .border_1()
            .border_color(if focused {
                color(theme::ACCENT)
            } else {
                hairline()
            })
            .text_size(px(12.))
            .text_color(color(theme::MUTE))
            .cursor_text()
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.history.focus.focus(window, cx);
                cx.notify();
            }))
            .child("[/]")
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .map(|d| match (focused, query.is_empty()) {
                        (true, false) => d.child(text).child(caret()),
                        (true, true) => d.child(caret()).child(text),
                        (false, _) => d.child(text),
                    }),
            )
    }

    fn live_row(&self, session: &Session, cx: &mut Context<Self>) -> Stateful<Div> {
        let since = session
            .state_since_ms
            .map(|at| ago(at, self.now_ms).replace("hace ", "desde hace "))
            .unwrap_or_default();
        let key = session.key.clone();
        div()
            .id(SharedString::from(format!("sum-s:{key}")))
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(44.))
            .border_b_1()
            .border_color(hairline())
            .text_size(px(13.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.select_session(key.clone(), Some(window), cx)
            }))
            .child(
                div()
                    .flex_none()
                    .w(px(28.))
                    .child(state_mark(session.state, self.now_ms)),
            )
            .child(two_lines(
                crumb_name(&session.name, &session.project).to_string(),
                theme::INK,
                place(session, None),
            ))
            .child(agent_pill(
                session.agent,
                session.model.as_deref(),
                theme::agent_color(session.agent),
            ))
            .child(
                div()
                    .flex_none()
                    .w(px(220.))
                    .text_right()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(format!("{} {since}", session.state.label())),
            )
    }

    fn past_row(&self, row: &PastRow, cx: &mut Context<Self>) -> Stateful<Div> {
        let past = &row.past;
        let session = &past.session;
        let key = past.key().to_string();
        let when = past
            .last_ms
            .map(|at| day_label(at, self.now_ms, self.history.offset_s))
            .map(|day| format!("{} · {day}", past.state.label()))
            .unwrap_or_else(|| past.state.label().to_string());
        let below = if row.gone {
            // Its worktree is gone: it goes on in the project's folder.
            [
                Some("worktree borrado".to_string()),
                past.prompt.as_ref().map(|p| format!("«{p}»")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
        } else {
            place(session, past.prompt.as_deref())
        };
        let action = if self.archiving.contains(&key) {
            Some(
                div()
                    .flex_none()
                    .w(px(120.))
                    .text_center()
                    .text_size(px(12.))
                    .child(if past.state == PastState::Archived {
                        "recuperando…"
                    } else {
                        "reanudando…"
                    })
                    .into_any_element(),
            )
        } else if past.state == PastState::Archived {
            let key = key.clone();
            Some(
                row_action(format!("restore:{key}"), "[<] recuperar")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.restore_session(&key, cx)
                    }))
                    .into_any_element(),
            )
        } else if past.resumable() {
            let key = key.clone();
            Some(
                row_action(format!("resume:{key}"), "[<] reanudar")
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.resume_session(&key, cx)
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };
        let open = past.clone();
        let menu = past.clone();
        div()
            .id(SharedString::from(format!("past:{key}")))
            .flex()
            .items_center()
            .gap(px(12.))
            .min_h(px(44.))
            .border_b_1()
            .border_color(hairline())
            .text_size(px(13.))
            .text_color(color(theme::MUTE))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_past(&open, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.past_menu(&menu, event.position, cx);
                }),
            )
            .child(div().flex_none().w(px(28.)).child("[x]"))
            .child(two_lines(
                crumb_name(&session.name, &session.project).to_string(),
                theme::BODY,
                below,
            ))
            .child(agent_pill(
                session.agent,
                session.model.as_deref(),
                theme::agent_color(session.agent),
            ))
            .child(
                div()
                    .flex_none()
                    .w(px(170.))
                    .text_right()
                    .text_size(px(12.))
                    .child(when),
            )
            .child(match action {
                Some(action) => action,
                None => div().flex_none().w(px(120.)).into_any_element(),
            })
    }

    /// SESIONES of a project's summary: the search field, the active
    /// sessions (`live`, in the tree's order), the separator and the past
    /// ones, the most recent first.
    pub(super) fn sessions_section(
        &self,
        root: &str,
        live: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = self.history.query.trim().to_string();
        let offset = self.history.offset_s;
        let live: Vec<Session> = live
            .iter()
            .filter_map(|key| self.session(key).cloned())
            .collect();
        let shown = self.shown(root);
        let past = &shown.rows;
        let live_hits: Vec<&Session> = live
            .iter()
            .filter(|s| {
                let mut fields = search_fields(s, None);
                fields.push(s.state.label().to_string());
                if let Some(at) = s.started_at_ms {
                    fields.push(day_label(at, self.now_ms, offset));
                }
                let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
                search_matches(&query, &fields)
            })
            .collect();
        let past_hits: Vec<&PastRow> = past
            .iter()
            .filter(|row| text_matches(&query, &row.text))
            .collect();
        let limit = self.history.limit(root);
        let hidden = past_hits.len().saturating_sub(limit);
        let searching = !query.is_empty();
        let count = if searching {
            format!(
                "{} de {}",
                live_hits.len() + past_hits.len(),
                live.len() + past.len()
            )
        } else {
            match live.len() {
                0 => "ninguna activa".into(),
                1 => "1 activa".into(),
                n => format!("{n} activas"),
            }
        };
        let past_count = match (searching, past.len()) {
            (true, total) => format!("{} de {total}", past_hits.len()),
            (false, 1) => "1 sesión".into(),
            (false, n) => format!("{n} sesiones"),
        };
        let note = |text: String| {
            div()
                .py(px(10.))
                .text_size(px(12.))
                .text_color(color(theme::MUTE))
                .child(text)
        };
        let title = |text: String| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_size(px(12.))
                .text_color(color(theme::MUTE))
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .pt(px(20.))
                    .pb(px(8.))
                    .child(title(format!("SESIONES · {count}")))
                    .child(self.search_field(window, cx)),
            )
            .children(live_hits.iter().map(|s| self.live_row(s, cx)))
            .when(live_hits.is_empty() && searching && !live.is_empty(), |d| {
                d.child(note("ninguna activa coincide".into()))
            })
            .when(!past.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .pt(px(22.))
                        .pb(px(6.))
                        .child(title(format!("ANTERIORES · {past_count}")))
                        .child(div().flex_1().h(px(1.)).bg(color(theme::HAIRLINE_STRONG))),
                )
                .children(
                    past_hits
                        .iter()
                        .take(limit)
                        .map(|row| self.past_row(row, cx)),
                )
                .when(hidden > 0, |d| {
                    let root = root.to_string();
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .pt(px(10.))
                            .child(
                                row_action(
                                    format!("more:{root}"),
                                    format!("[+] mostrar {} más", hidden.min(PAGE)),
                                )
                                .w_auto()
                                .px(px(12.))
                                .text_size(px(12.))
                                .on_click(cx.listener(
                                    move |this, _: &ClickEvent, _, cx| this.show_more(&root, cx),
                                )),
                            )
                            .child(title(format!("{limit} de {}", past_hits.len()))),
                    )
                })
                .when(past_hits.is_empty(), |d| {
                    d.child(note("ninguna anterior coincide".into()))
                })
            })
    }
}
