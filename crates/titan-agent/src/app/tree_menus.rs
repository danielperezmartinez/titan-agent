//! What the context menus of the tree offer for a session and a project.
//! Only what can be done with that one.

use gpui::{ClipboardItem, Context, Pixels, Point};
use titan_agent::conversation::{SessionBody, crumb_name, default_body};
use titan_agent_core::protocol::Request;

use super::archive::can_archive;
use super::context_menu::ContextAction;
use super::rename::can_rename;
use super::{MainView, Pending};

impl MainView {
    pub(super) fn session_menu(&mut self, key: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(session) = self.session(key).cloned() else {
            return;
        };
        let mut actions = Vec::new();
        if default_body(session.agent) == SessionBody::Chat {
            let key = session.key.clone();
            actions.push(ContextAction::new(
                "[>]",
                "abrir el chat",
                move |this, window, cx| {
                    this.select_session(key.clone(), Some(window), cx);
                },
            ));
        }
        if session.attach.is_some() {
            let key = session.key.clone();
            actions.push(ContextAction::new(
                "[t]",
                "abrir el terminal",
                move |this, window, cx| {
                    this.select_session(key.clone(), Some(window), cx);
                    this.body = SessionBody::Terminal;
                    this.ensure_terminal(cx);
                    this.focus_terminal = true;
                },
            ));
        }
        if !self.director_tasks(&session.key).is_empty() {
            let key = session.key.clone();
            actions.push(ContextAction::new(
                "[m]",
                "ver su monitor",
                move |this, window, cx| {
                    this.select_session(key.clone(), Some(window), cx);
                    this.toggle_monitor(&key, cx);
                },
            ));
        }
        if can_rename(&session) {
            let key = session.key.clone();
            actions.push(
                ContextAction::new("[~]", "renombrar", move |this, window, cx| {
                    this.start_rename(&key, window, cx);
                })
                .hint("f2"),
            );
        }
        if !session.cwd.is_empty() {
            let key = session.key.clone();
            actions.push(ContextAction::new(
                "[d]",
                "abrir su carpeta",
                move |this, _, _| {
                    let id = this.client.request(Request::OpenFolder {
                        session: key.clone(),
                    });
                    this.pending.insert(id, Pending::TreeOpen);
                },
            ));
        }
        if let Some(command) = session.attach.clone() {
            actions.push(ContextAction::new(
                "[c]",
                "copiar su comando",
                move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(command.join(" ")));
                },
            ));
        }
        if can_archive(&session) {
            let key = session.key.clone();
            actions.push(ContextAction::new("[a]", "archivar", move |this, _, cx| {
                this.ask_archive(&key, at, cx);
            }));
        }
        if session.stoppable {
            let key = session.key.clone();
            actions.push(
                ContextAction::new("[x]", "detener", move |this, _, _| {
                    let id = this.client.request(Request::Stop {
                        session: key.clone(),
                    });
                    this.pending.insert(id, Pending::TreeOpen);
                })
                .danger(),
            );
        }
        let title = crumb_name(&session.name, &session.project).to_string();
        self.open_context_menu(at, title, actions, cx);
    }

    pub(super) fn project_menu(&mut self, root: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        let known = self
            .projects
            .as_ref()
            .map(|all| all.iter().find(|p| p.root == root).map(|p| p.missing));
        let missing = matches!(known, Some(Some(true)));
        let mut actions = Vec::new();
        if !missing {
            let new = root.to_string();
            actions.push(ContextAction::new(
                "[+]",
                "nueva sesión",
                move |this, window, cx| {
                    this.open_new_in(new.clone(), window, cx);
                },
            ));
        }
        let summary = root.to_string();
        actions.push(ContextAction::new(
            "[>]",
            "ver el resumen",
            move |this, _, _| {
                this.select_project(summary.clone());
            },
        ));
        if !missing {
            let open = root.to_string();
            actions.push(ContextAction::new(
                "[d]",
                "abrir su carpeta",
                move |this, _, _| {
                    let id = this
                        .client
                        .request(Request::ProjectOpen { root: open.clone() });
                    this.pending.insert(id, Pending::TreeOpen);
                },
            ));
        }
        let path = root.to_string();
        actions.push(ContextAction::new(
            "[c]",
            "copiar la ruta",
            move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
            },
        ));
        match known {
            Some(Some(_)) => {
                let remove = root.to_string();
                actions.push(
                    ContextAction::new("[x]", "quitar de la lista", move |this, _, cx| {
                        this.remove_project(remove.clone(), cx);
                    })
                    .danger(),
                );
            }
            Some(None) => {
                let import = root.to_string();
                actions.push(ContextAction::new("[#]", "importar", move |this, _, cx| {
                    this.import_project(import.clone(), cx);
                }));
            }
            // A daemon that does not know imported projects.
            None => {}
        }
        let name = titan_agent_core::project::project_name(root);
        self.open_context_menu(at, name, actions, cx);
    }
}
