//! What Claude Code asks the user, by its `PermissionRequest` hook
//! (docs/Decisiones/ADR-0020): kept here for each session, with its chat
//! open or not, until somebody answers. Claude Code shows its dialog in the
//! terminal meanwhile, and the first answer wins. It does not end the hook
//! when that is the terminal's: the session list, where the dialog is gone,
//! tells. Nothing here decides alone.

use std::time::{Duration, Instant};

use serde_json::Value;
use titan_agent_core::chat::claude::hooks::{hook_output, hook_request};
use titan_agent_core::chat::{ChatAnswer, ChatRequest};
use titan_agent_core::protocol::{Event, HookResult, ServerMessage};

use super::{Hub, State, send_to};

/// How old a request is before the session list is believed: the list may
/// have been read just before its dialog opened.
const SETTLE: Duration = Duration::from_secs(5);

/// A hook waiting for the user.
pub(super) struct Waiting {
    session: String,
    request: ChatRequest,
    input: Value,
    client: u64,
    /// The request of the protocol to answer.
    id: u64,
    at: Instant,
}

impl Waiting {
    pub(super) fn is_of(&self, client: u64) -> bool {
        self.client == client
    }
}

impl Hub {
    /// The `hook` request: answered when the user decides.
    pub(super) fn hook(&self, client: u64, id: Option<u64>, input: Value) {
        let Some(id) = id else { return };
        let Some((session, kind)) = hook_request(&input) else {
            no_decision(&self.lock(), client, id);
            return;
        };
        let session = format!("cl:{session}");
        let request = {
            let mut state = self.lock();
            state.next_hook += 1;
            let request = ChatRequest {
                id: format!("hook-{}", state.next_hook),
                turn: String::new(),
                kind,
            };
            state.hooks.push(Waiting {
                session: session.clone(),
                request: request.clone(),
                input,
                client,
                id,
                at: Instant::now(),
            });
            request
        };
        self.chat_broadcast(&session.clone(), Event::ChatRequest { session, request });
    }

    /// What waits for the user in `session`, oldest first.
    pub(super) fn hook_requests(&self, session: &str) -> Vec<ChatRequest> {
        self.lock()
            .hooks
            .iter()
            .filter(|w| w.session == session)
            .map(|w| w.request.clone())
            .collect()
    }

    pub(super) fn answer_hook(
        &self,
        session: &str,
        request: &str,
        answer: &ChatAnswer,
    ) -> Result<(), super::chat::Failure> {
        let mut state = self.lock();
        let index = state
            .hooks
            .iter()
            .position(|w| w.session == session && w.request.id == request)
            .ok_or_else(|| {
                (
                    "request_gone",
                    format!("la petición {request} ya no espera"),
                )
            })?;
        let output =
            hook_output(&state.hooks[index].input, answer).map_err(|e| ("bad_request", e))?;
        let waiting = state.hooks.remove(index);
        send_to(
            &state,
            waiting.client,
            ServerMessage::result(waiting.id, &HookResult { output }),
        );
        Ok(())
    }
}

/// After reading the sessions of Claude Code: the requests of a session
/// without a dialog were answered in the terminal.
pub(super) fn settle(state: &mut State) {
    let (gone, kept) = std::mem::take(&mut state.hooks)
        .into_iter()
        .partition(|w: &Waiting| {
            w.at.elapsed() >= SETTLE && state.claude.iter().any(|s| s.key == w.session && !s.dialog)
        });
    state.hooks = kept;
    let gone: Vec<Waiting> = gone;
    for waiting in gone {
        no_decision(state, waiting.client, waiting.id);
    }
}

fn no_decision(state: &State, client: u64, id: u64) {
    send_to(
        state,
        client,
        ServerMessage::result(id, &HookResult { output: None }),
    );
}
