//! What Claude Code asks the user, by its `PermissionRequest` hook
//! (docs/Decisiones/ADR-0020): kept here for each session, with its chat
//! open or not, until somebody answers. Claude Code shows its dialog in the
//! terminal meanwhile, and the first answer wins. It does not end the hook
//! when that is the terminal's: the session list, where the dialog is gone,
//! tells. Nothing here decides alone.

use std::time::{Duration, Instant};

use serde_json::Value;
use titan_agent_core::chat::claude::hooks::{
    GlobalHook, global_hook, hook_output, hook_request, with_global_hook,
};
use titan_agent_core::chat::{ChatAnswer, ChatRequest};
use titan_agent_core::protocol::{ClaudeHookResult, Event, HookResult, ServerMessage};

use super::{Hub, State, send_to};

/// How old a request is before the session list is believed: the list may
/// have been read just before its dialog opened.
const SETTLE: Duration = Duration::from_secs(5);

/// A hook waiting for the user.
pub(super) struct Waiting {
    session: String,
    request: ChatRequest,
    input: Value,
    /// The hooks that asked it, as (client, request of the protocol to
    /// answer). More than one when the same dialog runs two of titan-agent's
    /// hooks: the session's own and the one of the user's settings
    /// (ADR-0024). One answer goes to all.
    askers: Vec<(u64, u64)>,
    at: Instant,
}

impl Waiting {
    pub(super) fn session(&self) -> &str {
        &self.session
    }

    pub(super) fn request(&self) -> &ChatRequest {
        &self.request
    }

    /// `client` went away: whether some hook still waits for this.
    pub(super) fn forget(&mut self, client: u64) -> bool {
        self.askers.retain(|(c, _)| *c != client);
        !self.askers.is_empty()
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
            // The same dialog through a second hook: answered with the first.
            if let Some(same) = state
                .hooks
                .iter_mut()
                .find(|w| w.session == session && w.input == input)
            {
                same.askers.push((client, id));
                return;
            }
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
                askers: vec![(client, id)],
                at: Instant::now(),
            });
            super::inbox::broadcast(&mut state);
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
        super::inbox::broadcast(&mut state);
        for (client, id) in waiting.askers {
            send_to(
                &state,
                client,
                ServerMessage::result(
                    id,
                    &HookResult {
                        output: output.clone(),
                    },
                ),
            );
        }
        Ok(())
    }
}

impl Hub {
    /// The `claude_hook` request: titan-agent's hook in the user's Claude
    /// Code settings (ADR-0024), read or changed.
    pub(super) fn claude_hook(&self, client: u64, id: Option<u64>, enable: Option<bool>) {
        let answer = self.global_hook(enable);
        let Some(id) = id else { return };
        let state = self.lock();
        let message = match answer {
            Ok(hook) => ServerMessage::result(id, &ClaudeHookResult { state: hook }),
            Err((code, text)) => ServerMessage::error(id, code, text),
        };
        send_to(&state, client, message);
    }

    fn global_hook(&self, enable: Option<bool>) -> Result<GlobalHook, (&'static str, String)> {
        let unsupported = |text: &str| ("unsupported", text.to_string());
        let command = self
            .config
            .hook_command
            .as_deref()
            .ok_or_else(|| unsupported("este daemon no tiene orden de hook"))?;
        let home = self
            .config
            .home
            .as_deref()
            .ok_or_else(|| unsupported("no se sabe cuál es la carpeta personal"))?;
        let path = home.join(".claude").join("settings.json");
        // A link stays a link: what changes is the file it points to.
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        let config = |text: String| ("config_error", text);
        let settings = match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str::<Value>(&text)
                .map_err(|e| config(format!("{} no es JSON válido: {e}", path.display())))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
            Err(e) => return Err(config(format!("no se pudo leer {}: {e}", path.display()))),
        };
        let Some(enable) = enable else {
            return Ok(global_hook(&settings, command));
        };
        let changed = with_global_hook(settings, enable.then_some(command)).map_err(config)?;
        let text = serde_json::to_string_pretty(&changed).map_err(|e| config(e.to_string()))?;
        write_atomic(&path, &format!("{text}\n"))
            .map_err(|e| config(format!("no se pudo escribir {}: {e}", path.display())))?;
        Ok(global_hook(&changed, command))
    }
}

/// Writes `text` to a file next to `path` and puts it in its place, so the
/// settings are never left half written.
fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".titan-agent.tmp");
    let temp = std::path::PathBuf::from(temp);
    std::fs::write(&temp, text)?;
    // Same permissions as before (the file may be private).
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&temp, meta.permissions());
    }
    std::fs::rename(&temp, path)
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
    if !gone.is_empty() {
        super::inbox::broadcast(state);
    }
    for waiting in gone {
        for (client, id) in waiting.askers {
            no_decision(state, client, id);
        }
    }
}

fn no_decision(state: &State, client: u64, id: u64) {
    send_to(
        state,
        client,
        ServerMessage::result(id, &HookResult { output: None }),
    );
}
