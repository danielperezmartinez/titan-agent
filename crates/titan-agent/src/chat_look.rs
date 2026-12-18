//! The look of each CLI in the conversation (docs/Decisiones visuales/
//! Conversación con el aspecto de cada CLI.md): its marks, and which blocks
//! are shown. Claude Code shows every step; Codex folds its activity in one
//! line («▸ 7 acciones · …») and, once a turn is over, all its work in
//! another («▸ Trabajó 4m 8s»). Pure: the view only paints this.

use std::collections::HashSet;

use titan_agent_core::chat::codex::ASKED;
use titan_agent_core::chat::{ChatItem, ChatItemKind, ChatRequest};
use titan_agent_core::session::AgentCli;

/// The marks of a CLI.
#[derive(Debug, PartialEq, Eq)]
pub struct Look {
    /// Before the user's messages.
    pub user: &'static str,
    /// Before the agent's text and its tools.
    pub agent: &'static str,
    /// Before what a tool gives.
    pub output: &'static str,
    pub thinking: &'static str,
    pub working: &'static str,
    pub working_text: &'static str,
    /// The name of a change of files.
    pub edits: &'static str,
    /// Commands as in a shell, with how they ended under them.
    pub shell: bool,
    /// The activity goes folded in one line.
    pub folds: bool,
}

const CLAUDE: Look = Look {
    user: "❯",
    agent: "●",
    output: "⎿",
    thinking: "✻",
    working: "✻",
    working_text: "trabajando…",
    edits: "Edita",
    shell: false,
    folds: false,
};

const CODEX: Look = Look {
    user: "›",
    agent: "•",
    output: "",
    thinking: "•",
    working: "•",
    working_text: "Trabajando",
    edits: "Editó",
    shell: true,
    folds: true,
};

impl Look {
    pub fn of(agent: AgentCli) -> &'static Look {
        match agent {
            AgentCli::ClaudeCode => &CLAUDE,
            AgentCli::Codex => &CODEX,
        }
    }

    /// The files of a change, after [`Look::edits`].
    pub fn edited(&self, paths: &str) -> String {
        if self.shell {
            format!(" {paths}")
        } else {
            format!("({paths})")
        }
    }
}

/// A stretch of activity shown as one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub id: String,
    pub title: String,
    /// When the turn ended (Unix seconds), if it is a whole turn.
    pub at: Option<i64>,
    /// The places of its items.
    pub items: Vec<usize>,
}

/// One block of the conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// The item in that place; `inside`: of an open fold.
    Item {
        at: usize,
        inside: bool,
    },
    Fold(Fold),
}

impl Row {
    pub fn id<'a>(&'a self, items: &'a [ChatItem]) -> &'a str {
        match self {
            Row::Item { at, .. } => &items[*at].id,
            Row::Fold(fold) => &fold.id,
        }
    }
}

/// The blocks of `items` with `look`. A question that still waits is not
/// one: it is shown as a request. `open`: the folds that are open.
pub fn look_rows(
    look: &Look,
    items: &[ChatItem],
    requests: &[ChatRequest],
    open: &HashSet<String>,
) -> Vec<Row> {
    if !look.folds {
        return crate::chat::rows(items)
            .into_iter()
            .map(|at| Row::Item { at, inside: false })
            .collect();
    }
    let waits = |item: &ChatItem| {
        requests
            .iter()
            .any(|r| r.id.strip_prefix(ASKED) == Some(item.id.as_str()))
    };
    let mut rows = Vec::new();
    for row in folded(items) {
        match row {
            Row::Item { at, .. } if waits(&items[at]) => {}
            Row::Fold(fold) if open.contains(&fold.id) => {
                let inner = fold.items.clone();
                rows.push(Row::Fold(fold));
                rows.extend(inner.into_iter().map(|at| Row::Item { at, inside: true }));
            }
            row => rows.push(row),
        }
    }
    rows
}

/// The ids of every fold of `items`.
pub fn fold_ids(items: &[ChatItem]) -> Vec<String> {
    folded(items)
        .into_iter()
        .filter_map(|row| match row {
            Row::Fold(fold) => Some(fold.id),
            Row::Item { .. } => None,
        })
        .collect()
}

/// The items as Codex shows them, every fold closed.
fn folded(items: &[ChatItem]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    while start < items.len() {
        let turn = &items[start].turn;
        let len = items[start..]
            .iter()
            .take_while(|item| item.turn == *turn)
            .count();
        turn_rows(items, start..start + len, &mut rows);
        start += len;
    }
    rows
}

fn turn_rows(items: &[ChatItem], turn: std::ops::Range<usize>, rows: &mut Vec<Row>) {
    let last =
        |wanted: fn(&ChatItemKind) -> bool| turn.clone().rev().find(|at| wanted(&items[*at].kind));
    let end = last(|kind| matches!(kind, ChatItemKind::TurnEnd { error: None, .. }));
    let answer = last(|kind| matches!(kind, ChatItemKind::Agent { .. }));
    let asked = last(|kind| matches!(kind, ChatItemKind::Asked { .. }));
    let from = last(|kind| matches!(kind, ChatItemKind::User { .. })).map_or(turn.start, |u| u + 1);
    if let (Some(end), Some(answer), None) = (end, answer, asked)
        && from < answer
    {
        let work: Vec<usize> = (from..answer).filter(|at| !silent(&items[*at])).collect();
        if !work.is_empty() {
            group_rows(items, turn.start..from, rows);
            rows.push(Row::Fold(turn_fold(items, work, &items[end])));
            rows.extend(
                (answer..turn.end)
                    .filter(|at| *at != end && !silent(&items[*at]))
                    .map(|at| Row::Item { at, inside: false }),
            );
            return;
        }
    }
    group_rows(items, turn, rows);
}

/// Each stretch of activity in a fold, and the rest as it is.
fn group_rows(items: &[ChatItem], range: std::ops::Range<usize>, rows: &mut Vec<Row>) {
    let mut group: Vec<usize> = Vec::new();
    let flush = |group: &mut Vec<usize>, rows: &mut Vec<Row>| {
        let group = std::mem::take(group);
        let calls: Vec<&ChatItem> = group
            .iter()
            .map(|at| &items[*at])
            .filter(|item| !matches!(item.kind, ChatItemKind::Reasoning { .. }))
            .collect();
        let Some(line) = calls.last().and_then(|item| activity_line(item)) else {
            rows.extend(group.into_iter().map(|at| Row::Item { at, inside: false }));
            return;
        };
        rows.push(Row::Fold(Fold {
            id: format!("fold-{}", items[group[0]].id),
            title: format!("{} · {line}", actions(calls.len())),
            at: None,
            items: group,
        }));
    };
    for at in range {
        match &items[at].kind {
            _ if silent(&items[at]) => {}
            ChatItemKind::Command { .. }
            | ChatItemKind::Activity { .. }
            | ChatItemKind::Reasoning { .. } => group.push(at),
            _ => {
                flush(&mut group, rows);
                rows.push(Row::Item { at, inside: false });
            }
        }
    }
    flush(&mut group, rows);
}

/// A reasoning without a summary says nothing.
fn silent(item: &ChatItem) -> bool {
    matches!(&item.kind, ChatItemKind::Reasoning { text } if text.trim().is_empty())
}

fn actions(count: usize) -> String {
    match count {
        1 => "1 acción".into(),
        n => format!("{n} acciones"),
    }
}

fn turn_fold(items: &[ChatItem], work: Vec<usize>, end: &ChatItem) -> Fold {
    let (time, at) = match &end.kind {
        ChatItemKind::TurnEnd {
            duration_ms, at, ..
        } => (*duration_ms, *at),
        _ => (None, None),
    };
    let mut title = match time {
        Some(ms) => format!("Trabajó {}", took(ms)),
        None => "Trabajó".to_string(),
    };
    let calls = work
        .iter()
        .filter(|at| activity_line(&items[**at]).is_some())
        .count();
    if calls > 0 {
        title.push_str(&format!(" · {}", actions(calls)));
    }
    let files: HashSet<&String> = work
        .iter()
        .filter_map(|at| match &items[*at].kind {
            ChatItemKind::FileChange { paths, .. } => Some(paths),
            _ => None,
        })
        .flatten()
        .collect();
    match files.len() {
        0 => {}
        1 => title.push_str(" · editó 1 fichero"),
        n => title.push_str(&format!(" · editó {n} ficheros")),
    }
    Fold {
        id: format!("turn-{}", end.turn),
        title,
        at,
        items: work,
    }
}

/// What an item did, in one line; `None` when it is not something done.
fn activity_line(item: &ChatItem) -> Option<String> {
    let first = |text: &str| text.lines().next().unwrap_or_default().to_string();
    let failed = match &item.kind {
        ChatItemKind::Command { exit_code, .. } => exit_code.is_some_and(|code| code != 0),
        ChatItemKind::Activity { failed, .. } => *failed,
        _ => false,
    };
    let line = match &item.kind {
        ChatItemKind::Command { command, .. } if item.done => {
            format!("Ejecutó {}", first(command))
        }
        ChatItemKind::Command { command, .. } => format!("Ejecutando {}", first(command)),
        ChatItemKind::Activity { label, what, .. } => {
            format!("{label} {}", first(what)).trim_end().to_string()
        }
        ChatItemKind::FileChange { paths, .. } => format!("Editó {}", paths.join(", ")),
        _ => return None,
    };
    Some(if failed {
        format!("{line} · falló")
    } else {
        line
    })
}

/// How long something took, to the second: `21s`, `4m 8s`, `1h 2m`.
pub fn took(ms: u64) -> String {
    let seconds = ms / 1000;
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, s) => format!("{s}s"),
        (0, m, s) => format!("{m}m {s}s"),
        (h, m, _) => format!("{h}h {m}m"),
    }
}

/// [`took`], with what a command needs under a minute: `186ms`, `2.1s`.
pub fn took_exact(ms: u64) -> String {
    match ms {
        0..1000 => format!("{ms}ms"),
        1000..60_000 => format!("{}.{}s", ms / 1000, ms % 1000 / 100),
        _ => took(ms),
    }
}
