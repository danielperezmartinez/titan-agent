//! Header bar: title, state counters, daemon status, notices and the
//! update notice `[^]` (drawn by `update_notice.rs`). The canary adds its
//! mark after the title: `canary #13 · 1a2b3c4` (ADR-0015 §6).

use std::sync::OnceLock;

use gpui::{ClickEvent, Context, FontWeight, Role, div, prelude::*, px};
use titan_agent_core::channel::CHANNEL;
use titan_agent_core::session::StateCounts;
use titan_agent_core::update::canary::{BUILD_INFO, BUILDS_DIR, BuildInfo, canary_root, label};

use crate::theme::{self, color, hairline};

use super::widgets::marked;
use super::{MainView, Selection};

impl MainView {
    pub(super) fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let counts = StateCounts::tally(self.sessions.iter().map(|s| s.state));
        let link = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .min_h(px(32.))
                .px(px(4.))
                .flex()
                .items_center()
                .text_size(px(14.))
                .text_color(color(theme::BODY))
                .cursor_pointer()
                .child(label)
        };
        div()
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(16.))
            .h(px(48.))
            .flex_none()
            .border_b_1()
            .border_color(hairline())
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .flex_grow_1()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .text_color(color(theme::INK))
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(16.))
                            .child("titan-agent"),
                    )
                    .children(canary_mark().map(|mark| {
                        div()
                            .text_color(color(theme::WARNING))
                            .text_size(px(12.))
                            .child(mark)
                    }))
                    .child(
                        div()
                            .text_color(color(theme::MUTE))
                            .text_size(px(12.))
                            .child("torre de control"),
                    ),
            )
            .when(!self.connected, |this| {
                this.child(
                    div()
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .child(marked(
                            "[x]",
                            theme::DANGER,
                            self.status.clone().unwrap_or_default(),
                        )),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(marked(
                        "[>]",
                        theme::SUCCESS,
                        format!("{} trabajando", counts.working),
                    ))
                    .child(marked(
                        "[?]",
                        theme::WARNING,
                        format!("{} te necesita", counts.needs_you),
                    ))
                    .child(format!("[+] {} en espera", counts.waiting)),
            )
            // `[^]`: only when there is something to say (ADR-0011 §6).
            .children(self.update_notice(cx))
            .child(link("about", "[i]"))
            .child(
                link("settings", "[*]")
                    .role(Role::Button)
                    .aria_label("configuración")
                    .text_color(color(if self.selection == Selection::Settings {
                        theme::ACCENT
                    } else {
                        theme::BODY
                    }))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.selection = Selection::Settings;
                        this.settings_menu = None;
                        cx.notify();
                    })),
            )
    }
}

/// `canary #13 · 1a2b3c4` for the build this window runs from, or
/// `canary · build local` outside an install; none in the stable app. Read
/// once: a window never changes build (a new one restarts it).
fn canary_mark() -> Option<&'static str> {
    static MARK: OnceLock<Option<String>> = OnceLock::new();
    MARK.get_or_init(|| {
        CHANNEL.is_canary().then(|| {
            let build = std::env::current_exe()
                .ok()
                .as_deref()
                .and_then(canary_root)
                .map(|(root, build)| {
                    let path = root
                        .join(BUILDS_DIR)
                        .join(build.to_string())
                        .join(BUILD_INFO);
                    let info: Option<BuildInfo> = std::fs::read(path)
                        .ok()
                        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
                    label(build, info.as_ref().map(|i| i.commit.as_str()))
                });
            match build {
                Some(build) => format!("canary {build}"),
                None => "canary · build local".into(),
            }
        })
    })
    .as_deref()
}
