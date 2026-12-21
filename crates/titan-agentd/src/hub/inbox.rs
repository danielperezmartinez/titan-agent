//! Every request that waits for the user, of every session: the `requests`
//! event, for the inbox of the narrow window (docs/Decisiones visuales/
//! Ventana estrecha con pestañas abajo y bandeja de peticiones.md). The
//! hooks of Claude Code wait here whether their chat is open or not
//! (ADR-0020); the requests of an open chat come from the last state its
//! worker sent. Nothing here answers: it only lists.

use std::collections::{HashMap, HashSet};

use titan_agent_core::chat::ChatRequest;
use titan_agent_core::protocol::{Event, PendingRequest, ServerMessage, encode_line};

use super::{State, now_ms};

/// What the inbox remembers between two lists.
#[derive(Default)]
pub(super) struct Inbox {
    /// The requests of the last state of each open chat.
    chats: HashMap<String, Vec<ChatRequest>>,
    /// When each request was first seen, by (session, request id).
    since: HashMap<(String, String), i64>,
    /// The last line sent, to send only changes.
    last: String,
}

impl Inbox {
    /// The last state of an open chat named these requests.
    pub(super) fn chat_state(&mut self, session: &str, requests: &[ChatRequest]) {
        self.chats.insert(session.to_string(), requests.to_vec());
    }
}

/// Every waiting request, oldest first.
fn pending(state: &mut State) -> Vec<PendingRequest> {
    let mut seen = HashSet::new();
    let mut found: Vec<(String, ChatRequest)> = Vec::new();
    let hooks = state.hooks.iter().map(|w| (w.session(), w.request()));
    let chats = state
        .inbox
        .chats
        .iter()
        .filter(|(session, _)| state.chats.contains_key(*session))
        .flat_map(|(session, requests)| requests.iter().map(move |r| (session.as_str(), r)));
    for (session, request) in hooks.chain(chats) {
        if seen.insert((session.to_string(), request.id.clone())) {
            found.push((session.to_string(), request.clone()));
        }
    }
    let now = now_ms();
    let inbox = &mut state.inbox;
    inbox.since.retain(|key, _| seen.contains(key));
    let mut list: Vec<PendingRequest> = found
        .into_iter()
        .map(|(session, request)| {
            let since_ms = *inbox
                .since
                .entry((session.clone(), request.id.clone()))
                .or_insert(now);
            PendingRequest {
                session,
                request,
                since_ms,
            }
        })
        .collect();
    list.sort_by(|a, b| {
        (a.since_ms, &a.session, &a.request.id).cmp(&(b.since_ms, &b.session, &b.request.id))
    });
    list
}

fn line(state: &mut State) -> String {
    let requests = pending(state);
    encode_line(&ServerMessage::Event(Event::Requests { requests }))
}

#[cfg(test)]
impl State {
    /// The last list sent (or that would have been sent).
    pub(super) fn inbox_line(&self) -> String {
        self.inbox.last.clone()
    }
}

/// Sends the list to every subscribed client if it changed.
pub(super) fn broadcast(state: &mut State) {
    // A chat that closed is forgotten.
    let open: HashSet<String> = state.chats.keys().cloned().collect();
    state
        .inbox
        .chats
        .retain(|session, _| open.contains(session));
    let line = line(state);
    if line == state.inbox.last {
        return;
    }
    for client in state.clients.values().filter(|c| c.subscribed) {
        let _ = client.tx.send(line.clone());
    }
    state.inbox.last = line;
}

/// Sends the list to a client that just subscribed (and to the others if
/// it changed meanwhile).
pub(super) fn send_to_new(state: &mut State, client: u64) {
    let line = line(state);
    if line != state.inbox.last {
        broadcast(state);
        return;
    }
    if let Some(c) = state.clients.get(&client) {
        let _ = c.tx.send(line);
    }
}
