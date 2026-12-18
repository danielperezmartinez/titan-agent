//! The chat of a Claude Code session from a hand-written transcript, and
//! the hooks (docs/Decisiones/ADR-0012 §3). Invented data only.

use std::collections::BTreeMap;

use serde_json::json;
use titan_agent_core::chat::claude::ClaudeChat;
use titan_agent_core::chat::claude::hooks::{
    claude_menu, hook_output, hook_request, hook_settings, skill_front,
};
use titan_agent_core::chat::{ChatAnswer, ChatItemKind, MenuAction, PlanStatus, RequestKind};
use titan_agent_core::images::with_images;

const TRANSCRIPT: &str = r#"{"type":"permission-mode","permissionMode":"default"}
{"type":"user","uuid":"u1","message":{"role":"user","content":"Crea notas.txt con una lista"}}
{"type":"attachment","attachment":{"type":"skill_listing"}}
{"type":"assistant","uuid":"a1","message":{"model":"claude-sample","content":[{"type":"thinking","thinking":"","signature":"x"}]}}
{"type":"assistant","uuid":"a2","message":{"model":"claude-sample","content":[{"type":"tool_use","id":"tool-1","name":"Bash","input":{"command":"ls","description":"Lista"}}]}}
{"type":"user","uuid":"r1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tool-1","content":"a.txt","is_error":false}]}}
{"type":"assistant","uuid":"a3","message":{"model":"claude-sample","content":[{"type":"tool_use","id":"tool-2","name":"Write","input":{"file_path":"/w/notas.txt","content":"pan\nleche"}}]}}
{"type":"assistant","uuid":"a4","message":{"model":"claude-sample","content":[{"type":"tool_use","id":"tool-3","name":"TodoWrite","input":{"todos":[{"content":"Escribir","status":"completed"},{"content":"Revisar","status":"in_progress"}]}}]}}
{"type":"assistant","uuid":"a5","message":{"model":"claude-sample","content":[{"type":"text","text":"Hecho: **notas.txt**."}]}}
{"type":"system","subtype":"turn_duration","durationMs":1200}
"#;

#[test]
fn a_transcript_becomes_the_conversation() {
    let mut chat = ClaudeChat::new();
    for line in TRANSCRIPT.lines() {
        chat.feed(line);
    }
    assert!(chat.recognized());
    assert!(!chat.turn_open());
    assert_eq!(chat.model(), Some("claude-sample"));
    let kinds: Vec<&ChatItemKind> = chat.items().iter().map(|i| &i.kind).collect();
    assert_eq!(kinds.len(), 6, "{kinds:?}");
    assert!(
        matches!(kinds[0], ChatItemKind::User { text, .. } if text == "Crea notas.txt con una lista")
    );
    assert!(matches!(kinds[1], ChatItemKind::Reasoning { .. }));
    assert!(
        matches!(kinds[2], ChatItemKind::Command { command, exit_code: Some(0), output: Some(out), .. }
            if command == "ls" && out == "a.txt")
    );
    match kinds[3] {
        ChatItemKind::FileChange { paths, diff } => {
            assert_eq!(paths, &["/w/notas.txt"]);
            assert!(diff.contains("+pan\n+leche"), "{diff}");
        }
        other => panic!("{other:?}"),
    }
    match kinds[4] {
        ChatItemKind::Plan { steps } => {
            assert_eq!(steps[0].status, PlanStatus::Completed);
            assert_eq!(steps[1].status, PlanStatus::InProgress);
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(kinds[5], ChatItemKind::Agent { text } if text == "Hecho: **notas.txt**."));
    // Every item belongs to the prompt's turn.
    assert!(chat.items().iter().all(|i| i.turn == "u1"));
    assert_eq!(chat.prompts("Crea notas.txt con una lista "), 1);
}

#[test]
fn a_result_updates_its_command_and_a_prompt_opens_a_turn() {
    let mut chat = ClaudeChat::new();
    chat.feed(r#"{"type":"user","uuid":"u1","message":{"content":"hola"}}"#);
    assert!(chat.turn_open());
    let started = chat.feed(
        r#"{"type":"assistant","uuid":"a1","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"false"}}]}}"#,
    );
    assert_eq!(started.len(), 1);
    assert!(!started[0].done);
    let finished = chat.feed(
        r#"{"type":"user","uuid":"r1","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"","is_error":true}]}}"#,
    );
    assert_eq!(finished.len(), 1);
    assert!(finished[0].done);
    assert!(matches!(
        finished[0].kind,
        ChatItemKind::Command {
            exit_code: Some(1),
            ..
        }
    ));
}

#[test]
fn an_unknown_format_is_said_and_meta_lines_are_skipped() {
    let mut chat = ClaudeChat::new();
    assert!(chat.recognized(), "an empty transcript is fine");
    chat.feed(r#"{"kind":"message","body":"otro formato"}"#);
    chat.feed("not json");
    assert!(!chat.recognized());
    let mut chat = ClaudeChat::new();
    chat.feed(
        r#"{"type":"user","isMeta":true,"uuid":"m","message":{"content":"<local-command>"}}"#,
    );
    assert!(chat.recognized());
    assert!(chat.items().is_empty());
}

fn permission(tool: &str, input: serde_json::Value) -> serde_json::Value {
    json!({"session_id": "s-1", "cwd": "/w", "hook_event_name": "PermissionRequest",
           "tool_name": tool, "tool_input": input,
           "permission_suggestions": [{"type": "addRules", "rules": [{"toolName": tool}]}]})
}

#[test]
fn permission_hooks_are_requests_and_answers_are_decisions() {
    let input = permission(
        "Bash",
        json!({"command": "rm a.txt", "description": "Borra"}),
    );
    let (session, kind) = hook_request(&input).unwrap();
    assert_eq!(session, "s-1");
    assert!(
        matches!(&kind, RequestKind::Command { command, reason: Some(r), .. }
        if command == "rm a.txt" && r == "Borra")
    );
    let allow = hook_output(&input, &ChatAnswer::Allow { session: false })
        .unwrap()
        .unwrap();
    assert_eq!(
        allow["hookSpecificOutput"]["decision"],
        json!({"behavior": "allow"})
    );
    let session = hook_output(&input, &ChatAnswer::Allow { session: true })
        .unwrap()
        .unwrap();
    assert_eq!(
        session["hookSpecificOutput"]["decision"]["updatedPermissions"][0]["type"],
        "addRules"
    );
    let cancel = hook_output(&input, &ChatAnswer::Cancel).unwrap().unwrap();
    assert_eq!(cancel["hookSpecificOutput"]["decision"]["behavior"], "deny");
    assert_eq!(cancel["hookSpecificOutput"]["decision"]["interrupt"], true);
    assert!(hook_output(&input, &ChatAnswer::Reject { reason: "x".into() }).is_err());

    let edit = permission(
        "Edit",
        json!({"file_path": "/w/a.rs", "old_string": "a", "new_string": "b"}),
    );
    assert!(matches!(hook_request(&edit).unwrap().1,
        RequestKind::Files { paths, diff, .. } if paths == ["/w/a.rs"] && diff.contains("-a\n+b")));
    // The hook of older sessions that runs before the dialog never waits.
    let mut early = permission("ExitPlanMode", json!({"plan": "p"}));
    early["hook_event_name"] = json!("PreToolUse");
    assert!(hook_request(&early).is_none());
}

#[test]
fn questions_are_answered_by_their_text() {
    let input = json!({"session_id": "s-1", "hook_event_name": "PermissionRequest",
        "tool_name": "AskUserQuestion", "tool_input": {"questions": [
            {"question": "¿Qué color?", "header": "Color", "multiSelect": false,
             "options": [{"label": "Rojo", "description": "cálido"},
                         {"label": "Azul", "description": "frío"}]}]}});
    let RequestKind::Question { questions } = hook_request(&input).unwrap().1 else {
        panic!("a question");
    };
    assert_eq!(questions[0].id, "¿Qué color?");
    assert_eq!(questions[0].options[1].label, "Azul");
    assert!(!questions[0].multi);
    let answers = BTreeMap::from([("¿Qué color?".to_string(), "Azul".to_string())]);
    let out = hook_output(&input, &ChatAnswer::Answers { answers })
        .unwrap()
        .unwrap();
    let specific = &out["hookSpecificOutput"]["decision"];
    assert_eq!(specific["behavior"], "allow");
    assert_eq!(specific["updatedInput"]["answers"]["¿Qué color?"], "Azul");
    assert_eq!(
        specific["updatedInput"]["questions"][0]["header"], "Color",
        "the rest of the input stays"
    );
}

#[test]
fn a_plan_is_rejected_with_a_reason_or_left_to_the_terminal() {
    let input = json!({"session_id": "s-1", "hook_event_name": "PermissionRequest",
        "tool_name": "ExitPlanMode", "tool_input": {"plan": "1. Paso"}});
    assert!(
        matches!(hook_request(&input).unwrap().1, RequestKind::Plan { plan } if plan == "1. Paso")
    );
    let out = hook_output(
        &input,
        &ChatAnswer::Reject {
            reason: " Hazlo más corto ".into(),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(out["hookSpecificOutput"]["decision"]["behavior"], "deny");
    assert_eq!(
        out["hookSpecificOutput"]["decision"]["message"],
        "Hazlo más corto"
    );
    assert_eq!(hook_output(&input, &ChatAnswer::Terminal).unwrap(), None);
    assert!(
        hook_output(
            &input,
            &ChatAnswer::Reject {
                reason: "  ".into()
            }
        )
        .is_err()
    );
}

#[test]
fn settings_menu_and_skills() {
    let settings: serde_json::Value =
        serde_json::from_str(&hook_settings("'/bin/titan-agentd' hook --socket '/s'")).unwrap();
    let hook = &settings["hooks"]["PermissionRequest"][0]["hooks"][0];
    assert_eq!(hook["command"], "'/bin/titan-agentd' hook --socket '/s'");
    assert!(settings["hooks"]["PreToolUse"].is_null());
    let menu = claude_menu(&[("equipo".into(), "Dirige el equipo".into())]);
    assert!(menu.iter().any(|e| e.label == "/compact"
        && matches!(&e.action, MenuAction::Terminal { text } if text == "/compact")));
    let skill = menu.iter().find(|e| e.group == "skills").unwrap();
    assert!(matches!(&skill.action, MenuAction::Insert { text } if text == "equipo "));
    assert_eq!(
        skill_front("---\nname: equipo\ndescription: \"Dirige\"\n---\n# Equipo"),
        Some(("equipo".into(), "Dirige".into()))
    );
    assert_eq!(skill_front("# sin front matter"), None);
}

#[test]
fn messages_taken_in_the_middle_of_a_turn_and_notices() {
    let mut chat = ClaudeChat::new();
    chat.feed(r#"{"type":"user","uuid":"u1","message":{"content":"hola"}}"#);
    chat.feed(r#"{"type":"queue-operation","operation":"enqueue","content":"y adiós"}"#);
    chat.feed(
        r#"{"type":"queue-operation","operation":"enqueue","content":"<task-notification>x</task-notification>"}"#,
    );
    let queue = chat.queue();
    assert_eq!(queue.len(), 1, "only the user's: {queue:?}");
    assert_eq!(queue[0].text, "y adiós");
    assert_eq!(
        chat.prompts("y adiós"),
        1,
        "in the queue it already arrived"
    );
    chat.feed(
        r#"{"type":"queue-operation","operation":"remove","content":"y adiós","reason":"absorbed_mid_turn"}"#,
    );
    let taken = chat.feed(
        r#"{"type":"attachment","attachment":{"type":"queued_command","prompt":"y adiós","source_uuid":"q1"}}"#,
    );
    assert!(chat.queue().is_empty());
    assert!(matches!(&taken[0].kind, ChatItemKind::User { text, .. } if text == "y adiós"));
    assert_eq!(taken[0].turn, "u1");

    let note = chat.feed(
        r#"{"type":"user","uuid":"n1","message":{"content":"<task-notification>\n<summary>Tarea lista</summary>\n</task-notification>"}}"#,
    );
    assert!(matches!(&note[0].kind, ChatItemKind::Note { text } if text == "Tarea lista"));
    let command = chat.feed(
        r#"{"type":"user","uuid":"n2","message":{"content":"<command-name>/model</command-name>\n<command-args>opus</command-args>"}}"#,
    );
    assert!(matches!(&command[0].kind, ChatItemKind::User { text, .. } if text == "/model opus"));
    chat.feed(
        r#"{"type":"user","uuid":"n3","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#,
    );
    assert!(!chat.turn_open());
}

#[test]
fn command_output_is_plain_text() {
    use titan_agent_core::chat::clip_output;
    assert_eq!(
        clip_output("\n\u{1b}[32mok\u{1b}[0m\r\n\tdos\n\n").as_deref(),
        Some("ok\n    dos")
    );
    assert_eq!(clip_output(" \n"), None);
}

#[test]
fn the_images_of_a_message_come_out_of_its_text() {
    let name = format!("{}.png", "a1".repeat(32));
    let files = [format!("/datos/images/{name}")];
    let sent = with_images("mira esto", &files);
    let user = |text: &str| ChatItemKind::User {
        text: text.into(),
        images: vec![name.clone()],
    };
    let mut chat = ClaudeChat::new();
    let mut feed = |entry: serde_json::Value| chat.feed(&entry.to_string());
    let taken = feed(json!({"type": "user", "uuid": "u", "message": {"content": sent}}));
    assert_eq!(taken[0].kind, user("mira esto"));
    // Only the image, taken in the middle of a turn.
    let alone = with_images("", &files);
    let absorbed = feed(json!({"type": "attachment",
        "attachment": {"type": "queued_command", "prompt": alone}}));
    assert_eq!(absorbed[0].kind, user(""));
    // Pasted in the terminal: it comes inside, and no file is known.
    let pasted = feed(json!({"type": "user", "uuid": "p", "message": {"content": [
        {"type": "text", "text": "[Image #1] ¿y esta?"},
        {"type": "image", "source": {"type": "base64", "data": "AAAA"}}]}}));
    assert_eq!(
        pasted[0].kind,
        ChatItemKind::User {
            text: "[Image #1] ¿y esta?".into(),
            images: vec![String::new()]
        }
    );
    feed(json!({"type": "queue-operation", "operation": "enqueue", "content": sent}));
    assert_eq!(chat.queue()[0].text, "mira esto [imagen]");
    // The same text without the image is another message.
    assert_eq!((chat.prompts(&sent), chat.prompts("mira esto")), (2, 0));
}

#[test]
fn the_hook_for_every_session_replaces_any_other_titan_agent_hook() {
    use titan_agent_core::chat::claude::hooks::{GlobalHook, global_hook, with_global_hook};
    let ours = "'/opt/canary/current/bin/titan-agentd' hook --socket '/run/canary.sock'";
    let other = "'/opt/stable/current/bin/titan-agentd' hook --socket '/run/stable.sock'";
    let settings = json!({"hooks": {"PermissionRequest": [
        {"matcher": "Bash", "hooks": [{"type": "command", "command": "guard"},
                                      {"type": "command", "command": other}]}]}});
    assert_eq!(global_hook(&settings, ours), GlobalHook::Other);
    let on = with_global_hook(settings.clone(), Some(ours)).unwrap();
    assert_eq!(global_hook(&on, ours), GlobalHook::Ours);
    let groups = on["hooks"]["PermissionRequest"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(
        groups[0]["hooks"],
        json!([{"type": "command", "command": "guard"}])
    );
    assert_eq!(groups[1]["matcher"], "*");
    let off = with_global_hook(on, None).unwrap();
    assert_eq!(global_hook(&off, ours), GlobalHook::Off);
    assert_eq!(
        off,
        json!({"hooks": {"PermissionRequest": [{"matcher": "Bash", "hooks": [
            {"type": "command", "command": "guard"}]}]}})
    );
    assert_eq!(with_global_hook(json!({}), None).unwrap(), json!({}));
    assert!(with_global_hook(json!([1]), Some(ours)).is_err());
}
