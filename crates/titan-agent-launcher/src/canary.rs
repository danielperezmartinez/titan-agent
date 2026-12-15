//! The local canary's install (docs/Decisiones/ADR-0015, §3 and §4): each
//! `install` adds a numbered build in `builds/<n>` and points `current` at
//! it, `anterior` goes back one build, and the first start copies the
//! stable app's settings. `scripts/canary.sh` builds the bundle and runs
//! `install`; the running canary sees the new `current` and offers to
//! restart.

use std::path::{Path, PathBuf};

use titan_agent_core::channel::{CHANNEL, Channel};
use titan_agent_core::projects::PROJECTS_FILE;
use titan_agent_core::update::canary::{
    BUILD_INFO, BUILDS_DIR, BuildInfo, build_of_link, builds_to_remove, next_build, parse_build,
    previous_build,
};
use titan_agent_core::update::config_dir_of;

use crate::install::{
    bundle_dir, check_bundle, command, copy_file, copy_tree, home, link, write_desktop_entry,
    write_file,
};
use crate::launch::point_current_at;

/// Settings files copied from the stable app on the canary's first start:
/// the defaults of «nueva sesión» and the imported projects. Not
/// `update.json`: the canary has no updater of its own.
const SHARED_SETTINGS: [&str; 2] = ["defaults.json", PROJECTS_FILE];

pub fn install() -> Result<(), String> {
    let bundle = bundle_dir()?;
    check_bundle(&bundle)?;
    let info_path = bundle.join(BUILD_INFO);
    let mut info: BuildInfo = std::fs::read(&info_path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or_else(|| {
            format!(
                "falta {} o no se entiende: la canary se instala con scripts/canary.sh",
                info_path.display()
            )
        })?;
    let root = crate::install_dir()?;
    let builds = root.join(BUILDS_DIR);
    std::fs::create_dir_all(&builds).map_err(|e| format!("{}: {e}", builds.display()))?;
    // scripts/canary.sh installs one build at a time (it holds a lock); if
    // two raced anyway, the second rename fails instead of mixing builds.
    let build = next_build(&installed(&root));
    info.build = build;
    let target = builds.join(build.to_string());
    let temp = builds.join(format!(".install-{build}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    let text = serde_json::to_string_pretty(&info).map_err(|e| e.to_string())?;
    copy_tree(&bundle, &temp)
        .map_err(|e| e.to_string())
        .and_then(|()| write_file(&temp.join(BUILD_INFO), (text + "\n").as_bytes()))
        .and_then(|()| std::fs::rename(&temp, &target).map_err(|e| e.to_string()))
        .map_err(|error| {
            let _ = std::fs::remove_dir_all(&temp);
            format!("no se pudo copiar a {}: {error}", target.display())
        })?;
    point_current_at(&root, Path::new(BUILDS_DIR).join(build.to_string()))?;
    // The canary's launcher changes with every build: always the new one.
    copy_file(
        &target.join("bin/titan-agent-launcher"),
        &root.join("titan-agent-launcher"),
    )?;

    let bin = home()?.join(".local/bin");
    let opener = bin.join(command("titan-agent"));
    link(&root.join("titan-agent-launcher"), &opener)?;
    link(
        &root.join("current/bin/titan-team"),
        &bin.join(command("titan-team")),
    )?;
    write_desktop_entry(&root, &opener)?;
    prune(&root, build);
    println!(
        "{} {} instalada: {}",
        CHANNEL.display_name(),
        info.label(),
        info.subject
    );
    Ok(())
}

/// `anterior`: points `current` at the build before it. The running canary
/// offers to restart into it, as with a new build.
pub fn previous() -> Result<(), String> {
    if !CHANNEL.is_canary() {
        return Err(
            "solo la canary vuelve a una build anterior; la estable lo hace sola (ADR-0011 §7)"
                .into(),
        );
    }
    let root = crate::install_dir()?;
    let current = current_build(&root).ok_or("la canary no está instalada")?;
    let previous = previous_build(current, &installed(&root))
        .ok_or_else(|| format!("no hay ninguna build anterior a la #{current}"))?;
    point_current_at(&root, Path::new(BUILDS_DIR).join(previous.to_string()))?;
    println!(
        "la canary vuelve a la build #{previous}; reiníciala desde su aviso o al cerrar la ventana"
    );
    Ok(())
}

/// The builds in `builds/`.
fn installed(root: &Path) -> Vec<u64> {
    std::fs::read_dir(root.join(BUILDS_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| parse_build(entry.file_name().to_str()?))
        .collect()
}

fn current_build(root: &Path) -> Option<u64> {
    build_of_link(&std::fs::read_link(root.join("current")).ok()?)
}

fn prune(root: &Path, current: u64) {
    for build in builds_to_remove(current, &installed(root)) {
        let dir = root.join(BUILDS_DIR).join(build.to_string());
        if let Err(error) = std::fs::remove_dir_all(&dir) {
            eprintln!(
                "titan-agent-launcher: no se pudo borrar {}: {error}",
                dir.display()
            );
        }
    }
}

/// First start of the canary: when it has no settings folder yet, copy the
/// stable app's settings into a new one. Only in that direction: the canary
/// never writes the stable app's files. Best effort.
pub fn copy_stable_settings() {
    if std::env::var_os("TITAN_AGENT_CONFIG_DIR").is_some() {
        return;
    }
    let xdg = std::env::var("XDG_CONFIG_HOME").ok();
    let home = std::env::var("HOME").ok();
    let (Some(ours), Some(stable)) = (
        config_dir_of(Channel::Canary, xdg.as_deref(), home.as_deref()),
        config_dir_of(Channel::Stable, xdg.as_deref(), home.as_deref()),
    ) else {
        return;
    };
    if let Err(error) = copy_settings(&stable, &ours) {
        eprintln!("titan-agent-launcher: no se copió la configuración de la estable: {error}");
    }
}

/// Copies [`SHARED_SETTINGS`] from `stable` to `ours` if `ours` does not
/// exist yet.
fn copy_settings(stable: &Path, ours: &Path) -> Result<(), String> {
    if ours.exists() {
        return Ok(());
    }
    // Into a temporary folder renamed at the end: a half copy never counts
    // as the first start done.
    let temp: PathBuf = ours.with_extension(format!("tmp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&temp).map_err(|e| format!("{}: {e}", temp.display()))?;
    for name in SHARED_SETTINGS {
        let source = stable.join(name);
        if source.is_file() {
            copy_file(&source, &temp.join(name))?;
        }
    }
    std::fs::rename(&temp, ours).map_err(|e| {
        let _ = std::fs::remove_dir_all(&temp);
        format!("{}: {e}", ours.display())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_start_copies_the_stable_settings_once_and_one_way() {
        let base =
            std::env::temp_dir().join(format!("titan-canary-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (stable, ours) = (base.join("titan-agent"), base.join("titan-agent-canary"));
        std::fs::create_dir_all(&stable).unwrap();
        std::fs::write(stable.join("defaults.json"), "{\"a\":1}").unwrap();
        std::fs::write(stable.join(PROJECTS_FILE), "[]").unwrap();
        std::fs::write(stable.join("update.json"), "{\"auto\":false}").unwrap();

        copy_settings(&stable, &ours).unwrap();
        assert_eq!(
            std::fs::read_to_string(ours.join("defaults.json")).unwrap(),
            "{\"a\":1}"
        );
        assert!(ours.join(PROJECTS_FILE).is_file());
        assert!(
            !ours.join("update.json").exists(),
            "the updater setting stays"
        );

        // Later changes in either app are not copied again.
        std::fs::write(ours.join("defaults.json"), "{\"a\":2}").unwrap();
        std::fs::write(stable.join("defaults.json"), "{\"a\":3}").unwrap();
        copy_settings(&stable, &ours).unwrap();
        assert_eq!(
            std::fs::read_to_string(ours.join("defaults.json")).unwrap(),
            "{\"a\":2}"
        );
        assert_eq!(
            std::fs::read_to_string(stable.join("defaults.json")).unwrap(),
            "{\"a\":3}"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn without_stable_settings_the_canary_starts_empty() {
        let base = std::env::temp_dir().join(format!("titan-canary-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let ours = base.join("titan-agent-canary");
        copy_settings(&base.join("titan-agent"), &ours).unwrap();
        assert!(ours.is_dir());
        assert_eq!(std::fs::read_dir(&ours).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&base);
    }
}
