//! The `/` menu of a Codex session and the skills named in a message.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::text_of;
use crate::chat::{MenuAction, MenuEntry};

fn data(result: &Value) -> impl Iterator<Item = &Value> {
    result
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn command(
    label: String,
    description: String,
    group: &str,
    name: &str,
    args: &[(&str, &str)],
) -> MenuEntry {
    MenuEntry {
        label,
        description,
        group: group.to_string(),
        action: MenuAction::Command {
            command: name.to_string(),
            args: args
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect::<BTreeMap<_, _>>(),
        },
    }
}

/// The `/` menu of a Codex session from the results of `model/list`,
/// `collaborationMode/list`, `permissionProfile/list` and `skills/list`.
pub fn codex_menu(
    models: &Value,
    modes: &Value,
    profiles: &Value,
    skills: &Value,
) -> Vec<MenuEntry> {
    let mut entries = vec![command(
        "/compact".into(),
        "resumir la conversación".into(),
        "comandos",
        "compact",
        &[],
    )];
    for mode in data(modes) {
        let id = text_of(mode.get("mode"));
        entries.push(command(
            format!("/{id}"),
            text_of(mode.get("name")),
            "modos",
            "mode",
            &[("mode", &id)],
        ));
    }
    for model in data(models).filter(|m| m.get("hidden") != Some(&Value::Bool(true))) {
        let id = text_of(model.get("id"));
        entries.push(command(
            format!("/model {id}"),
            text_of(model.get("displayName")),
            "modelos",
            "model",
            &[("model", &id)],
        ));
    }
    for profile in data(profiles).filter(|p| p.get("allowed") != Some(&Value::Bool(false))) {
        let id = text_of(profile.get("id"));
        entries.push(command(
            format!("/permisos {}", id.trim_start_matches(':')),
            String::new(),
            "permisos",
            "permissions",
            &[("profile", &id)],
        ));
    }
    let mut seen = Vec::new();
    for skill in skill_list(skills) {
        let name = text_of(skill.get("name"));
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        seen.push(name.clone());
        entries.push(MenuEntry {
            label: format!("${name}"),
            description: text_of(skill.get("description")),
            group: "skills".into(),
            action: MenuAction::Insert {
                text: format!("${name} "),
            },
        });
    }
    entries
}

fn skill_list(skills: &Value) -> impl Iterator<Item = &Value> {
    data(skills).flat_map(|entry| {
        entry
            .get("skills")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    })
}

/// The `skill` input elements for the `$<name>` words of `text` that name
/// a skill of a `skills/list` result: `{"type": "skill", "name", "path"}`,
/// once per skill, in the order they appear.
pub fn skill_inputs(text: &str, skills: &Value) -> Vec<Value> {
    let mut inputs: Vec<Value> = Vec::new();
    for word in text.split_whitespace() {
        let Some(name) = word.strip_prefix('$') else {
            continue;
        };
        if inputs.iter().any(|input| input["name"] == name) {
            continue;
        }
        if let Some(skill) =
            skill_list(skills).find(|s| s.get("name").and_then(Value::as_str) == Some(name))
        {
            inputs.push(json!({"type": "skill", "name": name, "path": text_of(skill.get("path"))}));
        }
    }
    inputs
}
