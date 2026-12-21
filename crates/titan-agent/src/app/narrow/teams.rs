//! «equipos»: a simple monitor of every open team task
//! (`titan_agent::narrow::team_cards`, of every project while
//! `TEAMS_SCOPE` says so). A card per task: its pressable header (task and
//! round, project and director), the «ahora» strip with who talks to whom,
//! and a row per agent. Then the projects without a team at work, and the
//! last messages between agents. The graph, the lanes and the desk stay in
//! the wide window.

use std::collections::BTreeMap;

use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, Role, SharedString, div, prelude::*, px,
};
use titan_agent::conversation::crumb_name;
use titan_agent::narrow::{TEAMS_SCOPE, Tab, TeamCard, now_line, team_cards};
use titan_agent_core::monitor::Message;
use titan_agent_core::project::project_name;
use titan_agent_core::session::{AgentCli, SessionState};
use titan_agent_core::team::USER;
use titan_agent_core::time::ago;

use crate::theme::{self, color, hairline};

use super::super::widgets::state_mark;
use super::super::{MainView, Selection};
use super::{title, top_bar};

/// Last messages listed under the cards.
const LAST_MESSAGES: usize = 5;

fn cli_color(cli: Option<AgentCli>) -> u32 {
    cli.map_or(theme::BODY, theme::agent_color)
}

impl MainView {
    pub(super) fn teams_tab(&mut self, cx: &mut Context<Self>) -> Div {
        let project = match &self.selection {
            Selection::Session(key) => self.session(key).map(|s| s.project_root.clone()),
            Selection::Project(root) => Some(root.clone()),
            _ => None,
        };
        let cards = team_cards(
            &self.teams,
            &self.sessions,
            TEAMS_SCOPE,
            project.as_deref(),
            self.now_ms,
        );
        let live = cards.len();
        let mut list = div()
            .id("narrow-teams")
            .flex()
            .flex_col()
            .flex_grow_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.narrow.teams_scroll)
            .py(px(4.));
        if cards.is_empty() {
            list = list.child(
                div()
                    .px(px(16.))
                    .pt(px(16.))
                    .text_size(px(13.))
                    .text_color(color(theme::MUTE))
                    .child("ningún equipo trabajando"),
            );
        }
        for card in &cards {
            list = list.child(self.team_card(card, cx));
        }
        list = list.children(self.quiet_projects(&cards));
        let mut last: Vec<&Message> = cards.iter().flat_map(|c| &c.board.messages).collect();
        last.sort_by_key(|m| std::cmp::Reverse(m.at_ms));
        if !last.is_empty() {
            list = list.child(
                div()
                    .px(px(16.))
                    .pt(px(16.))
                    .pb(px(4.))
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child("ÚLTIMOS"),
            );
            for message in last.into_iter().take(LAST_MESSAGES) {
                list = list.child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .px(px(16.))
                        .py(px(4.))
                        .text_size(px(12.))
                        .child(
                            div()
                                .flex_none()
                                .text_color(color(cli_color(message.sender)))
                                .child(format!("{} → {}", message.from, message.to)),
                        )
                        .child(
                            div()
                                .min_w(px(0.))
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_color(color(theme::MUTE))
                                .child(message.text.replace('\n', " ")),
                        ),
                );
            }
        }
        let badge = div()
            .flex()
            .gap(px(6.))
            .px(px(12.))
            .text_size(px(13.))
            .child(
                div()
                    .text_color(color(if live > 0 {
                        theme::SUCCESS
                    } else {
                        theme::MUTE
                    }))
                    .child("[*]"),
            )
            .child(
                div()
                    .text_color(color(theme::MUTE))
                    .child(format!("{live} en vivo")),
            );
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(None, title("equipos"), Vec::new()).child(badge))
            .child(list)
    }

    fn team_card(&self, card: &TeamCard, cx: &mut Context<Self>) -> Div {
        let board = &card.board;
        let round = if board.max_rounds > 0 {
            format!(" · ronda {}/{}", board.round, board.max_rounds)
        } else {
            String::new()
        };
        let director = card.director.clone();
        let header = div()
            .id(SharedString::from(format!(
                "team-{}-{}",
                card.id.folder, card.id.task
            )))
            .role(Role::Button)
            .flex()
            .flex_col()
            .justify_center()
            .min_h(px(52.))
            .px(px(12.))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if let Some(key) = &director {
                    this.narrow_open_session(key, window, cx);
                }
            }))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(color(theme::INK))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(format!("{}{round}", board.task)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child({
                        let project = project_name(&card.project);
                        match &card.director_name {
                            Some(name) => format!("[#] {project} › {}", crumb_name(name, &project)),
                            None => format!("[#] {project}"),
                        }
                    }),
            );
        let cli_of = |id: &str| board.agents.iter().find(|a| a.id == id).and_then(|a| a.cli);
        // Who talks, by the agent's name (opus, sol…) as in the monitor.
        let name_of = |id: &str| {
            board
                .agents
                .iter()
                .find(|a| a.id == id)
                .map_or_else(|| id.to_string(), |a| a.title.clone())
        };
        let now = match now_line(board, self.now_ms) {
            Some(line) => div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_color(color(cli_color(cli_of(&line.from))))
                                .child(name_of(&line.from)),
                        )
                        .child(
                            div()
                                .text_color(color(if line.live {
                                    theme::INK
                                } else {
                                    theme::STONE
                                }))
                                .child(if line.live { "----*--->" } else { "-------->" }),
                        )
                        .child(
                            div()
                                .text_color(color(cli_color(cli_of(&line.to))))
                                .child(name_of(&line.to)),
                        ),
                )
                .child(
                    div()
                        .text_color(color(theme::MUTE))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(line.text.replace('\n', " ")),
                ),
            None => div().text_color(color(theme::MUTE)).child("en silencio"),
        };
        let rows = board.agents.iter().filter(|a| a.id != USER).map(|agent| {
            let target = agent.session.clone();
            let needs = agent.state == SessionState::NeedsYou;
            let since = agent
                .since_ms
                .map(|t| ago(t, self.now_ms))
                .unwrap_or_default();
            div()
                .id(SharedString::from(format!(
                    "team-agent-{}-{}-{}",
                    card.id.folder, card.id.task, agent.id
                )))
                .role(Role::Button)
                .flex()
                .items_center()
                .gap(px(10.))
                .h(px(52.))
                .px(px(12.))
                .border_t_1()
                .border_color(hairline())
                .text_size(px(13.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if needs {
                        this.open_tab(Tab::Inbox, window, cx);
                    } else if let Some(key) = &target {
                        this.narrow_open_session(key, window, cx);
                    }
                }))
                .child(state_mark(agent.state, self.now_ms))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::BOLD)
                        .text_color(color(cli_color(agent.cli)))
                        .child(agent.title.clone()),
                )
                .child(
                    div()
                        .flex_grow_1()
                        .min_w(px(0.))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .text_color(color(theme::MUTE))
                        .child(format!("{} · {}", agent.role, agent.action)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .child(since),
                )
                .into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .mx(px(12.))
            .my(px(6.))
            .border_1()
            .rounded(px(4.))
            .border_color(hairline())
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .mx(px(12.))
                    .mb(px(8.))
                    .px(px(10.))
                    .py(px(8.))
                    .rounded(px(4.))
                    .bg(color(theme::TERMINAL_BG))
                    .text_size(px(12.))
                    .child(now),
            )
            .children(rows)
    }

    /// The projects with live sessions and no team at work, in one line.
    fn quiet_projects(&self, cards: &[TeamCard]) -> Vec<AnyElement> {
        let mut loose: BTreeMap<String, usize> = BTreeMap::new();
        for session in &self.sessions {
            let busy = cards.iter().any(|c| c.project_root == session.project_root);
            if busy || matches!(session.state, SessionState::Finished { .. }) {
                continue;
            }
            *loose.entry(session.project.clone()).or_default() += 1;
        }
        loose
            .into_iter()
            .map(|(project, n)| {
                let word = if n == 1 {
                    "sesión suelta"
                } else {
                    "sesiones sueltas"
                };
                div()
                    .px(px(16.))
                    .py(px(6.))
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(format!("[#] {project} · {n} {word}"))
                    .into_any_element()
            })
            .collect()
    }
}
