//! The `/` and `@` menu of the chat's field: when it opens, what it lists
//! (asked to the daemon) and what its entries do. How it filters and moves
//! is in the pure model `titan_agent::composer_menu`.

use gpui::{ClickEvent, Context, Div, SharedString, div, prelude::*, px};
use titan_agent::composer_menu::{self, Accept, Selection as MenuSelection, Trigger, TriggerKind};
use titan_agent_core::chat::{MenuAction, MenuEntry};
use titan_agent_core::protocol::{ChatFilesResult, ChatMenuResult, ErrorBody, Request};

use crate::theme::{self, color};

use super::composer::MenuKey;
use super::{MainView, Pending};

/// The `/` or `@` menu while it is open.
pub(super) struct MenuUi {
    pub(super) trigger: Trigger,
    pub(super) entries: Vec<MenuEntry>,
    pub(super) shown: Vec<usize>,
    pub(super) selection: MenuSelection,
}

impl MainView {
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
        let images = self.chat_composer.read(cx).attached.clone();
        if images.is_empty() {
            self.draft_images.remove(&key);
        } else {
            self.draft_images.insert(key.clone(), images);
        }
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
            composer.insert(range, &text, cx);
        });
    }
}

/// The `/` or `@` menu, floating over the field; in the narrow editor
/// (`narrow`), in its place above the editor's buttons, with taller rows.
pub(super) fn menu_overlay(
    rows: Vec<(usize, MenuEntry)>,
    selected: usize,
    kind: TriggerKind,
    narrow: bool,
    cx: &mut Context<MainView>,
) -> Div {
    let mut menu = div()
        .map(|d| {
            if narrow {
                d.w_full()
            } else {
                d.absolute().bottom(px(114.)).left(px(16.)).w(px(560.))
            }
        })
        .py(px(4.))
        .bg(color(theme::SURFACE_ELEVATED))
        .border_1()
        .border_color(color(theme::HAIRLINE_STRONG))
        .rounded(px(4.))
        .text_size(px(12.));
    if rows.is_empty() {
        return menu.child(
            div()
                .px(px(12.))
                .py(px(5.))
                .text_color(color(theme::MUTE))
                .child(match kind {
                    TriggerKind::Slash => "sin comandos que encajen",
                    TriggerKind::At => "sin ficheros que encajen",
                }),
        );
    }
    let mut group = String::new();
    // `index`: the row's place among the matching entries.
    for (index, entry) in rows {
        if entry.group != group {
            group = entry.group.clone();
            menu = menu.child(
                div()
                    .px(px(12.))
                    .pt(px(6.))
                    .pb(px(2.))
                    .text_size(px(11.))
                    .text_color(color(theme::STONE))
                    .child(group.to_uppercase()),
            );
        }
        let on = index == selected;
        menu = menu.child(
            div()
                .id(SharedString::from(format!("menu-{index}")))
                .flex()
                .gap(px(12.))
                .px(px(12.))
                .py(px(5.))
                .when(narrow, |d| d.min_h(px(48.)).items_center())
                .cursor_pointer()
                // Every row has the bar's room, so the chosen one does not
                // move its text.
                .border_l_2()
                .border_color(if on {
                    color(theme::ACCENT)
                } else {
                    gpui::rgba(0)
                })
                .when(on, |d| d.bg(color(theme::SURFACE)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let shown = this
                        .chat
                        .as_ref()
                        .and_then(|c| c.menu.as_ref())
                        .and_then(|m| m.shown.get(index).copied());
                    if let Some(shown) = shown {
                        this.accept_entry(shown, cx);
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .map(|d| {
                            if narrow {
                                d.max_w(px(200.))
                            } else {
                                d.w(px(180.))
                            }
                        })
                        .flex_none()
                        .text_color(color(theme::INK))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(entry.label),
                )
                .child(
                    div()
                        .flex_grow_1()
                        .min_w(px(0.))
                        .text_color(color(theme::MUTE))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(entry.description),
                )
                .when(matches!(entry.action, MenuAction::Terminal { .. }), |d| {
                    d.child(div().text_color(color(theme::MUTE)).child("[t]"))
                }),
        );
    }
    menu
}
