//! Left column: «Nueva sesión», the filter, the tree of imported projects
//! (with their `+`) and «otras carpetas» (docs/Decisiones/ADR-0014), and the
//! sources that fail. The rows come from
//! `titan_agent_core::tree::project_tree`; the imported projects keep the
//! user's order, changed by dragging their headers (ADR-0017).

use std::rc::Rc;

use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, Role, SharedString, Window, div, prelude::*, px,
};
use titan_agent::conversation::crumb_name;
use titan_agent::panes::{Edge, Pane};
use titan_agent::reorder::{Slot, landing};
use titan_agent_core::protocol::Request;
use titan_agent_core::tree::{NavRow, TreeRow, build_rows, project_tree};

use crate::theme::{self, color, hairline};

use super::reorder::{self, Dragged};
use super::scrollbar::scrollbar;
use super::splitter::splitter;
use super::widgets::{agent_pill, caret, hover_enabled, marked, state_marker};
use super::{MainView, Pending, Selection};

/// The imported projects, as a list that can be reordered.
const PROJECTS: &str = "projects";

/// The column; the conversation keeps 480 px at least.
static COLUMN: Pane = Pane {
    name: "projects",
    default: 340.,
    min: 240.,
    max: 720.,
    rest: 480.,
};

impl MainView {
    pub(super) fn filter_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        match keystroke.key.as_str() {
            "backspace" => {
                if keystroke.modifiers.control {
                    self.filter.clear();
                } else {
                    self.filter.pop();
                }
            }
            "escape" => {
                self.filter.clear();
                self.focus.focus(window, cx);
            }
            "enter" | "tab" => {}
            _ if keystroke.modifiers.control || keystroke.modifiers.platform => return,
            _ => match &keystroke.key_char {
                Some(text) => self.filter.push_str(text),
                None => return,
            },
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn nav(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_new = self.selection == Selection::New;
        let filter_focused = self.filter_focus.is_focused(window);
        let new_button = div()
            .id("new-session")
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(36.))
            .px(px(12.))
            .border_1()
            .border_color(color(if is_new {
                theme::ACCENT
            } else {
                theme::HAIRLINE_STRONG
            }))
            .rounded(px(4.))
            .bg(color(if is_new {
                theme::SURFACE
            } else {
                theme::SURFACE_ELEVATED
            }))
            .text_color(color(theme::INK))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .role(Role::Button)
            .aria_label("Nueva sesión")
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_new(window, cx);
            }))
            .child("[+]")
            .child(div().flex_grow_1().child("Nueva sesión"))
            .child(
                div()
                    .text_color(color(theme::MUTE))
                    .text_size(px(11.))
                    .font_weight(FontWeight::NORMAL)
                    .child("ctrl+n"),
            );

        let filter_text = if self.filter.is_empty() {
            div()
                .text_color(color(theme::MUTE))
                .child("filtrar por nombre, agente o proyecto")
        } else {
            div()
                .text_color(color(theme::BODY))
                .child(self.filter.clone())
        };
        let filter = div()
            .id("filter")
            .track_focus(&self.filter_focus)
            .on_key_down(cx.listener(Self::filter_key))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .min_h(px(32.))
            .bg(color(theme::SURFACE))
            .rounded(px(4.))
            .border_1()
            .border_color(if filter_focused {
                color(theme::ACCENT)
            } else {
                color(theme::SURFACE)
            })
            .text_size(px(12.))
            .text_color(color(theme::MUTE))
            .cursor_text()
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.filter_focus.focus(window, cx);
                cx.notify();
            }))
            .child("[/]")
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_grow_1()
                    .overflow_hidden()
                    .map(|d| match (filter_focused, self.filter.is_empty()) {
                        (true, false) => d.child(filter_text).child(caret()),
                        (true, true) => d.child(caret()).child(filter_text),
                        (false, _) => d.child(filter_text),
                    }),
            );

        let rows: Vec<NavRow> = match &self.projects {
            Some(projects) => project_tree(&self.sessions, projects, &self.filter),
            // A daemon that does not know imported projects: every session
            // grouped by its project, as before.
            None => build_rows(&self.sessions, &self.filter)
                .into_iter()
                .map(|row| match row {
                    TreeRow::Project {
                        name, root, count, ..
                    } => NavRow::Project {
                        root,
                        name,
                        count,
                        imported: true,
                        missing: false,
                    },
                    TreeRow::Session { key, depth, branch } => {
                        NavRow::Session { key, depth, branch }
                    }
                })
                .collect(),
        };
        // Why the list of projects is not there, or the last import or
        // removal refused: under the title, whatever is selected.
        let projects_problem = self
            .projects_error
            .clone()
            .map(|e| format!("no se puede leer la lista de proyectos: {e}"))
            .or_else(|| self.tree_refused.clone());
        let mut tree = div()
            .id("tree")
            .flex()
            .flex_col()
            .flex_grow_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .pb(px(12.));
        if let Some(problem) = projects_problem {
            tree = tree.child(
                div()
                    .px(px(12.))
                    .pt(px(4.))
                    .text_size(px(11.))
                    .text_color(color(theme::DANGER))
                    .child(format!("[x] {problem}")),
            );
        }
        if rows.is_empty() {
            tree = tree.child(
                div()
                    .px(px(12.))
                    .pt(px(8.))
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(if !self.connected {
                        "sin conexión con titan-agentd".to_string()
                    } else if self.filter.is_empty() {
                        "ningún proyecto: impórtalo con [+] importar".to_string()
                    } else {
                        format!("nada coincide con «{}»", self.filter)
                    }),
            );
        }
        // Each imported project with its sessions is one item of the list.
        let shown: Rc<Vec<String>> = Rc::new(
            rows.iter()
                .filter_map(|row| match row {
                    NavRow::Project {
                        root,
                        imported: true,
                        ..
                    } if self.projects.is_some() => Some(root.clone()),
                    _ => None,
                })
                .collect(),
        );
        let mut rows = rows.into_iter().peekable();
        while let Some(row) = rows.next() {
            let key = match &row {
                NavRow::Project { root, .. } if shown.contains(root) => Some(root.clone()),
                _ => None,
            };
            let first = self.tree_row(row, cx);
            let Some(key) = key else {
                tree = tree.child(first);
                continue;
            };
            let mut block = div().flex().flex_col().flex_none().child(first);
            while let Some(row) =
                rows.next_if(|r| matches!(r, NavRow::Session { .. } | NavRow::Empty { .. }))
            {
                block = block.child(self.tree_row(row, cx));
            }
            tree = tree.child(reorder::item(
                block,
                PROJECTS,
                &key,
                &shown,
                &self.reorder,
                cx,
            ));
        }
        let tree = reorder::area(
            tree,
            PROJECTS,
            &self.tree_scroll,
            &self.reorder,
            |this: &mut MainView, root, slot, _| this.drop_project(root, slot),
            window,
            cx,
        );

        let width = self.panes.size(&COLUMN, self.viewport_w);
        div()
            .relative()
            .w(px(width))
            .flex_none()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(hairline())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(12.))
                    .child(new_button)
                    .child(filter)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pt(px(4.))
                            .text_size(px(12.))
                            .child(
                                div()
                                    .text_color(color(theme::INK))
                                    .font_weight(FontWeight::BOLD)
                                    .child("PROYECTOS"),
                            )
                            .when(self.projects.is_some(), |d| {
                                d.child(
                                    div()
                                        .id("import-project")
                                        .text_color(color(theme::ACCENT))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                            this.pick_import(cx)
                                        }))
                                        .child("[+] importar"),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .child(tree)
                    .child(scrollbar("tree-scrollbar", &self.tree_scroll)),
            )
            .children(self.failing_sources())
            .child(splitter(cx.weak_entity(), &COLUMN, Edge::Right, width))
    }

    /// `[+] importar` of the title: the folder picker, then `project_add`.
    fn pick_import(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Importar una carpeta como proyecto".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let folder = path.to_string_lossy().into_owned();
                let _ = this.update(cx, |view, cx| view.import_project(folder, cx));
            }
        })
        .detach();
    }

    /// A small line under a project: «sin sesiones · [+] nueva» or the
    /// folder that is gone, with its action.
    fn project_note(
        &self,
        id: String,
        marker: (&'static str, u32),
        text: &'static str,
        act: (&'static str, u32),
        on: impl Fn(&mut MainView, &mut Window, &mut Context<MainView>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_h(px(28.))
            .pl(px(24.))
            .pr(px(12.))
            .text_size(px(12.))
            .text_color(color(theme::MUTE))
            .when(!marker.0.is_empty(), |d| {
                d.child(div().text_color(color(marker.1)).child(marker.0))
            })
            .child(text)
            .child("·")
            .child(
                div()
                    .id(SharedString::from(id))
                    .text_color(color(act.1))
                    .cursor_pointer()
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, window, cx| on(this, window, cx)),
                    )
                    .child(act.0),
            )
            .into_any_element()
    }

    fn tree_row(&self, row: NavRow, cx: &mut Context<Self>) -> AnyElement {
        match row {
            NavRow::Others => div()
                .pt(px(16.))
                .px(px(12.))
                .text_size(px(12.))
                .text_color(color(theme::MUTE))
                .child("OTRAS CARPETAS")
                .into_any_element(),
            NavRow::Empty { root } => {
                // A folder that is gone already says so under its header.
                if self
                    .projects
                    .iter()
                    .flatten()
                    .any(|p| p.root == root && p.missing)
                {
                    return div().into_any_element();
                }
                self.project_note(
                    format!("empty:{root}"),
                    ("", theme::MUTE),
                    "sin sesiones",
                    ("[+] nueva", theme::ACCENT),
                    move |this, window, cx| this.open_new_in(root.clone(), window, cx),
                    cx,
                )
            }
            NavRow::Project {
                name,
                root,
                imported,
                missing,
                ..
            } => {
                // A role's thread opened from the monitor (not in the tree)
                // keeps its project marked.
                let selected = self.selection == Selection::Project(root.clone())
                    || matches!(&self.selection, Selection::Session(key)
                    if self.session(key).is_none()
                        && self.role_session.as_ref().is_some_and(|s| {
                            s.key == *key && s.project_root == root
                        }));
                let live = self
                    .sessions
                    .iter()
                    .filter(|s| s.project_root == root && s.state.is_live())
                    .count();
                let group = SharedString::from(format!("pg:{root}"));
                let plus_root = root.clone();
                let import_root = root.clone();
                let remove_root = root.clone();
                let open_root = root.clone();
                let menu_root = root.clone();
                let id = ElementId::Name(SharedString::from(format!("p:{root}")));
                let dragged = (imported && self.projects.is_some()).then(|| Dragged {
                    list: PROJECTS,
                    key: root.clone(),
                    label: format!("[#] {name}").into(),
                });
                let header = div()
                    .id(id)
                    .group(group.clone())
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .w_full()
                    .min_h(px(32.))
                    .mt(px(8.))
                    .px(px(12.))
                    .border_l_2()
                    .border_color(if selected {
                        color(theme::ACCENT)
                    } else {
                        gpui::transparent_black().into()
                    })
                    .when(selected, |d| d.bg(color(theme::SURFACE)))
                    .when(!selected && hover_enabled(), |d| {
                        d.hover(|style| style.bg(color(theme::CANVAS).blend(hairline())))
                    })
                    .text_size(px(12.))
                    .text_color(color(if imported { theme::MUTE } else { theme::STONE }))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select_project(open_root.clone());
                        cx.notify();
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.project_menu(&menu_root, event.position, cx);
                        }),
                    )
                    .child("[#]")
                    .child(
                        div()
                            .flex_shrink(1.)
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(color(match (selected, imported) {
                                (true, _) => theme::INK,
                                (false, true) => theme::BODY,
                                (false, false) => theme::MUTE,
                            }))
                            .font_weight(FontWeight::MEDIUM)
                            .child(name),
                    )
                    .child(div().flex_grow_1().min_w(px(8.)).h(px(1.)).bg(hairline()))
                    // Live sessions, as the summary counts them; a folder
                    // that is gone shows `[!]` in their place.
                    .child(
                        // One column for the counters and the `[!]`.
                        div().flex().flex_none().w(px(24.)).justify_end().map(|d| {
                            if missing {
                                d.text_color(color(theme::WARNING)).child("[!]")
                            } else {
                                d.child(live.to_string())
                            }
                        }),
                    )
                    .map(|d| {
                        if imported {
                            // `+`: the draft with this project, shown on
                            // hover or with the header selected.
                            // A folder that is gone keeps the slot empty,
                            // so its `[!]` lines up with the counters.
                            d.when(missing, |d| d.child(div().flex_none().w(px(22.))))
                                .when(!missing, |d| {
                                    d.child(
                                        div()
                                            .id(SharedString::from(format!("plus:{root}")))
                                            .flex_none()
                                            .px(px(5.))
                                            .border_1()
                                            .rounded(px(4.))
                                            .border_color(hairline())
                                            .text_size(px(12.))
                                            .text_color(color(theme::INK))
                                            .opacity(if selected { 1. } else { 0. })
                                            .when(hover_enabled(), |d| {
                                                d.group_hover(group.clone(), |s| s.opacity(1.))
                                            })
                                            .cursor_pointer()
                                            .on_click(cx.listener(
                                                move |this, _: &ClickEvent, window, cx| {
                                                    cx.stop_propagation();
                                                    this.open_new_in(plus_root.clone(), window, cx)
                                                },
                                            ))
                                            .child("+"),
                                    )
                                })
                        } else {
                            d.child(
                                div()
                                    .id(SharedString::from(format!("import:{root}")))
                                    .flex_none()
                                    .text_color(color(theme::ACCENT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        cx.stop_propagation();
                                        this.import_project(import_root.clone(), cx)
                                    }))
                                    .child("[+] importar"),
                            )
                        }
                    });
                let header = match dragged {
                    Some(item) => reorder::handle(header, item, cx),
                    None => header,
                };
                if !missing {
                    return header.into_any_element();
                }
                div()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(self.project_note(
                        format!("gone:{root}"),
                        ("[!]", theme::WARNING),
                        "carpeta no encontrada",
                        ("[x] quitar", theme::DANGER),
                        move |this, _, cx| this.remove_project(remove_root.clone(), cx),
                        cx,
                    ))
                    .into_any_element()
            }
            NavRow::Session { key, depth, branch } => {
                let Some(session) = self.session(&key) else {
                    return div().into_any_element();
                };
                let selected = self.selection == Selection::Session(key.clone());
                let finished = !session.state.is_live();
                let director = !self.director_tasks(&key).is_empty();
                let agent = theme::agent_color(session.agent);
                let indent = if depth == 0 {
                    12.
                } else {
                    12. + 8. * depth as f32
                };
                let id = ElementId::Name(SharedString::from(format!("s:{key}")));
                let menu_key = key.clone();
                let field = self.renames.field(&key);
                let editing = field.is_some();
                let sent = self.renames.sent(&key);
                let name = sent.unwrap_or(crumb_name(&session.name, &session.project));
                let dim = finished || sent.is_some();
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .w_full()
                    .min_h(px(36.))
                    .pl(px(indent))
                    .pr(px(12.))
                    .border_l_2()
                    .border_color(if selected {
                        color(theme::ACCENT)
                    } else {
                        gpui::transparent_black().into()
                    })
                    .when(selected, |d| d.bg(color(theme::SURFACE)))
                    .when(!selected && hover_enabled(), |d| {
                        d.hover(|style| style.bg(color(theme::CANVAS).blend(hairline())))
                    })
                    .text_size(px(13.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if this.renames.field(&key).is_none() {
                            this.select_session(key.clone(), Some(window), cx);
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.session_menu(&menu_key, event.position, cx);
                        }),
                    )
                    .when(!branch.is_empty(), |d| {
                        d.child(div().text_color(color(theme::STONE)).child(branch))
                    })
                    .child(
                        div()
                            .text_color(color(theme::state_color(session.state)))
                            .child(state_marker(session.state, self.now_ms)),
                    )
                    .child(match field {
                        Some(field) => div().flex_grow_1().min_w(px(0.)).child(field),
                        None => div()
                            .flex_shrink(1.)
                            .min_w(px(0.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(color(if dim { theme::MUTE } else { theme::BODY }))
                            .child(name.to_string()),
                    })
                    .when(director && !editing, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(color(theme::SUCCESS))
                                .child("[*]"),
                        )
                    })
                    .when(!editing, |d| d.child(div().flex_grow_1()))
                    .child(agent_pill(session.agent, session.model.as_deref(), agent))
                    .into_any_element()
            }
        }
    }

    /// The CLIs whose sessions could not be read, at the foot of the column;
    /// nothing when every source answers.
    fn failing_sources(&self) -> Option<Div> {
        let mut failing = self.sources.iter().filter(|s| !s.ok).peekable();
        failing.peek()?;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(12.))
                .border_t_1()
                .border_color(hairline())
                .text_size(px(11.))
                .text_color(color(theme::MUTE))
                .children(failing.map(|s| {
                    let detail = s.detail.as_deref().unwrap_or("sin datos");
                    marked("[x]", theme::DANGER, format!("{}: {detail}", s.agent.tag()))
                })),
        )
    }

    /// A project dropped in its new place: the daemon keeps the order.
    fn drop_project(&mut self, root: &str, slot: &Slot) {
        let all: Vec<String> = self
            .projects
            .iter()
            .flatten()
            .map(|p| p.root.clone())
            .collect();
        if let Some(moved) = landing(&all, root, slot) {
            let id = self.client.request(Request::ProjectMove {
                root: moved.key,
                before: moved.before,
            });
            self.pending.insert(id, Pending::Projects);
        }
    }
}
