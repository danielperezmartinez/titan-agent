//! One line in the daemon's log (its stderr) per request it receives and per
//! error it answers, so a test by hand leaves a trace of what the window
//! asked for. Never what the user types or writes: `input` and `resize` are
//! not logged (one per key or per frame), and `launch` without its brief or
//! command line.

use std::time::{SystemTime, UNIX_EPOCH};

use titan_agent_core::protocol::{Request, ServerMessage};

/// The log line of a request, or `None` for the ones not logged.
pub fn describe(request: &Request) -> Option<String> {
    Some(match request {
        Request::Hello { protocol, client } => format!("hello {client} (protocolo {protocol})"),
        Request::Subscribe => "subscribe".into(),
        Request::Attach {
            session,
            cols,
            rows,
        } => format!("attach {session} ({cols}x{rows})"),
        Request::Input { .. } | Request::Resize { .. } => return None,
        Request::Detach { terminal } => format!("detach {terminal}"),
        Request::CloseTerminal { terminal } => format!("close_terminal {terminal}"),
        Request::Stop { session } => format!("stop {session}"),
        // Not the name: the user wrote it.
        Request::SessionRename { session, .. } => format!("session_rename {session}"),
        Request::SessionArchive { session, stop } => {
            format!("session_archive {session} (stop {stop})")
        }
        Request::SessionRestore { session } => format!("session_restore {session}"),
        Request::SessionHistory => "session_history".into(),
        Request::SessionResume { session } => format!("session_resume {session}"),
        Request::OpenFolder { session } => format!("open_folder {session}"),
        Request::Launch { token, spec, .. } => {
            format!("launch {:?} {} (token {token})", spec.agent, spec.model)
        }
        Request::Transcript { session } => format!("transcript {session}"),
        Request::UpdateStatus => "update_status".into(),
        Request::UpdateCheck => "update_check".into(),
        Request::UpdateApply { force } => format!("update_apply (force {force})"),
        Request::UpdateSettings { auto } => format!("update_settings (auto {auto})"),
        Request::UpdateDismiss => "update_dismiss".into(),
        Request::ProjectAdd { path } => format!("project_add {path}"),
        Request::ProjectRemove { root } => format!("project_remove {root}"),
        Request::ProjectOpen { root } => format!("project_open {root}"),
        Request::ProjectMove { root, before } => match before {
            Some(before) => format!("project_move {root} before {before}"),
            None => format!("project_move {root} to the end"),
        },
        // Never the text the user writes nor its answers.
        Request::ChatOpen { session } => format!("chat_open {session}"),
        Request::ChatClose { session } => format!("chat_close {session}"),
        Request::ChatSend { session, .. } => format!("chat_send {session}"),
        Request::ImageAdd { data } => format!("image_add ({} bytes en base64)", data.len()),
        Request::ImageGet { name } => format!("image_get {name}"),
        Request::ClaudeHook { enable } => format!("claude_hook (enable {enable:?})"),
        Request::ChatUnqueue { session, .. } => format!("chat_unqueue {session}"),
        Request::ChatInterrupt { session } => format!("chat_interrupt {session}"),
        Request::ChatAnswer {
            session, request, ..
        } => format!("chat_answer {session} {request}"),
        Request::ChatMenu { session } => format!("chat_menu {session}"),
        Request::ChatCommand {
            session, command, ..
        } => format!("chat_command {session} {command}"),
        Request::ChatFiles { session, .. } => format!("chat_files {session}"),
        Request::Hook { input } => format!(
            "hook {} {}",
            input
                .get("hook_event_name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?"),
            input
                .get("tool_name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?")
        ),
    })
}

/// The log line of an answer that is an error, or `None`.
pub fn describe_answer(answer: &ServerMessage) -> Option<String> {
    match answer {
        ServerMessage::Error { id, error } => Some(format!(
            "error {} en la petición {}: {}",
            error.code,
            id.map_or("?".to_string(), |id| id.to_string()),
            error.message
        )),
        _ => None,
    }
}

/// Writes `text` for `client` with the UTC time of day.
pub fn log(client: u64, text: &str) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
        % 86_400;
    eprintln!(
        "{:02}:{:02}:{:02}Z cliente {client}: {text}",
        secs / 3600,
        secs / 60 % 60,
        secs % 60
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use titan_agent_core::launch::LaunchSpec;
    use titan_agent_core::session::AgentCli;

    #[test]
    fn requests_are_described_without_what_the_user_writes() {
        let attach = Request::Attach {
            session: "cl:s1".into(),
            cols: 80,
            rows: 24,
        };
        assert_eq!(describe(&attach).unwrap(), "attach cl:s1 (80x24)");
        let input = Request::Input {
            terminal: "t1".into(),
            data: "c2VjcmV0".into(),
        };
        assert_eq!(describe(&input), None);
        let launch = Request::Launch {
            token: "k1".into(),
            spec: LaunchSpec {
                agent: AgentCli::Codex,
                cwd: "/srv/demo".into(),
                model: "gpt-6.1-sol".into(),
                effort: "high".into(),
                permission: "read-only".into(),
                brief: "private brief".into(),
                settings: None,
                images: Vec::new(),
            },
            command: "codex -- 'private brief'".into(),
        };
        let line = describe(&launch).unwrap();
        assert!(line.starts_with("launch Codex gpt-6.1-sol"), "{line}");
        assert!(!line.contains("private"), "{line}");
        let error = ServerMessage::error(7, "unknown_session", "no existe");
        assert_eq!(
            describe_answer(&error).unwrap(),
            "error unknown_session en la petición 7: no existe"
        );
        assert_eq!(
            describe_answer(&ServerMessage::result(7, &serde_json::json!({}))),
            None
        );
    }
}
