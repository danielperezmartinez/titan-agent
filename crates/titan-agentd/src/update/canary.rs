//! The updater of the local canary (docs/Decisiones/ADR-0015, §5). There is
//! nothing to download: `scripts/canary.sh` installs a build and points
//! `current` at it. This watcher sees `current` change, says in the header
//! that a new build is ready (`[^] #13 · 1a2b3c4 · reiniciar`) and restarts
//! into it like the stable updater applies a version: on the click, or alone
//! when no window is connected and no working session has a terminal here.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use titan_agent_core::protocol::UpdateState;
use titan_agent_core::update::canary::{BUILD_INFO, BUILDS_DIR, BuildInfo, build_of_link, label};

use super::Updater;
use crate::hub::Hub;

/// How often `current` is looked at.
const WATCH_EVERY: Duration = Duration::from_secs(2);

/// Where the running canary is installed and which build it is.
#[derive(Debug, Clone)]
pub struct CanaryInstall {
    pub root: PathBuf,
    pub running: u64,
}

impl CanaryInstall {
    /// The build `current` points to.
    fn current(&self) -> Option<u64> {
        build_of_link(&std::fs::read_link(self.root.join("current")).ok()?)
    }

    fn info(&self, build: u64) -> Option<BuildInfo> {
        let path = self
            .root
            .join(BUILDS_DIR)
            .join(build.to_string())
            .join(BUILD_INFO);
        serde_json::from_slice(&std::fs::read(path).ok()?).ok()
    }

    /// `#13 · 1a2b3c4`, from its `build.json` when it can be read.
    pub(super) fn label(&self, build: u64) -> String {
        match self.info(build) {
            Some(info) => label(build, Some(&info.commit)),
            None => label(build, None),
        }
    }

    fn daemon(&self, build: u64) -> PathBuf {
        self.root
            .join(BUILDS_DIR)
            .join(build.to_string())
            .join("bin/titan-agentd")
    }
}

impl Updater {
    /// The watcher's thread: every 2 s (or when asked) compares `current`
    /// with the running build.
    pub(super) fn canary_run(hub: Arc<Hub>, install: CanaryInstall) {
        let (tx, rx): (Sender<()>, Receiver<()>) = channel();
        *hub.updater.wake.lock().unwrap_or_else(|p| p.into_inner()) = Some(tx);
        loop {
            hub.updater.canary_look(&hub, &install);
            match rx.recv_timeout(WATCH_EVERY) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// One look at `current`: a build other than the running one is ready.
    fn canary_look(&self, hub: &Arc<Hub>, install: &CanaryInstall) {
        let target = install.current().filter(|build| *build != install.running);
        {
            let inner = self.lock();
            if inner.status.state == UpdateState::Applying || inner.canary_target == target {
                return;
            }
        }
        let version = target.map(|build| install.label(build));
        self.set(hub, |inner| {
            inner.canary_target = target;
            inner.status.version = version;
            inner.status.current = install.current().map(|build| install.label(build));
            inner.status.state = if target.is_some() {
                UpdateState::Ready
            } else {
                UpdateState::Idle
            };
        });
        self.changed(hub);
    }

    /// `update_apply` in the canary: restart into the build of `current`.
    pub(super) fn canary_apply_now(
        &self,
        hub: &Arc<Hub>,
        force: bool,
    ) -> Result<(), (&'static str, String)> {
        let Some(to) = self.lock().canary_target else {
            return Err((
                "nothing_to_apply",
                "la canary ya está en la build instalada".into(),
            ));
        };
        let blockers = hub.windows_and_blockers().1;
        if !blockers.is_empty() && !force {
            return Err((
                "confirm_needed",
                format!(
                    "se cerrarán los terminales de {} sesiones trabajando",
                    blockers.len()
                ),
            ));
        }
        let hub = Arc::clone(hub);
        // After the answer reaches the window.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            hub.updater.canary_apply(&hub, to);
        });
        Ok(())
    }

    /// Sessions or windows changed: restart alone if it is safe.
    pub(super) fn canary_changed(&self, hub: &Arc<Hub>) {
        let (target, state) = {
            let inner = self.lock();
            (inner.canary_target, inner.status.state)
        };
        let Some(to) = target else { return };
        if !matches!(state, UpdateState::Ready | UpdateState::Waiting) {
            return;
        }
        let (windows, blockers) = hub.windows_and_blockers();
        if titan_agent_core::update::safe_to_apply(windows, &blockers) {
            self.canary_apply(hub, to);
        } else {
            let next = if windows == 0 {
                UpdateState::Waiting
            } else {
                UpdateState::Ready
            };
            let moved = self.lock().published_blocking != blockers;
            if next != state || moved {
                self.set(hub, |inner| inner.status.state = next);
            }
        }
    }

    /// Replaces this process with the daemon of build `to`. Returns only if
    /// that failed. `current` is not touched: the script already moved it.
    fn canary_apply(&self, hub: &Arc<Hub>, to: u64) {
        let Some(install) = self.canary.clone() else {
            return;
        };
        {
            let mut inner = self.lock();
            if inner.status.state == UpdateState::Applying {
                return;
            }
            inner.status.state = UpdateState::Applying;
        }
        hub.broadcast_update(self.status(hub));
        let daemon = install.daemon(to);
        let error = if daemon.is_file() {
            eprintln!("titan-agentd: reiniciando en la canary #{to}");
            hub.close_terminals();
            std::thread::sleep(Duration::from_millis(300));
            super::apply::exec(&daemon)
        } else {
            format!("falta {}", daemon.display())
        };
        eprintln!("titan-agentd: no se pudo reiniciar en la canary #{to}: {error}");
        self.set(hub, |inner| {
            inner.status.state = UpdateState::Failed;
            inner.status.error = Some(error);
        });
    }
}

/// The canary install of the executable at `exe`, if it is one.
pub fn canary_install(exe: &Path) -> Option<CanaryInstall> {
    titan_agent_core::update::canary::canary_root(exe)
        .map(|(root, running)| CanaryInstall { root, running })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_build_of_current_is_read_with_its_commit() {
        let root = std::env::temp_dir()
            .join(format!("titan-canary-watch-{}", std::process::id()))
            .join("titan-agent-canary");
        let _ = std::fs::remove_dir_all(&root);
        for build in [4, 5] {
            std::fs::create_dir_all(root.join("builds").join(build.to_string()).join("bin"))
                .unwrap();
        }
        std::fs::write(
            root.join("builds/5/build.json"),
            r#"{"build":5,"commit":"1a2b3c4d5e"}"#,
        )
        .unwrap();
        std::os::unix::fs::symlink("builds/5", root.join("current")).unwrap();
        let install = canary_install(&root.join("builds/4/bin/titan-agentd")).unwrap();
        assert_eq!(install.running, 4);
        assert_eq!(install.current(), Some(5));
        assert_eq!(install.label(5), "#5 · 1a2b3c4");
        assert_eq!(install.label(4), "#4", "a build without build.json");
        assert_eq!(install.daemon(5), root.join("builds/5/bin/titan-agentd"));
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
