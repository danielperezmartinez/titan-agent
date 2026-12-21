//! The narrow editor: the whole window and no tab bar. `[x]` cancels (the
//! draft stays), `a <sesión>` with its state below, and `[ok] enviar`. The
//! field fills the rest at 15 px; Enter breaks the line and Ctrl+Enter
//! sends (`EDITOR_ENTER`, only here: the wide field keeps sending with
//! Enter). Under it, `[/]` comandos, `[@]` ficheros, `- lista` and
//! `[imagen]`; the `/` and `@` menus show above that row. The same editor
//! writes, from the inbox, the user's own answer to a question and the
//! reason to reject a plan.

use gpui::{ClickEvent, Context, Div, Focusable, PathPromptOptions, Window, div, prelude::*, px};
use titan_agent::composer_menu;
use titan_agent::conversation::crumb_name;
use titan_agent::narrow::{EDITOR_ENTER, NARROW_CHAT_LINE, NARROW_CHAT_TEXT, tool_insert};
use titan_agent_core::chat::ChatAnswer;

use crate::theme::{self, color, hairline};

use super::super::MainView;
use super::super::chat_menu::menu_overlay;
use super::super::images::Source;
use super::{EditorFor, title, top_bar, touch};

/// Rows of the `/` and `@` menu shown at most in the editor.
const MENU_ROWS: usize = 5;

impl MainView {
    /// «escribe…» of a conversation: the editor with the session's draft.
    pub(super) fn open_editor(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.narrow.nav.open_editor(key);
        self.narrow.editor_for = EditorFor::Message;
        self.ensure_chat(key);
        self.chat_composer.update(cx, |c, cx| {
            c.size = (NARROW_CHAT_TEXT, NARROW_CHAT_LINE);
            c.enter = EDITOR_ENTER;
            c.fill = true;
            cx.notify();
        });
        let handle = self.chat_composer.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    /// The editor for an answer of the inbox to `session`.
    pub(in crate::app) fn open_answer_editor(
        &mut self,
        session: &str,
        purpose: EditorFor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.narrow.nav.open_editor(session);
        let kept = self
            .narrow
            .answer_drafts
            .get(&(session.to_string(), purpose.clone()))
            .cloned()
            .unwrap_or_default();
        self.narrow.editor_for = purpose;
        self.narrow.answer.update(cx, |field, cx| {
            field.set_text(&kept);
            cx.notify();
        });
        let handle = self.narrow.answer.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    /// `[ok] enviar` or Ctrl+Enter.
    pub(in crate::app) fn editor_send(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.narrow.nav.editor.clone() else {
            return;
        };
        match self.narrow.editor_for.clone() {
            EditorFor::Message => {
                self.chat_submit(cx);
                // Sent (the field emptied): back to the conversation.
                if self.chat_composer.read(cx).text().is_empty() {
                    self.close_editor(cx);
                }
            }
            EditorFor::Other { request, question } => {
                let text = self.narrow.answer.read(cx).text().trim().to_string();
                if text.is_empty() {
                    return;
                }
                let at = (session.clone(), request.clone(), question);
                self.narrow.choices.entry(at).or_default().own = Some(text);
                self.close_editor(cx);
                self.inbox_answer_questions(&session, &request);
            }
            EditorFor::Reject { request } => {
                let reason = self.narrow.answer.read(cx).text().trim().to_string();
                if reason.is_empty() {
                    return;
                }
                self.close_editor(cx);
                self.inbox_answer(&session, &request, ChatAnswer::Reject { reason });
            }
        }
        cx.notify();
    }

    pub(super) fn editor_view(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let session = self.narrow.nav.editor.clone().unwrap_or_default();
        let shown = self.shown_session(&session);
        let name = shown
            .as_ref()
            .map(|s| crumb_name(&s.name, &s.project).to_string())
            .unwrap_or_else(|| session.clone());
        let purpose = self.narrow.editor_for.clone();
        let (heading, under) = match &purpose {
            EditorFor::Message => (
                format!("a {name}"),
                shown
                    .as_ref()
                    .map(|s| s.state.label().to_string())
                    .unwrap_or_default(),
            ),
            EditorFor::Other { .. } => (format!("respuesta a {name}"), "tu respuesta".into()),
            EditorFor::Reject { .. } => (
                format!("rechazar el plan de {name}"),
                "el motivo va a la sesión".into(),
            ),
        };
        let cancel = touch("editor-cancel", "[x]", theme::BODY).on_click(cx.listener(
            |this, _: &ClickEvent, window, cx| {
                this.close_editor(cx);
                this.focus.focus(window, cx);
                cx.notify();
            },
        ));
        let send = touch("editor-send", "[ok] enviar", theme::ACCENT)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.editor_send(cx)));
        let heading = div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .child(title(heading).text_size(px(14.)))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color(theme::MUTE))
                    .child(under),
            );
        let field = match purpose {
            EditorFor::Message => self.chat_composer.clone(),
            _ => self.narrow.answer.clone(),
        };
        let message = self.narrow.editor_for == EditorFor::Message;
        let menu = message.then(|| self.editor_menu(cx)).flatten();
        div()
            .flex()
            .flex_col()
            .size_full()
            .child(top_bar(Some(cancel), heading, vec![send]))
            .when_some(
                self.notice.clone().filter(|(_, error)| *error),
                |d, (text, _)| {
                    d.child(
                        div()
                            .px(px(12.))
                            .pt(px(8.))
                            .text_size(px(12.))
                            .text_color(color(theme::DANGER))
                            .child(format!("[x] {text}")),
                    )
                },
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_grow_1()
                    .min_h(px(0.))
                    .p(px(12.))
                    .child(field),
            )
            .children(menu)
            .when(message, |d| d.child(self.editor_tools(cx)))
    }

    /// The `/` or `@` menu, in its place above the tools.
    fn editor_menu(&self, cx: &mut Context<Self>) -> Option<Div> {
        let m = self.chat.as_ref()?.menu.as_ref()?;
        let rows = composer_menu::window(&m.selection, MENU_ROWS)
            .map(|i| (i, m.entries[m.shown[i]].clone()))
            .collect();
        Some(div().px(px(12.)).pb(px(8.)).child(menu_overlay(
            rows,
            m.selection.index,
            m.trigger.kind,
            true,
            cx,
        )))
    }

    /// `[/]` comandos, `[@]` ficheros, `- lista` and `[imagen]`.
    fn editor_tools(&self, cx: &mut Context<Self>) -> Div {
        let tool = |id: &'static str, label: &'static str| {
            touch(id, label, theme::BODY)
                .flex_1()
                .h(px(48.))
                .border_1()
                .rounded(px(4.))
                .border_color(hairline())
                .text_size(px(13.))
        };
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .px(px(12.))
            .pb(px(12.))
            .child(tool("editor-slash", "[/] comandos").on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| this.editor_insert("/", false, window, cx),
            )))
            .child(tool("editor-at", "[@] ficheros").on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| this.editor_insert("@", false, window, cx),
            )))
            .child(tool("editor-list", "- lista").on_click(cx.listener(
                |this, _: &ClickEvent, window, cx| this.editor_insert("- ", true, window, cx),
            )))
            .child(
                tool("editor-image", "[imagen]").on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| this.editor_pick_image(cx)),
                ),
            )
    }

    /// Writes `text` at the cursor (or, `line_start`, at the start of its
    /// line), and the focus goes back to the field.
    fn editor_insert(
        &mut self,
        text: &str,
        line_start: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chat_composer.update(cx, |c, cx| {
            if let Some(range) = tool_insert(
                &c.content.text,
                c.content.selection.clone(),
                text,
                line_start,
            ) {
                c.insert(range, text, cx);
            }
        });
        let handle = self.chat_composer.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    /// `[imagen]`: the file picker; what is chosen goes with the message.
    fn editor_pick_image(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Adjuntar imágenes".into()),
        });
        let field = self.chat_composer.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await {
                let images: Vec<Source> = paths.into_iter().map(Source::File).collect();
                let _ = this.update(cx, |view, cx| view.attach_images(&field, images, cx));
            }
        })
        .detach();
    }
}
