//! The interface's own settings files: the defaults of the "new session" box,
//! changed from `[*]`, and the sizes of the panes. It never reads any file of the agent CLIs.

use std::path::PathBuf;

use titan_agent::panes::PaneSizes;
use titan_agent_core::launch::LaunchDefaults;

/// `file` (`defaults.json`, `panes.json`) in the settings folder of this channel:
/// `$XDG_CONFIG_HOME/titan-agent/` (or `titan-agent-canary/`, ADR-0015), or
/// `~/.config/…`. `TITAN_AGENT_CONFIG_DIR` overrides the folder (tests and
/// screenshots).
fn path(file: &str) -> Option<PathBuf> {
    let dir = titan_agent_core::update::config_dir(
        std::env::var("TITAN_AGENT_CONFIG_DIR").ok().as_deref(),
        std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )?;
    Some(dir.join(file))
}

fn read(file: &str) -> Option<String> {
    std::fs::read_to_string(path(file)?).ok()
}

fn write(file: &str, text: String) -> Result<(), String> {
    let path = path(file).ok_or("no hay carpeta de configuración")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    std::fs::write(&path, text + "\n").map_err(|error| error.to_string())
}

pub fn load_panes() -> PaneSizes {
    read("panes.json")
        .map(|text| PaneSizes::parse(&text))
        .unwrap_or_default()
}

pub fn save_panes(panes: &PaneSizes) -> Result<(), String> {
    write("panes.json", panes.to_json())
}

pub fn load() -> LaunchDefaults {
    read("defaults.json")
        .map(|text| LaunchDefaults::parse(&text))
        .unwrap_or_default()
}

pub fn save(defaults: &LaunchDefaults) -> Result<(), String> {
    let text = serde_json::to_string_pretty(defaults).map_err(|error| error.to_string())?;
    write("defaults.json", text)
}
