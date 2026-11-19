//! The chats of the sessions (docs/Decisiones/ADR-0012): for Codex, one
//! subscribed connection to the shared app-server per open chat, whatever
//! the number of clients that opened it.

use std::sync::Arc;

use titan_agent_core::protocol::Request;

use super::Hub;

impl Hub {
    /// Every `chat_*` request.
    pub(super) fn chat_request(self: &Arc<Self>, client: u64, id: Option<u64>, request: Request) {
        let _ = (client, id, request);
        todo!()
    }
}
