//! The conversation view in its session state, for a session with a chat
//! (docs/Decisiones visuales/Conversación de sesión y campo de texto
//! común.md): the conversation as blocks, the requests that wait for the
//! user, the queue, the status line and the common text field with its `/`
//! and `@` menu. What is shown and how the keys act live in the pure models
//! `titan_agent::chat` and `titan_agent::composer_menu`; this paints them
//! and talks to the daemon (`chat_*`). It replaces the read-only thread view
//! of 0.5.0.

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, ClickEvent, Context, Div, ScrollHandle, SharedString, Window, div, prelude::*, px,
};
use serde_json::json;
use titan_agent::chat::{ChatView, agent_field_hint, agent_status_line, can_send};
use titan_agent::composer_menu::{self, Accept, Selection as MenuSelection, Trigger, TriggerKind};
use titan_agent_core::chat::{ChatAnswer, ChatStatus, MenuAction, MenuEntry};
use titan_agent_core::discovery::codex_session;
use titan_agent_core::protocol::{
    ChatFilesResult, ChatMenuResult, ChatSnapshot, ErrorBody, Event, Request,
};
use titan_agent_core::session::{AgentCli, Session};

use crate::theme::{self, color, hairline};

use super::chat_blocks::{RowLook, item_block, link, menu_overlay, request_block};
use super::composer::MenuKey;
use super::{MainView, Pending};

/// Rows of the menu shown at most.
const MENU_ROWS: usize = 9;

/// A role of the monitor whose thread can be opened as a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ThreadRef {
    /// `cx:<thread>`.
    pub key: String,
    pub title: String,
    pub role: String,
    pub model: String,
    pub task: String,
    /// Project the monitor was opened from (for the tree).
    pub root: Option<String>,
}

/// The `/` or `@` menu while it is open.
pub(super) struct MenuUi {
    pub(super) trigger: Trigger,
    pub(super) entries: Vec<MenuEntry>,
    pub(super) shown: Vec<usize>,
    pub(super) selection: MenuSelection,
}

/// The chat the window has open (one at a time).
pub(super) struct ChatUi {
    pub key: String,
    /// `None` while `chat_open` has not answered.
    pub(super) view: Option<ChatView>,
    error: Option<String>,
    /// Items (and turn diffs) unfolded with `[v]`.
    pub(super) expanded: HashSet<String>,
    scroll: ScrollHandle,
    stick: bool,
    pub menu: Option<MenuUi>,
    /// Chosen option of each question: (request, question) → text.
    pub(super) choices: HashMap<(String, String), String>,
    /// Events that came before the answer of `chat_open`, applied on it.
    early: Vec<Event>,
}

impl MainView {
    /// The chat of `key` is shown: opens it in the daemon if it is not the
    /// one open (and closes the previous one).
    pub(super) fn ensure_chat(&mut self, key: &str) {
        if self.chat.as_ref().is_some_and(|c| c.key == key) {
            return;
        }
        self.close_chat();
        let id = self.client.request(Request::ChatOpen {
            session: key.to_string(),
        });
        self.pending.insert(id, Pending::ChatOpen(key.to_string()));
        self.chat = Some(ChatUi {
            key: key.to_string(),
            view: None,
            error: None,
            expanded: HashSet::new(),
            scroll: ScrollHandle::new(),
            stick: true,
            menu: None,
            choices: HashMap::new(),
            early: Vec::new(),
        });
    }

    /// Leaves the chat shown (another session, the terminal…).
    pub(super) fn close_chat(&mut self) {
        if let Some(chat) = self.chat.take() {
            self.client.notify(Request::ChatClose { session: chat.key });
        }
    }

    /// The daemon came back: the chat is opened again when it is shown.
    pub(super) fn chat_connection(&mut self) {
        self.chat = None;
        self.menu_cache.clear();
    }

    pub(super) fn chat_opened(&mut self, key: &str, answer: Result<serde_json::Value, ErrorBody>) {
        let Some(chat) = self.chat.as_mut().filter(|c| c.key == key) else {
            return;
        };
        match answer.map(serde_json::from_value::<ChatSnapshot>) {
            Ok(Ok(snapshot)) => {
                let mut view = ChatView::from_snapshot(snapshot);
                // Newer than the snapshot: applying them again is harmless
                // (an item replaces its own id, a state the previous one).
                for event in chat.early.drain(..) {
                    view.apply(&event);
                }
                // Screenshots only: every reasoning and diff unfolded.
                if std::env::var("TITAN_AGENT_DEMO_EXPAND").as_deref() == Ok("1") {
                    chat.expanded = view.items.iter().map(|i| i.id.clone()).collect();
                }
                chat.view = Some(view);
                chat.stick = true;
            }
            Ok(Err(error)) => chat.error = Some(error.to_string()),
            Err(error) => chat.error = Some(error.message),
        }
    }

    /// A `chat_*` event.
    pub(super) fn chat_event(&mut self, event: &Event) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        match chat.view.as_mut() {
            None => chat.early.push(event.clone()),
            Some(view) => {
                if view.apply(event) && matches!(event, Event::ChatItem { .. }) {
                    chat.stick = true;
                }
            }
        }
    }

    pub(super) fn chat_failed(&mut self, error: ErrorBody) {
        self.notice = Some((error.message, true));
    }

    /// Opens a role's thread from the monitor as a chat, listed by the
    /// daemon or not.
    pub(super) fn open_role_chat(
        &mut self,
        r: ThreadRef,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if self.session(&r.key).is_none()
            && let Some(thread) = r.key.strip_prefix("cx:")
        {
            self.role_session = codex_session(
                &json!({
                    "id": thread,
                    "cwd": "",
                    "name": format!("{} · {}", r.role, r.task),
                    "model": r.model,
                    "source": "exec",
                    "status": {"type": "notLoaded"},
                }),
                false,
            )
            .map(|mut s| {
                s.project_root = r.root.clone().unwrap_or_default();
                s.model = Some(r.model.clone());
                s
            });
        }
        self.select_session(r.key, window, cx);
    }

    /// `[t]` on a session without a terminal view yet (a role's thread the
    /// daemon does not list): the daemon resolves and attaches it.
    pub(super) fn ensure_terminal(&mut self, cx: &mut Context<Self>) {
        let super::Selection::Session(key) = self.selection.clone() else {
            return;
        };
        if self.terminals.contains_key(&key) || !key.starts_with("cx:") {
            return;
        }
        let client = self.client.clone();
        let session = key.clone();
        let view = cx.new(|cx| crate::terminal::TerminalView::new(session, client, cx));
        self.terminals.insert(key.clone(), view);
        self.attach(&key, cx);
    }

    /// Screenshots only: the chat of a role of the shown monitor
    /// (`TITAN_AGENT_THREAD=<role>`), once.
    pub(super) fn preselect_role_chat(&mut self, cx: &mut Context<Self>) {
        let Ok(role) = std::env::var("TITAN_AGENT_THREAD") else {
            return;
        };
        let Some((board, root)) = self.shown_board() else {
            return;
        };
        let target = board
            .agent(&role)
            .and_then(|agent| super::monitor::target(&board, agent));
        if let Some(super::monitor::Target::Thread(mut r)) = target
            && self.selection != super::Selection::Session(r.key.clone())
        {
            r.root = Some(root);
            self.open_role_chat(r, None, cx);
        }
    }

    /// The session behind a key: listed, or the role opened from the
    /// monitor.
    pub(super) fn shown_session(&self, key: &str) -> Option<Session> {
        self.session(key)
            .cloned()
            .or_else(|| self.role_session.clone().filter(|s| s.key == key))
    }

    fn send_chat(&mut self, cx: &mut Context<Self>) {
        let Some(key) = self.chat.as_ref().map(|c| c.key.clone()) else {
            return;
        };
        let text = self.chat_composer.read(cx).text().to_string();
        if text.trim().is_empty() {
            return;
        }
        // Claude Code takes nothing while it works: the draft stays.
        let agent = self.shown_session(&key).map(|s| s.agent);
        let state = self
            .chat
            .as_ref()
            .and_then(|c| c.view.as_ref())
            .map(|v| &v.state);
        if let (Some(AgentCli::ClaudeCode), Some(state)) = (agent, state)
            && !can_send(state, AgentCli::ClaudeCode)
        {
            return;
        }
        let id = self.client.request(Request::ChatSend {
            session: key.clone(),
            text: text.clone(),
        });
        self.pending.insert(id, Pending::Chat);
        self.drafts.record_sent(&key, &text);
        self.drafts.save(&key, "");
        self.chat_composer.update(cx, |composer, cx| {
            composer.last_sent = Some(text);
            composer.clear(cx);
        });
    }

    pub(super) fn chat_simple(&mut self, request: Request) {
        let id = self.client.request(request);
        self.pending.insert(id, Pending::Chat);
    }

    pub(super) fn answer_request(&mut self, request: &str, answer: ChatAnswer) {
        let Some(key) = self.chat.as_ref().map(|c| c.key.clone()) else {
            return;
        };
        self.chat_simple(Request::ChatAnswer {
            session: key,
            request: request.to_string(),
            answer,
        });
    }

    pub(super) fn chat_submit(&mut self, cx: &mut Context<Self>) {
        self.send_chat(cx);
        cx.notify();
    }

    /// The field changed: opens, filters or closes the menu.
    pub(super) fn chat_input_changed(&mut self, cx: &mut Context<Self>) {
        let (text, cursor) = {
            let composer = self.chat_composer.read(cx);
            (composer.text().to_string(), composer.content.cursor())
        };
        let Some(key) = self.chat.as_ref().map(|c| c.key.clone()) else {
            return;
        };
        self.drafts.save(&key, &text);
        let trigger = composer_menu::trigger(&text, cursor);
        match &trigger {
            Some(t) if t.kind == TriggerKind::Slash && !self.menu_cache.contains_key(&key) => {
                let id = self.client.request(Request::ChatMenu {
                    session: key.clone(),
                });
                self.pending.insert(id, Pending::ChatMenu(key.clone()));
            }
            Some(t) if t.kind == TriggerKind::At => {
                let id = self.client.request(Request::ChatFiles {
                    session: key.clone(),
                    query: t.query.clone(),
                });
                self.pending.insert(id, Pending::ChatFiles(key.clone()));
            }
            _ => {}
        }
        self.refresh_menu(trigger, None);
        let open = self.chat.as_ref().is_some_and(|c| c.menu.is_some());
        self.chat_composer
            .update(cx, |composer, _| composer.menu = open);
    }

    /// Rebuilds the open menu for `trigger`; `files` are the latest
    /// answer of `chat_files` (for `@`).
    fn refresh_menu(&mut self, trigger: Option<Trigger>, files: Option<Vec<String>>) {
        let key = self
            .chat
            .as_ref()
            .map(|c| c.key.clone())
            .unwrap_or_default();
        let cached = self.menu_cache.get(&key).cloned();
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let Some(trigger) = trigger else {
            chat.menu = None;
            return;
        };
        let entries = match trigger.kind {
            TriggerKind::Slash => cached.unwrap_or_default(),
            TriggerKind::At => match files {
                Some(files) => files
                    .into_iter()
                    .map(|path| MenuEntry {
                        label: format!("@{path}"),
                        description: String::new(),
                        group: "ficheros".into(),
                        action: MenuAction::Insert {
                            text: format!("@{path} "),
                        },
                    })
                    .collect(),
                None => chat
                    .menu
                    .as_ref()
                    .filter(|m| m.trigger.kind == TriggerKind::At)
                    .map(|m| m.entries.clone())
                    .unwrap_or_default(),
            },
        };
        let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
        let shown = match trigger.kind {
            TriggerKind::Slash => composer_menu::filter(&labels, &trigger.query),
            // The daemon already searched the files.
            TriggerKind::At => (0..entries.len()).collect(),
        };
        let index = chat
            .menu
            .as_ref()
            .map_or(0, |m| m.selection.index)
            .min(shown.len().saturating_sub(1));
        chat.menu = Some(MenuUi {
            selection: MenuSelection {
                index,
                len: shown.len(),
            },
            trigger,
            entries,
            shown,
        });
    }

    pub(super) fn chat_menu_answer(
        &mut self,
        key: &str,
        answer: Result<serde_json::Value, ErrorBody>,
    ) {
        let entries = answer
            .ok()
            .and_then(|v| serde_json::from_value::<ChatMenuResult>(v).ok())
            .map(|r| r.entries)
            .unwrap_or_default();
        self.menu_cache.insert(key.to_string(), entries);
        let trigger = self
            .chat
            .as_ref()
            .and_then(|c| c.menu.as_ref())
            .map(|m| m.trigger.clone());
        if trigger.is_some() {
            self.refresh_menu(trigger, None);
        }
    }

    pub(super) fn chat_files_answer(
        &mut self,
        key: &str,
        answer: Result<serde_json::Value, ErrorBody>,
    ) {
        if self.chat.as_ref().is_none_or(|c| c.key != key) {
            return;
        }
        let files = answer
            .ok()
            .and_then(|v| serde_json::from_value::<ChatFilesResult>(v).ok())
            .map(|r| r.files)
            .unwrap_or_default();
        let trigger = self
            .chat
            .as_ref()
            .and_then(|c| c.menu.as_ref())
            .map(|m| m.trigger.clone())
            .filter(|t| t.kind == TriggerKind::At);
        if trigger.is_some() {
            self.refresh_menu(trigger, Some(files));
        }
    }

    /// ↑, ↓, Tab/Enter or Esc with the menu open.
    pub(super) fn chat_menu_key(&mut self, key: MenuKey, cx: &mut Context<Self>) {
        let Some(menu) = self.chat.as_mut().and_then(|c| c.menu.as_mut()) else {
            return;
        };
        match key {
            MenuKey::Up => menu.selection.up(),
            MenuKey::Down => menu.selection.down(),
            MenuKey::Close => {
                if let Some(chat) = self.chat.as_mut() {
                    chat.menu = None;
                }
                self.chat_composer.update(cx, |c, _| c.menu = false);
            }
            MenuKey::Accept => {
                let index = menu.shown.get(menu.selection.index).copied();
                if let Some(index) = index {
                    self.accept_entry(index, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn accept_entry(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(chat) = self.chat.as_mut() else {
            return;
        };
        let Some(menu) = chat.menu.take() else {
            return;
        };
        let Some(entry) = menu.entries.get(index) else {
            return;
        };
        let key = chat.key.clone();
        let (text, cursor) = {
            let composer = self.chat_composer.read(cx);
            (composer.text().to_string(), composer.content.cursor())
        };
        // The cursor may have left the trigger without a change of text.
        if !composer_menu::still_open(&menu.trigger, &text, cursor) {
            self.chat_composer.update(cx, |c, _| c.menu = false);
            return;
        }
        let accepted = composer_menu::accept(&menu.trigger, cursor, &entry.action);
        let (range, text) = match accepted {
            Accept::Replace { range, text } => (range, text),
            Accept::Command {
                command,
                args,
                range,
            } => {
                self.chat_simple(Request::ChatCommand {
                    session: key,
                    command,
                    args,
                });
                (range, String::new())
            }
            Accept::Terminal { text, range } => {
                // Claude Code's own commands: typed in its terminal, and
                // the user presses Enter there.
                if let super::Selection::Session(key) = self.selection.clone()
                    && let Some(view) = self.terminals.get(&key)
                {
                    view.update(cx, |view, _| view.type_later(&text));
                    self.body = titan_agent::conversation::SessionBody::Terminal;
                }
                (range, String::new())
            }
        };
        self.chat_composer.update(cx, |composer, cx| {
            composer.menu = false;
            composer.content.replace(Some(range), &text);
            cx.emit(super::composer::ComposerEvent::Changed);
            cx.notify();
        });
    }

    /// The body of a session with a chat: the conversation, the requests,
    /// the queue, the status line and the field.
    pub(super) fn chat_body(&mut self, session: &Session, cx: &mut Context<Self>) -> Div {
        let model = session.model.clone().unwrap_or_else(|| "modelo".into());
        let Some(chat) = self.chat.as_mut() else {
            return div();
        };
        let Some(view) = chat.view.clone() else {
            let text = chat
                .error
                .clone()
                .unwrap_or_else(|| "abriendo la conversación…".into());
            return div()
                .flex()
                .flex_col()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(color(theme::MUTE))
                .text_size(px(13.))
                .child(text)
                .child(
                    div()
                        .text_color(color(theme::STONE))
                        .mt(px(8.))
                        .child("[t] abre el terminal"),
                );
        };
        if std::mem::take(&mut chat.stick) {
            chat.scroll.scroll_to_bottom();
        }
        let expanded = chat.expanded.clone();
        let choices = chat.choices.clone();
        let scroll = chat.scroll.clone();
        let menu = chat.menu.as_ref().map(|m| {
            let rows = composer_menu::window(&m.selection, MENU_ROWS);
            (
                rows.clone()
                    .map(|i| (i, m.entries[m.shown[i]].clone()))
                    .collect::<Vec<_>>(),
                m.selection.index,
                m.trigger.kind,
            )
        });
        let agent = session.agent;
        // The running turn: the last block of the agent, while it works.
        let rows = titan_agent::chat::rows(&view.items);
        let running = (view.state.status == ChatStatus::Working)
            .then(|| rows.iter().rev().find(|r| r.starts_turn))
            .flatten()
            .map(|r| r.index);
        let blocks: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(n, row)| {
                let look = RowLook {
                    starts_turn: row.starts_turn,
                    first: n == 0,
                    working: running == Some(row.index),
                };
                item_block(&view.items[row.index], look, agent, &model, &expanded, cx)
            })
            .collect();
        let requests: Vec<AnyElement> = view
            .state
            .requests
            .iter()
            .map(|request| request_block(request, &choices, cx))
            .collect();
        let queue: Vec<AnyElement> = view
            .state
            .queue
            .iter()
            .map(|message| {
                let id = message.id.clone();
                let key = view.session.clone();
                div()
                    .flex()
                    .gap(px(8.))
                    .px(px(16.))
                    .py(px(4.))
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child("[+] en cola ·")
                    .child(
                        div()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_color(color(theme::BODY))
                            .child(message.text.replace('\n', " ")),
                    )
                    .child(
                        link(SharedString::from(format!("unqueue-{id}")), "[x] quitar")
                            .text_color(color(theme::BODY))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.chat_simple(Request::ChatUnqueue {
                                    session: key.clone(),
                                    id: id.clone(),
                                });
                                cx.notify();
                            })),
                    )
                    .into_any_element()
            })
            .collect();
        let working = view.state.status == ChatStatus::Working;
        let menu_open = menu.is_some();
        let (marker, tone) = match view.state.status {
            ChatStatus::Idle => ("[+]", theme::MUTE),
            ChatStatus::Working => ("[>]", theme::SUCCESS),
            ChatStatus::Waiting => ("[?]", theme::WARNING),
            ChatStatus::ReadOnly | ChatStatus::Unreadable => ("[!]", theme::WARNING),
        };
        let hint = agent_field_hint(&view.state, &session.name, session.agent);
        self.chat_composer
            .update(cx, |c, _| c.set_placeholder(&hint));
        let key = view.session.clone();
        let status = div()
            .flex()
            .gap(px(8.))
            .px(px(16.))
            .pt(px(6.))
            .pb(px(4.))
            .text_size(px(12.))
            .text_color(color(theme::MUTE))
            .child(div().text_color(color(tone)).child(marker))
            .child(agent_status_line(&view.state, session.agent))
            .child(div().flex_grow_1())
            .children(view.state.detail.clone())
            .when(menu_open, |d| {
                d.child(
                    div()
                        .text_color(color(theme::STONE))
                        .child("↑↓ elegir · tab/enter aceptar · esc cerrar"),
                )
            })
            // Claude Code is stopped in its terminal (Esc).
            .when(
                working && !menu_open && session.agent == AgentCli::Codex,
                |d| {
                    d.child(
                        link("chat-stop", "[x] detener")
                            .text_color(color(theme::BODY))
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.chat_simple(Request::ChatInterrupt {
                                    session: key.clone(),
                                });
                                cx.notify();
                            })),
                    )
                },
            );
        // The menu floats over the field and its status line.
        let field = div()
            .relative()
            .child(status)
            .child(
                div()
                    .px(px(16.))
                    .pb(px(14.))
                    .pt(px(4.))
                    .child(self.chat_composer.clone()),
            )
            .when_some(menu, |d, (rows, selected, kind)| {
                d.child(menu_overlay(rows, selected, kind, cx))
            });
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .id("chat-scroll")
                    .flex_grow_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .py(px(8.))
                    .children(blocks)
                    .children(requests),
            )
            .when(!queue.is_empty(), |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(hairline())
                        .py(px(4.))
                        .children(queue),
                )
            })
            .child(field)
    }
}
