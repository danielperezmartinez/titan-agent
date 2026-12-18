//! What the conversation of a session shows (docs/Decisiones visuales/
//! Conversación de sesión y campo de texto común.md): the chat as the daemon
//! sends it, folded from `chat_open` and the `chat_*` events, and the pure
//! rules of how it is painted (status line, prefixes, diff lines, plan
//! markers). The view only paints this.

use std::collections::BTreeMap;

use titan_agent_core::chat::{ChatItem, ChatItemKind, ChatState, ChatStatus, PlanStatus, Question};
use titan_agent_core::protocol::{ChatSnapshot, Event};
use titan_agent_core::session::AgentCli;

/// The chat of one session as the interface keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatView {
    pub session: String,
    /// Oldest first.
    pub items: Vec<ChatItem>,
    pub state: ChatState,
}

impl ChatView {
    /// The chat of a `chat_open` answer.
    pub fn from_snapshot(snapshot: ChatSnapshot) -> ChatView {
        ChatView {
            session: snapshot.session,
            items: snapshot.items,
            state: snapshot.state,
        }
    }

    /// Folds one event: `chat_item` adds the item or replaces the one with
    /// its id (in place), `chat_state` replaces the state and `chat_request`
    /// adds the request to the state's requests if it is not there. Returns
    /// whether the event was for this chat (another session's, or another
    /// kind of event, changes nothing).
    pub fn apply(&mut self, event: &Event) -> bool {
        match event {
            Event::ChatItem { session, item } if *session == self.session => {
                match self.items.iter_mut().find(|old| old.id == item.id) {
                    Some(old) => *old = item.clone(),
                    None => self.items.push(item.clone()),
                }
                true
            }
            Event::ChatState(state) if state.session == self.session => {
                self.state = state.clone();
                true
            }
            Event::ChatRequest { session, request } if *session == self.session => {
                if !self.state.requests.iter().any(|r| r.id == request.id) {
                    self.state.requests.push(request.clone());
                }
                true
            }
            _ => false,
        }
    }
}

/// The status line above the field, by the chat's status:
/// `libre · se envía ya`, `trabajando · irá a la cola`,
/// `te necesita · responde arriba`,
/// `solo lectura: sesión interactiva en otro terminal`,
/// `no se puede leer la conversación con esta versión: usa el terminal`.
pub fn status_line(state: &ChatState) -> &'static str {
    match state.status {
        ChatStatus::Idle => "libre · se envía ya",
        ChatStatus::Working => "trabajando · irá a la cola",
        ChatStatus::Waiting => "te necesita · responde arriba",
        ChatStatus::ReadOnly => "solo lectura: sesión interactiva en otro terminal",
        ChatStatus::Unreadable => {
            "no se puede leer la conversación con esta versión: usa el terminal"
        }
    }
}

/// [`status_line`] for a session of `agent`: Claude Code has no queue of
/// turns (it takes the message in the middle of the one that runs), a
/// session that needs an answer outside the chat says where, and one that
/// cannot be written says why.
pub fn agent_status_line(state: &ChatState, agent: AgentCli) -> String {
    match (state.status, agent) {
        (ChatStatus::Working, AgentCli::ClaudeCode) => {
            "trabajando · puedes escribir: lo lee sin parar".into()
        }
        (ChatStatus::Waiting, _) if state.requests.is_empty() => {
            "te necesita · responde en el terminal ([t])".into()
        }
        // Asked without waiting (Codex): the turn goes on, or is over.
        (ChatStatus::Idle, AgentCli::Codex) if !state.requests.is_empty() => {
            "te pregunta · responde arriba o escribe".into()
        }
        (ChatStatus::Working, AgentCli::Codex) if !state.requests.is_empty() => {
            "trabajando · te pregunta: la respuesta irá a la cola".into()
        }
        (ChatStatus::ReadOnly, _) => match &state.detail {
            Some(why) => format!("solo lectura: {why}"),
            None => status_line(state).into(),
        },
        (ChatStatus::Idle, _) => match &state.detail {
            Some(how) => how.clone(),
            None => status_line(state).into(),
        },
        _ => status_line(state).into(),
    }
}

/// [`field_hint`] for a session of `agent`.
pub fn agent_field_hint(state: &ChatState, name: &str, agent: AgentCli) -> String {
    match (state.status, agent) {
        (ChatStatus::ReadOnly | ChatStatus::Unreadable, _) => {
            "aquí no se puede escribir a esta sesión".into()
        }
        (ChatStatus::Working, AgentCli::ClaudeCode) => {
            format!("escribe a {name}… · lo lee mientras trabaja")
        }
        (ChatStatus::Waiting, AgentCli::ClaudeCode) => {
            format!("escribe a {name}… · se podrá enviar cuando respondas")
        }
        _ => field_hint(state, name),
    }
}

/// Whether Enter sends now: at any moment of the session, but in a dialog
/// of Claude Code, which takes nothing until it is answered.
pub fn can_send(state: &ChatState, agent: AgentCli) -> bool {
    match state.status {
        ChatStatus::Idle | ChatStatus::Working => true,
        ChatStatus::Waiting => agent == AgentCli::Codex,
        ChatStatus::ReadOnly | ChatStatus::Unreadable => false,
    }
}

/// The places, in the chat's items, of those that are painted, oldest
/// first: all but the reasoning without text (Claude Code's) and the one
/// that follows another in the same stretch of the agent's activity.
pub fn rows(items: &[ChatItem]) -> Vec<usize> {
    let mut rows = Vec::new();
    let mut thinking = false;
    for (index, item) in items.iter().enumerate() {
        match &item.kind {
            ChatItemKind::Reasoning { text } => {
                if text.trim().is_empty() || std::mem::replace(&mut thinking, true) {
                    continue;
                }
            }
            ChatItemKind::User { .. } | ChatItemKind::Agent { .. } => thinking = false,
            _ => {}
        }
        rows.push(index);
    }
    rows
}

/// The title of a command as Claude Code writes it: the tool and, between
/// brackets, what it does (`Bash(cargo test)`, `Read(src/main.rs)`); a
/// plain shell command has no tool and goes after a `$`. Folded, only its
/// first two lines.
pub fn command_title(command: &str, tool: Option<&str>, open: bool) -> (String, String) {
    let what = tool
        .and_then(|tool| command.strip_prefix(tool))
        .filter(|rest| rest.is_empty() || rest.starts_with(' '))
        .unwrap_or(command)
        .trim();
    let (mut shown, hidden) = preview(what, 2, open);
    if hidden > 0 {
        shown.push('…');
    }
    match tool {
        Some(tool) if shown.is_empty() => (tool.to_string(), String::new()),
        Some(tool) => (tool.to_string(), format!("({shown})")),
        None => ("$".to_string(), format!(" {shown}")),
    }
}

/// The first `max` lines of `text` and how many are left out; all of them
/// when `open`, or when only one would be left out.
pub fn preview(text: &str, max: usize, open: bool) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    if open || lines.len() <= max + 1 {
        return (lines.join("\n"), 0);
    }
    (lines[..max].join("\n"), lines.len() - max)
}

/// The lines of a diff that say something in the conversation (not its
/// headers) and how many it adds and removes.
pub fn diff_body(diff: &str) -> (Vec<(DiffLine, &str)>, usize, usize) {
    let lines: Vec<(DiffLine, &str)> = diff_lines(diff)
        .into_iter()
        .filter(|(kind, line)| {
            *kind != DiffLine::Header && !(*kind == DiffLine::Hunk && line.trim() == "@@ @@")
        })
        .collect();
    let count = |wanted| lines.iter().filter(|(kind, _)| *kind == wanted).count();
    let (added, removed) = (count(DiffLine::Added), count(DiffLine::Removed));
    (lines, added, removed)
}

/// How a line of a diff is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLine {
    /// `diff --git`, `index`, `---`, `+++`.
    Header,
    /// `@@ … @@`.
    Hunk,
    /// `+…` (not `+++`).
    Added,
    /// `-…` (not `---`).
    Removed,
    Context,
}

/// Each line of `diff` with how it is painted.
pub fn diff_lines(diff: &str) -> Vec<(DiffLine, &str)> {
    diff.lines()
        .map(|line| {
            let kind = if ["diff --git", "index ", "--- ", "+++ "]
                .iter()
                .any(|p| line.starts_with(p))
            {
                DiffLine::Header
            } else if line.starts_with("@@") {
                DiffLine::Hunk
            } else if line.starts_with('+') {
                DiffLine::Added
            } else if line.starts_with('-') {
                DiffLine::Removed
            } else {
                DiffLine::Context
            };
            (kind, line)
        })
        .collect()
}

/// The marker of a plan step: `[ ]` pending, `[>]` in progress, `[ok]` done.
pub fn plan_marker(status: PlanStatus) -> &'static str {
    match status {
        PlanStatus::Pending => "[ ]",
        PlanStatus::InProgress => "[>]",
        PlanStatus::Completed => "[ok]",
    }
}

/// The answers of a question request once every question has a choice
/// (question id → option label or the user's own text, not blank);
/// `None` while one is missing.
pub fn question_answers(
    questions: &[Question],
    chosen: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    questions
        .iter()
        .map(|q| {
            chosen
                .get(&q.id)
                .map(|text| text.trim())
                .filter(|text| !text.is_empty())
                .map(|text| (q.id.clone(), text.to_string()))
        })
        .collect()
}

/// What the user has chosen in one question: options, and their own words
/// while «otra» is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pick {
    pub labels: Vec<String>,
    /// `Some` while «otra» is open: what is written in it.
    pub own: Option<String>,
}

impl Pick {
    /// An option clicked: the only choice, or one more (one less if it was
    /// chosen) in a question of several.
    pub fn option(&mut self, question: &Question, label: &str) {
        if question.multi {
            match self.labels.iter().position(|l| l == label) {
                Some(at) => {
                    self.labels.remove(at);
                }
                None => self.labels.push(label.to_string()),
            }
        } else {
            self.labels = vec![label.to_string()];
            self.own = None;
        }
    }

    /// «otra» clicked: it opens and is the only choice; in a question of
    /// several it is one more, and closes if it was open. Whether it is
    /// open now.
    pub fn other(&mut self, question: &Question) -> bool {
        if question.multi && self.own.is_some() {
            self.own = None;
            return false;
        }
        if !question.multi {
            self.labels.clear();
        }
        self.own.get_or_insert_with(String::new);
        true
    }

    /// Writing the same words as an option does not choose it.
    pub fn chosen(&self, label: &str) -> bool {
        self.labels.iter().any(|l| l == label)
    }

    /// The answer: the options in the question's order, then the user's
    /// own words, joined by `, `; `None` if there is nothing (or only
    /// blank words).
    pub fn answer(&self, question: &Question) -> Option<String> {
        let mut parts: Vec<String> = question
            .options
            .iter()
            .filter(|o| self.chosen(&o.label))
            .map(|o| o.label.clone())
            .collect();
        if let Some(own) = self.own.as_deref().map(str::trim)
            && !own.is_empty()
        {
            parts.push(own.to_string());
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }
}

/// [`question_answers`] from what is picked in each question (question id
/// → pick).
pub fn pick_answers(
    questions: &[Question],
    picks: &BTreeMap<String, Pick>,
) -> Option<BTreeMap<String, String>> {
    let chosen = questions
        .iter()
        .filter_map(|q| Some((q.id.clone(), picks.get(&q.id)?.answer(q)?)))
        .collect();
    question_answers(questions, &chosen)
}

/// The tab shown after a choice in tab `tab` of a request of `count`
/// questions: the next one, and after the last the review before sending
/// (tab `count`). As Claude Code's terminal does.
pub fn next_tab(tab: usize, count: usize) -> usize {
    (tab + 1).min(count)
}

/// The tab of question `n` in a request of several: `[x]` once it has an
/// answer, and its header (or its number, without one).
pub fn tab_label(question: &Question, n: usize, answered: bool) -> String {
    let mark = if answered { "[x]" } else { "[ ]" };
    let name = question.header.trim();
    if name.is_empty() {
        format!("{mark} pregunta {}", n + 1)
    } else {
        format!("{mark} {name}")
    }
}

/// The hint of the text field: who it writes to and when it goes.
pub fn field_hint(state: &ChatState, name: &str) -> String {
    let when = match state.status {
        ChatStatus::Working => "se enviará al acabar el turno",
        ChatStatus::Waiting => "se enviará cuando respondas",
        _ => "/ comandos · @ ficheros · shift+enter nueva línea",
    };
    format!("escribe a {name}… · {when}")
}
/// The names of the images of an item ([`titan_agent_core::images`]).
pub fn images(item: &ChatItem) -> &[String] {
    match &item.kind {
        ChatItemKind::User { images, .. } => images,
        _ => &[],
    }
}
