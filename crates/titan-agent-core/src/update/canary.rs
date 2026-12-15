//! The install of the local canary (docs/Decisiones/ADR-0015, §3): one
//! folder per build in `<root>/builds/<n>`, numbered 1, 2, 3… in the order
//! they were installed, and the `current` link pointing at one of them. Each
//! build carries `build.json` with the commit it was built from. No I/O: the
//! launcher installs and the daemon reads.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::channel::Channel;

/// Folder of the builds under the canary's install folder.
pub const BUILDS_DIR: &str = "builds";
/// The description of a build, in its folder.
pub const BUILD_INFO: &str = "build.json";
/// Builds kept after installing one: the newest ones, `current` included.
pub const KEEP_BUILDS: usize = 3;

/// `build.json`: what a canary build was made from. `scripts/canary.sh`
/// writes it with `build: 0` and the launcher sets the number it installs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildInfo {
    #[serde(default)]
    pub build: u64,
    /// The full commit hash.
    pub commit: String,
    /// The branch of the session that published it.
    #[serde(default)]
    pub branch: String,
    /// The first line of the commit message.
    #[serde(default)]
    pub subject: String,
    /// RFC 3339 time it was built.
    #[serde(default)]
    pub built_at: String,
}

impl BuildInfo {
    /// `#13 · 1a2b3c4`: how the header and the notice name a build.
    pub fn label(&self) -> String {
        label(self.build, Some(&self.commit))
    }
}

/// `#13 · 1a2b3c4`, or `#13` without a commit.
pub fn label(build: u64, commit: Option<&str>) -> String {
    match commit
        .map(|c| c.get(..7).unwrap_or(c))
        .filter(|c| !c.is_empty())
    {
        Some(short) => format!("#{build} · {short}"),
        None => format!("#{build}"),
    }
}

/// A build folder name: a number from 1, without signs or leading zeros.
pub fn parse_build(name: &str) -> Option<u64> {
    let digits = !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit());
    if !digits || name.starts_with('0') {
        return None;
    }
    name.parse().ok()
}

/// The install folder and build of an executable at
/// `<root>/builds/<n>/bin/<file>`, where `<root>` is named
/// `titan-agent-canary`. Anything else (a build tree, the stable install)
/// has none.
pub fn canary_root(exe: &Path) -> Option<(PathBuf, u64)> {
    let bin = exe.parent()?;
    if bin.file_name()? != "bin" {
        return None;
    }
    let build_dir = bin.parent()?;
    let build = parse_build(build_dir.file_name()?.to_str()?)?;
    let builds = build_dir.parent()?;
    if builds.file_name()? != BUILDS_DIR {
        return None;
    }
    let root = builds.parent()?;
    (root.file_name()? == Channel::Canary.dir()).then(|| (root.to_path_buf(), build))
}

/// The build a `current` link points to (`builds/<n>`).
pub fn build_of_link(target: &Path) -> Option<u64> {
    if target.parent()?.file_name()? != BUILDS_DIR {
        return None;
    }
    parse_build(target.file_name()?.to_str()?)
}

/// The number of the next build: one more than the highest installed.
pub fn next_build(installed: &[u64]) -> u64 {
    installed.iter().max().map_or(1, |n| n + 1)
}

/// The build `anterior` goes back to: the newest one below `current`.
pub fn previous_build(current: u64, installed: &[u64]) -> Option<u64> {
    installed.iter().copied().filter(|n| *n < current).max()
}

/// Builds to delete: all but the [`KEEP_BUILDS`] newest, and never
/// `current` (it can be an old one after going back). Sorted.
pub fn builds_to_remove(current: u64, installed: &[u64]) -> Vec<u64> {
    let mut newest: Vec<u64> = installed.to_vec();
    newest.sort_unstable_by(|a, b| b.cmp(a));
    newest.dedup();
    let mut remove: Vec<u64> = newest
        .into_iter()
        .skip(KEEP_BUILDS)
        .filter(|n| *n != current)
        .collect();
    remove.sort_unstable();
    remove
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_executables_inside_canary_builds_are_canary_installs() {
        let (root, build) = canary_root(Path::new(
            "/h/.local/share/titan-agent-canary/builds/12/bin/titan-agentd",
        ))
        .unwrap();
        assert_eq!(root, Path::new("/h/.local/share/titan-agent-canary"));
        assert_eq!(build, 12);
        for other in [
            "/h/.local/share/titan-agent/versions/0.8.5/bin/titan-agentd",
            "/h/.local/share/titan-agent/builds/12/bin/titan-agentd",
            "/h/.local/share/titan-agent-canary/builds/012/bin/titan-agentd",
            "/h/.local/share/titan-agent-canary/builds/0/bin/titan-agentd",
            "/h/.local/share/titan-agent-canary/versions/12/bin/titan-agentd",
            "/w/titan-agent/target/canary/titan-agentd",
        ] {
            assert!(canary_root(Path::new(other)).is_none(), "{other}");
        }
    }

    #[test]
    fn builds_are_numbered_in_order_and_current_is_read_from_its_link() {
        assert_eq!(next_build(&[]), 1);
        assert_eq!(next_build(&[3, 1, 7]), 8);
        assert_eq!(build_of_link(Path::new("builds/7")), Some(7));
        assert_eq!(build_of_link(Path::new("versions/7")), None);
        assert_eq!(build_of_link(Path::new("builds/x")), None);
        assert_eq!(previous_build(7, &[3, 7, 5, 9]), Some(5));
        assert_eq!(previous_build(3, &[3, 7]), None);
    }

    #[test]
    fn the_newest_builds_and_current_are_kept() {
        assert_eq!(builds_to_remove(9, &[1, 5, 7, 8, 9]), [1, 5]);
        assert_eq!(builds_to_remove(1, &[1, 5, 7, 8, 9]), [5]);
        assert!(builds_to_remove(2, &[1, 2]).is_empty());
    }

    #[test]
    fn a_build_is_named_by_its_number_and_short_commit() {
        let info = BuildInfo {
            build: 13,
            commit: "1a2b3c4d5e6f".into(),
            ..BuildInfo::default()
        };
        assert_eq!(info.label(), "#13 · 1a2b3c4");
        assert_eq!(label(4, None), "#4");
        assert_eq!(label(4, Some("abc")), "#4 · abc");
        let parsed: BuildInfo = serde_json::from_str(r#"{"commit":"abc"}"#).unwrap();
        assert_eq!(parsed.build, 0);
    }
}
