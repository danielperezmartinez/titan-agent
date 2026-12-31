//! Main window (docs/Decisiones visuales/Ventana principal al estilo Claude
//! Code Desktop.md): header with counters, session tree on the left and the
//! selection in the centre.
//!
//! This module holds the start-up, the state shared by every view and the
//! routing (daemon messages, selection, keys, which view goes in the centre).
//! Each view lives in its own submodule: `header`, `nav` (tree and filter),
//! the conversation view in its two states (`draft`, with the common text
//! field of `composer`, and `session_view`, with the terminal or a
//! director's monitor), `detail` (session detail), `monitor` (team monitor
//! and its three views), `chat_view` (the chat of a session, 0.8.0),
//! `settings`. What the daemon answers is in `messages`. The pieces they
//! share: `menu`, `widgets`, `reorder` (drag and drop of a list),
//! `scrollbar` and `splitter` (the edge of a pane), both over `strip`, and
//! `context_menu`, with what the tree offers in `tree_menus` and `rename`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton, MouseDownEvent,
    ScrollHandle, Subscription, Window, div, prelude::*, px,
};
use titan_agent::composer::Drafts;
use titan_agent::conversation::{SessionBody, default_body};
use titan_agent_core::archive::ArchivedSession;
use titan_agent_core::chat::claude::hooks::GlobalHook;
use titan_agent_core::launch::LaunchDefaults;
use titan_agent_core::monitor::TaskId;
use titan_agent_core::protocol::{
    PendingRequest, ProjectInfo, SourceStatus, TeamTask, TerminalRef,
};
use titan_agent_core::quota::Quota;
use titan_agent_core::session::{AgentCli, Session};

use crate::client::{DaemonClient, Incoming};
use crate::terminal::TerminalView;
use crate::theme::{self, color};

mod archive;
mod chat_blocks;
mod chat_markdown;
mod chat_menu;
mod chat_requests;
mod chat_select;
mod chat_view;
mod composer;
mod context_menu;
mod detail;
mod draft;
mod header;
mod history;
mod images;
mod menu;
mod messages;
mod monitor;
mod narrow;
mod nav;
mod rename;
mod reorder;
mod scrollbar;
mod session_view;
mod settings;
mod splitter;
mod strip;
mod summary;
mod tree_menus;
mod update_notice;
mod widgets;

use composer::{Composer, ComposerEvent};
use draft::NewSession;
use menu::Menu;
use messages::Pending;
use monitor::MonitorTab;
use widgets::placeholder;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Selection {
    None,
    Session(String),
    Project(String),
    New,
    Settings,
}

/// What a project's selection shows: its summary or, from the summary's
/// `[m]` of a team without a known director, that team's monitor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum ProjectBody {
    #[default]
    Summary,
    Monitor(TaskId),
}

pub struct MainView {
    client: DaemonClient,
    connected: bool,
    status: Option<String>,
    sessions: Vec<Session>,
    sources: Vec<SourceStatus>,
    selection: Selection,
    filter: String,
    filter_focus: FocusHandle,
    terminals: HashMap<String, Entity<TerminalView>>,
    pending: HashMap<u64, Pending>,
    notice: Option<(String, bool)>,
    now_ms: i64,
    home: Option<String>,
    /// Name fragment of a session to select once it appears
    /// (`TITAN_AGENT_SELECT`), used to open the window on a given session.
    preselect: Option<String>,
    /// Focus the selected terminal on the next frame (selection made
    /// without a window at hand).
    focus_terminal: bool,
    focus: FocusHandle,
    new: NewSession,
    /// Defaults of the "new session" box, edited from `[*]`.
    defaults: LaunchDefaults,
    settings_menu: Option<(AgentCli, Menu)>,
    /// Folders picked with `[d]`, offered next to the projects.
    folders: Vec<String>,
    /// Focus the brief on the next frame.
    focus_brief: bool,
    /// What was selected when the draft opened, to go back on `[esc]`.
    before_draft: Selection,
    /// Drafts and last sent text of each conversation's field.
    drafts: Drafts,
    /// The images attached to each draft of `drafts`.
    draft_images: HashMap<String, Vec<images::Attached>>,
    pictures: images::Pictures,
    /// Open tasks of each director session, from the last snapshot.
    directors: BTreeMap<String, Vec<TaskId>>,
    /// What the selected session's body shows: terminal or monitor.
    body: SessionBody,
    /// The director monitor's task picker is open.
    task_menu: bool,
    /// Imported projects from the daemon (ADR-0014); `None` from a daemon
    /// that does not know them (the tree then groups every session).
    projects: Option<Vec<ProjectInfo>>,
    projects_error: Option<String>,
    /// The last order of the tree refused, shown at its top.
    tree_refused: Option<String>,
    /// The drag of a project in the tree, and the tree's scroll.
    reorder: reorder::Reorder,
    tree_scroll: ScrollHandle,
    /// The open context menu, and the names being changed.
    context_menu: Option<context_menu::ContextMenu>,
    renames: rename::Renames,
    /// Archived sessions, newest first, the ones being archived or restored,
    /// and the restored one to select once its CLI lists it.
    archived: Vec<ArchivedSession>,
    archiving: HashSet<String>,
    coming_back: Option<String>,
    /// The sessions that are no longer active (ADR-0025).
    history: history::HistoryUi,
    /// Sizes of the panes the user resized.
    panes: titan_agent::panes::PaneSizes,
    /// What the selected project shows.
    project_body: ProjectBody,
    /// Open the preselected session's monitor once it appears (screenshots).
    demo_body: bool,
    /// The `--settings` of the Claude Code hooks, from the daemon's `hello`.
    claude_settings: Option<String>,
    /// titan-agent's hook in the user's Claude Code settings (ADR-0024),
    /// or why it could not be read or changed.
    claude_hook: Option<Result<GlobalHook, String>>,
    /// The field gave up the focus (Escape): the window keeps it.
    blur_composer: bool,
    /// Real session of each launch, from the last snapshot (it can arrive
    /// before the launch's own answer).
    resolved: HashMap<String, String>,
    /// Every request that waits for the user (daemon's `requests`).
    requests: Vec<PendingRequest>,
    /// Open team tasks and CLI quotas, from the last snapshot.
    teams: Vec<TeamTask>,
    quotas: Vec<Quota>,
    /// Terminals alive in the daemon, from the last snapshot.
    daemon_terminals: Vec<TerminalRef>,
    /// The chat shown (one at a time).
    chat: Option<chat_view::ChatUi>,
    /// The text field of the chats (one draft per session).
    chat_composer: Entity<Composer>,
    /// `/` menu of each session, once asked.
    menu_cache: HashMap<String, Vec<titan_agent_core::chat::MenuEntry>>,
    /// A role's thread opened from the monitor that the daemon does not list.
    role_session: Option<Session>,
    _chat_events: Subscription,
    monitor_tab: MonitorTab,
    /// Time window of the monitor's lanes, in seconds.
    lane_window_s: i64,
    /// Window width, for views that place things in pixels.
    viewport_w: f32,
    /// The narrow layout's state (`app/narrow.rs`).
    narrow: narrow::NarrowUi,
    /// The updater of the daemon and the `[^]` notice.
    update: update_notice::UpdateUi,
    _composer_events: Subscription,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

impl MainView {
    pub fn new(
        client: DaemonClient,
        incoming: UnboundedReceiver<Incoming>,
        cx: &mut Context<Self>,
    ) -> MainView {
        cx.spawn(async move |this, cx| {
            let mut incoming = incoming;
            while let Some(message) = incoming.next().await {
                if this
                    .update(cx, |view, cx| view.receive(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this
                    .update(cx, |view, cx| {
                        view.now_ms = now_ms();
                        view.history_tick();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        // The monitor moves (dots, lanes, spinner) and the marker of a
        // session that works blinks: redraw often, and only then.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if this
                    .update(cx, |view, cx| {
                        if view.monitor_animating() || view.pulsing() {
                            view.now_ms = now_ms();
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let preselect = std::env::var("TITAN_AGENT_SELECT").ok();
        let defaults = crate::config::load();
        let brief = cx.new(|cx| {
            let mut input = Composer::new(
                "Escribe el encargo. titan-agent no lo completa ni lo reescribe.",
                cx,
            );
            // Screenshots only: text typed beforehand by a person, shown in
            // the field. It is never launched without a click.
            if let Ok(text) = std::env::var("TITAN_AGENT_DEMO_BRIEF") {
                input.set_text(&text.replace("\\n", "\n"));
            }
            input
        });
        let chat_composer = cx.new(|cx| {
            Composer::new(
                "escribe… · / comandos · @ ficheros · shift+enter nueva línea",
                cx,
            )
        });
        let chat_events =
            cx.subscribe(
                &chat_composer,
                |this, field, event: &ComposerEvent, cx| match event {
                    ComposerEvent::Attach(images) => this.attach_images(&field, images.clone(), cx),
                    ComposerEvent::Changed => {
                        this.chat_input_changed(cx);
                        cx.notify();
                    }
                    ComposerEvent::Submit => {
                        if this.narrow.nav.editor.is_some() {
                            this.editor_send(cx);
                        } else {
                            this.chat_submit(cx);
                        }
                    }
                    ComposerEvent::Blurred => {
                        this.field_blurred(cx);
                        cx.notify();
                    }
                    ComposerEvent::MenuKey(key) => this.chat_menu_key(*key, cx),
                },
            );
        let composer_events =
            cx.subscribe(
                &brief,
                |this, field, event: &ComposerEvent, cx| match event {
                    ComposerEvent::Attach(images) => this.attach_images(&field, images.clone(), cx),
                    ComposerEvent::Changed => {
                        this.new.error = None;
                        cx.notify();
                    }
                    ComposerEvent::Submit => this.launch(cx),
                    ComposerEvent::Blurred => this.field_blurred(cx),
                    ComposerEvent::MenuKey(_) => {}
                },
            );
        // Screenshots only: image files (separated by `:`) attached to the
        // field of the chat, or to the draft's, once the window is up.
        if let Ok(files) = std::env::var("TITAN_AGENT_DEMO_IMAGES") {
            let draft = std::env::var("TITAN_AGENT_NEW").is_ok();
            let images = files.split(':').map(|f| images::Source::File(f.into()));
            let images: Vec<_> = images.collect();
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(1200))
                    .await;
                let _ = this.update(cx, |this: &mut Self, cx| {
                    let field = if draft {
                        &this.new.brief
                    } else {
                        &this.chat_composer
                    };
                    this.attach_images(&field.clone(), images, cx);
                });
            })
            .detach();
        }
        let demo_menu = match std::env::var("TITAN_AGENT_DEMO_MENU").as_deref() {
            Ok("agent") => Some(Menu::Agent),
            Ok("model") => Some(Menu::Model),
            Ok("effort") => Some(Menu::Effort),
            Ok("permission") => Some(Menu::Permission),
            Ok("project") => Some(Menu::Project),
            _ => None,
        };
        // Screenshots only: the director's monitor of the preselected
        // session (`TITAN_AGENT_BODY=monitor`) and its task picker open.
        let demo_body = std::env::var("TITAN_AGENT_BODY").as_deref() == Ok("monitor");
        let task_menu = std::env::var("TITAN_AGENT_DEMO_MENU").as_deref() == Ok("task");
        MainView {
            client,
            connected: false,
            status: Some("conectando con titan-agentd…".into()),
            sessions: Vec::new(),
            sources: Vec::new(),
            selection: if std::env::var("TITAN_AGENT_NEW").is_ok() {
                Selection::New
            } else if std::env::var("TITAN_AGENT_SETTINGS").is_ok() {
                Selection::Settings
            } else {
                Selection::None
            },
            filter: std::env::var("TITAN_AGENT_FILTER").unwrap_or_default(),
            filter_focus: cx.focus_handle(),
            terminals: HashMap::new(),
            pending: HashMap::new(),
            notice: None,
            now_ms: now_ms(),
            home: std::env::var("HOME").ok(),
            preselect,
            focus_terminal: false,
            focus: cx.focus_handle(),
            new: NewSession {
                brief,
                form: defaults.clone(),
                folder: std::env::var("TITAN_AGENT_FOLDER").ok(),
                menu: demo_menu,
                launching: false,
                sent: None,
                // Screenshots only: how a refused launch looks.
                error: std::env::var("TITAN_AGENT_DEMO_ERROR").ok(),
            },
            defaults,
            settings_menu: None,
            folders: Vec::new(),
            focus_brief: true,
            before_draft: Selection::None,
            drafts: Drafts::default(),
            draft_images: HashMap::new(),
            pictures: HashMap::new(),
            directors: BTreeMap::new(),
            body: SessionBody::Terminal,
            projects: None,
            projects_error: None,
            tree_refused: None,
            reorder: Default::default(),
            tree_scroll: ScrollHandle::new(),
            context_menu: None,
            renames: Default::default(),
            archived: Vec::new(),
            archiving: HashSet::new(),
            history: history::HistoryUi::new(cx),
            coming_back: None,
            panes: crate::config::load_panes(),
            project_body: ProjectBody::Summary,
            demo_body,
            claude_settings: None,
            claude_hook: None,
            task_menu,
            blur_composer: false,
            resolved: HashMap::new(),
            requests: Vec::new(),
            teams: Vec::new(),
            quotas: Vec::new(),
            daemon_terminals: Vec::new(),
            chat: None,
            chat_composer,
            menu_cache: HashMap::new(),
            role_session: None,
            _chat_events: chat_events,
            monitor_tab: MonitorTab::from_env(),
            lane_window_s: monitor::LANE_WINDOWS[0],
            viewport_w: 1440.,
            narrow: narrow::NarrowUi::new(cx),
            update: update_notice::UpdateUi::new(),
            _composer_events: composer_events,
        }
    }

    fn receive(&mut self, incoming: Incoming, cx: &mut Context<Self>) {
        match incoming {
            Incoming::Connected => {
                self.connected = true;
                self.status = None;
                self.chat_connection();
                // A new connection has no terminals attached: attach again
                // the ones that were open.
                let open: Vec<String> = self
                    .terminals
                    .iter()
                    .filter(|(_, view)| view.read(cx).ended.is_none())
                    .map(|(key, _)| key.clone())
                    .collect();
                for key in open {
                    self.attach(&key, cx);
                }
            }
            Incoming::Disconnected(reason) => {
                self.update.connection += 1;
                self.chat_connection();
                self.images_lost(cx);
                self.connected = false;
                self.renames_lost();
                self.archiving.clear();
                self.history.lost();
                self.status = Some(reason);
                // The answer will never come: say so instead of waiting, and
                // never send it again on our own.
                let before = self.pending.len();
                self.pending.retain(|_, p| !matches!(p, Pending::Launch));
                if self.new.launching || self.pending.len() != before {
                    self.new.launching = false;
                    self.new.sent = None;
                    self.new.error = Some(
                        "se perdió la conexión con titan-agentd: no se sabe si la sesión llegó a lanzarse; mira el árbol antes de repetir"
                            .into(),
                    );
                }
            }
            Incoming::Message(message) => self.message(message, cx),
        }
        cx.notify();
    }

    fn attach(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(view) = self.terminals.get(key) {
            let id = view.update(cx, |view, _| view.attach());
            self.pending.insert(id, Pending::Attach(key.to_string()));
        }
    }

    fn select_session(
        &mut self,
        key: String,
        mut window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if self.selection != Selection::Session(key.clone()) {
            self.forget_pictures(window.as_deref_mut(), cx);
        }
        // Another session (or the director's own row, from its monitor)
        // starts on its conversation: the chat where there is one.
        let agent = self
            .shown_session(&key)
            .map(|s| s.agent)
            .unwrap_or(AgentCli::Codex);
        self.body = default_body(agent);
        if self.body != SessionBody::Chat {
            self.close_chat();
        }
        let draft = self.drafts.draft(&key).to_string();
        let last = self.drafts.last_sent(&key).map(str::to_string);
        let images = self.draft_images.get(&key).cloned().unwrap_or_default();
        self.chat_composer.update(cx, |composer, cx| {
            composer.set_text(&draft);
            composer.attached = images;
            composer.last_sent = last;
            composer.menu = false;
            cx.notify();
        });
        self.task_menu = false;
        self.selection = Selection::Session(key.clone());
        self.notice = None;
        let attachable = self
            .sessions
            .iter()
            .any(|s| s.key == key && s.attach.is_some());
        if attachable && !self.terminals.contains_key(&key) {
            let client = self.client.clone();
            let session = key.clone();
            let view = cx.new(|cx| TerminalView::new(session, client, cx));
            self.terminals.insert(key.clone(), view);
            self.attach(&key, cx);
        }
        // The field of the chat, or the terminal (on the next paint when
        // there is no window at hand).
        let chat = self.body == SessionBody::Chat;
        match (window, self.terminals.get(&key)) {
            (Some(window), _) if chat => {
                let handle = self.chat_composer.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
            (Some(window), Some(view)) => {
                let handle = view.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
            (None, _) if chat => self.focus_terminal = true,
            (None, Some(_)) => self.focus_terminal = true,
            _ => {}
        }
        cx.notify();
    }

    fn reopen(&mut self, key: &str, cx: &mut Context<Self>) {
        self.attach(key, cx);
        cx.notify();
    }

    fn root_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if self.is_narrow() {
            if keystroke.modifiers.control && keystroke.key == "n" {
                self.open_tab(titan_agent::narrow::Tab::New, window, cx);
            } else if keystroke.key == "escape" {
                self.narrow_escape(window, cx);
            }
        } else if keystroke.modifiers.control && keystroke.key == "n" {
            self.open_new(window, cx);
        } else if keystroke.key == "f2" {
            if let Selection::Session(key) = self.selection.clone() {
                self.start_rename(&key, window, cx);
            }
        } else if keystroke.key == "escape" && self.new.menu.is_some() {
            self.new.menu = None;
            cx.notify();
        } else if keystroke.key == "escape" && self.task_menu {
            self.task_menu = false;
            cx.notify();
        } else if keystroke.key == "escape" && self.selection == Selection::New {
            self.close_draft(cx);
        } else if keystroke.key == "escape" && self.update_cancel() {
            cx.notify();
        } else if keystroke.key == "/" && self.focus_history_search(window, cx) {
            cx.stop_propagation();
        }
    }

    /// A project's header: its summary.
    fn select_project(&mut self, root: String) {
        self.selection = Selection::Project(root);
        self.project_body = ProjectBody::Summary;
        self.notice = None;
    }

    fn session(&self, key: &str) -> Option<&Session> {
        self.sessions.iter().find(|s| s.key == key)
    }

    fn center(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.selection.clone() {
            Selection::Session(key) => match self.shown_session(&key) {
                Some(session) => self.session_view(&session, window, cx).into_any_element(),
                None => placeholder(
                    "La sesión ya no aparece",
                    vec!["Puede que haya terminado. Elige otra en el árbol.".into()],
                )
                .into_any_element(),
            },
            Selection::Project(root) => match self.project_body.clone() {
                ProjectBody::Summary => self.summary_view(&root, window, cx).into_any_element(),
                ProjectBody::Monitor(task) => {
                    self.project_monitor(&root, &task, cx).into_any_element()
                }
            },
            Selection::New => self.draft_view(window, cx).into_any_element(),
            Selection::Settings => self.settings_view(cx).into_any_element(),
            Selection::None => placeholder(
                "Elige una sesión",
                vec![
                    "Su terminal aparece aquí y lo que escribes va directo al CLI oficial.".into(),
                    "Pulsa un proyecto para ver su resumen, con sus equipos y sesiones.".into(),
                ],
            )
            .into_any_element(),
        }
    }
}

impl reorder::ReorderHost for MainView {
    fn reorder(&mut self) -> &mut reorder::Reorder {
        &mut self.reorder
    }
}

impl splitter::SplitHost for MainView {
    fn pane_sizes(&mut self) -> &mut titan_agent::panes::PaneSizes {
        &mut self.panes
    }

    fn panes_changed(&mut self) {
        if let Err(error) = crate::config::save_panes(&self.panes) {
            self.tree_refused = Some(format!(
                "no se ha guardado el tamaño de los paneles: {error}"
            ));
        }
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_w = f32::from(window.viewport_size().width);
        self.settle_layout(window, cx);
        if self.focus_terminal {
            self.focus_terminal = false;
            if self.body == SessionBody::Chat {
                let handle = self.chat_composer.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            } else if let Selection::Session(key) = &self.selection
                && let Some(view) = self.terminals.get(key)
            {
                let handle = view.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
        }
        if std::mem::take(&mut self.blur_composer) {
            self.focus.focus(window, cx);
        }
        if self.focus_brief && self.selection == Selection::New {
            self.focus_brief = false;
            let handle = self.new.brief.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        }
        let narrow = self.is_narrow();
        let (header, body) = if narrow {
            (None, self.narrow_body(window, cx))
        } else {
            let nav = self.nav(window, cx);
            let center = self.center(window, cx);
            let body = div().flex().flex_grow_1().min_h(px(0.)).child(nav).child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_w(px(0.))
                    .child(center),
            );
            (Some(self.header(cx)), body)
        };
        div()
            .id("main")
            .key_context("Main")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::root_key))
            // Escape cancels a drag before the focused field or terminal
            // sees the key.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.context_menu.is_some() {
                    this.context_menu_key(event, window, cx);
                } else if event.keystroke.key == "escape" && cx.stop_active_drag(window) {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _: &MouseDownEvent, _, _| {}),
            )
            .size_full()
            .flex()
            .flex_col()
            .bg(color(theme::CANVAS))
            .text_color(color(theme::BODY))
            .font_family(theme::FONT)
            .font_features(gpui::FontFeatures::disable_ligatures())
            .text_size(px(14.))
            .children(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .child(body),
            )
            .children(self.context_menu_layer(cx))
    }
}
