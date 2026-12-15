//! The build channel (docs/Decisiones/ADR-0015): the stable app or the
//! local canary, installed side by side. It is fixed at compile time with
//! `TITAN_AGENT_CHANNEL=canary` (unset or `stable` is the stable app), and
//! every name that tells the two apart comes from here: install, settings
//! and socket folders, the application id, the visible name and the links in
//! `~/.local/bin`. Nothing else writes those names by hand.

/// Which app this build is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// The released app, updated from GitHub Releases (ADR-0011).
    Stable,
    /// The local canary, installed from a working copy by
    /// `scripts/canary.sh`; it never checks GitHub.
    Canary,
}

/// The channel of this build.
pub const CHANNEL: Channel = Channel::parse(option_env!("TITAN_AGENT_CHANNEL"));

impl Channel {
    /// `TITAN_AGENT_CHANNEL` as given at compile time. Any value other than
    /// unset, empty, `stable` or `canary` stops the build.
    pub const fn parse(value: Option<&str>) -> Channel {
        match value {
            None => Channel::Stable,
            Some(text) if same(text, "") || same(text, "stable") => Channel::Stable,
            Some(text) if same(text, "canary") => Channel::Canary,
            Some(_) => panic!("TITAN_AGENT_CHANNEL must be stable or canary"),
        }
    }

    /// Folder name of the install (`$XDG_DATA_HOME/<dir>`), the settings
    /// (`$XDG_CONFIG_HOME/<dir>`) and the socket (`$XDG_RUNTIME_DIR/<dir>`).
    pub const fn dir(self) -> &'static str {
        match self {
            Channel::Stable => "titan-agent",
            Channel::Canary => "titan-agent-canary",
        }
    }

    /// Application id: `.desktop`, icon and Wayland `app_id`.
    pub const fn app_id(self) -> &'static str {
        match self {
            Channel::Stable => "io.github.danielperezmartinez.titanagent",
            Channel::Canary => "io.github.danielperezmartinez.titanagent.canary",
        }
    }

    /// The name people see: window title, menu entry, notifications.
    pub const fn display_name(self) -> &'static str {
        match self {
            Channel::Stable => "titan-agent",
            Channel::Canary => "titan-agent canary",
        }
    }

    /// Appended to the commands linked in `~/.local/bin`
    /// (`titan-agent`, `titan-team`).
    pub const fn command_suffix(self) -> &'static str {
        match self {
            Channel::Stable => "",
            Channel::Canary => "-canary",
        }
    }

    pub const fn is_canary(self) -> bool {
        matches!(self, Channel::Canary)
    }
}

/// `a == b` for `&str` in a `const fn`.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_empty_and_stable_are_the_stable_app() {
        for value in [None, Some(""), Some("stable")] {
            assert_eq!(Channel::parse(value), Channel::Stable, "{value:?}");
        }
        assert_eq!(Channel::parse(Some("canary")), Channel::Canary);
    }

    #[test]
    #[should_panic(expected = "stable or canary")]
    fn any_other_value_is_refused() {
        Channel::parse(Some("beta"));
    }

    #[test]
    fn the_canary_never_shares_a_name_with_the_stable_app() {
        let (s, c) = (Channel::Stable, Channel::Canary);
        assert_ne!(s.dir(), c.dir());
        assert_ne!(s.app_id(), c.app_id());
        assert_ne!(s.display_name(), c.display_name());
        assert_ne!(s.command_suffix(), c.command_suffix());
        // The stable names are the ones every installed version already uses.
        assert_eq!(s.dir(), "titan-agent");
        assert_eq!(s.app_id(), "io.github.danielperezmartinez.titanagent");
        assert_eq!(s.command_suffix(), "");
    }
}
