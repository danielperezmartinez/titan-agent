//! Images in the conversation view (docs/Decisiones/ADR-0022): the ones the
//! user pastes or drops on the common text field, kept by the daemon as soon
//! as they arrive, and the small ones under the messages that carry them.
//! What is decoded and how small lives in `titan_agent::pictures`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gpui::{AnyElement, Context, Div, Entity, RenderImage, Window, div, img, prelude::*, px};
use titan_agent::pictures::{self, fit};
use titan_agent_core::images::{MAX_IMAGE_BYTES, MAX_IMAGES};
use titan_agent_core::protocol::{ErrorBody, ImageAddResult, ImageGetResult, Request};

use crate::theme::{self, color, hairline};

use super::composer::Composer;
use super::{MainView, Pending};

/// Enter before the daemon keeps every image.
pub(super) const WAIT_IMAGES: &str = "la imagen aún se está preparando: repite en un momento";

/// Where an attached image comes from.
#[derive(Debug, Clone)]
pub(super) enum Source {
    Bytes(Vec<u8>),
    File(PathBuf),
}

/// An image attached to a text field, not sent yet.
#[derive(Clone)]
pub(super) struct Attached {
    id: u64,
    thumb: Option<Arc<RenderImage>>,
    /// What the daemon calls it, once it keeps it.
    kept: Option<ImageAddResult>,
}

/// The small images of the conversation shown, by name; `None` until they
/// arrive, or for one that the daemon no longer has.
pub(super) type Pictures = HashMap<String, Option<Arc<RenderImage>>>;

/// What the daemon calls each image, or `None` while one is on its way.
pub(super) fn kept(attached: &[Attached]) -> Option<Vec<ImageAddResult>> {
    attached.iter().map(|image| image.kept.clone()).collect()
}

/// Decodes an image on a background thread: what is sent of it, in base64,
/// and its small version.
fn prepare(source: &Source) -> Result<(String, Arc<RenderImage>), String> {
    let read;
    let bytes = match source {
        Source::Bytes(bytes) => bytes,
        Source::File(path) => {
            let unreadable = |_| pictures::UNREADABLE.to_string();
            if std::fs::metadata(path).map_err(unreadable)?.len() > MAX_IMAGE_BYTES as u64 {
                return Err(pictures::too_big());
            }
            read = std::fs::read(path).map_err(unreadable)?;
            &read
        }
    };
    let picture = pictures::prepare(bytes)?;
    let thumb = RenderImage::new(vec![image::Frame::new(picture.thumb)]);
    Ok((STANDARD.encode(&picture.bytes), Arc::new(thumb)))
}

impl MainView {
    /// The user pasted or dropped images on `field`.
    pub(super) fn attach_images(
        &mut self,
        field: &Entity<Composer>,
        sources: Vec<Source>,
        cx: &mut Context<Self>,
    ) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !self.connected {
            return self.image_refused(field, "sin conexión con titan-agentd".into());
        }
        let room = MAX_IMAGES.saturating_sub(field.read(cx).attached.len());
        if sources.len() > room {
            self.image_refused(
                field,
                format!("un mensaje lleva {MAX_IMAGES} imágenes como máximo"),
            );
        }
        for source in sources.into_iter().take(room) {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            field.update(cx, |field, cx| {
                field.attached.push(Attached {
                    id,
                    thumb: None,
                    kept: None,
                });
                field.attached_changed(cx);
            });
            let prepared = cx
                .background_executor()
                .spawn(async move { prepare(&source) });
            let field = field.clone();
            cx.spawn(async move |this, cx| {
                let prepared = prepared.await;
                let _ = this.update(cx, |this, cx| {
                    match prepared {
                        Ok((data, thumb)) => {
                            this.with_attached(id, cx, |image| {
                                image.thumb = Some(Arc::clone(&thumb))
                            });
                            let request = this.client.request(Request::ImageAdd { data });
                            this.pending.insert(request, Pending::ImageAdd(id, field));
                        }
                        Err(error) => this.image_lost(id, &field, error, cx),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Every list of attached images: those of the two fields and those that
    /// wait with the draft of another conversation.
    fn each_attached(&mut self, cx: &mut Context<Self>, mut act: impl FnMut(&mut Vec<Attached>)) {
        for field in [&self.chat_composer, &self.new.brief] {
            field.update(cx, |field, cx| {
                act(&mut field.attached);
                cx.notify();
            });
        }
        self.draft_images.values_mut().for_each(act);
    }

    fn with_attached(&mut self, id: u64, cx: &mut Context<Self>, act: impl Fn(&mut Attached)) {
        self.each_attached(cx, |list| {
            list.iter_mut()
                .filter(|image| image.id == id)
                .for_each(&act);
        });
    }

    fn image_lost(
        &mut self,
        id: u64,
        field: &Entity<Composer>,
        why: String,
        cx: &mut Context<Self>,
    ) {
        self.each_attached(cx, |list| list.retain(|image| image.id != id));
        self.image_refused(field, why);
    }

    /// Said where the field says its other errors.
    fn image_refused(&mut self, field: &Entity<Composer>, why: String) {
        if *field == self.new.brief {
            self.new.error = Some(why);
        } else {
            self.notice = Some((why, true));
        }
    }

    /// The answer of `image_add`.
    pub(super) fn image_added(
        &mut self,
        id: u64,
        field: &Entity<Composer>,
        answer: Result<serde_json::Value, ErrorBody>,
        cx: &mut Context<Self>,
    ) {
        match answer.map(serde_json::from_value::<ImageAddResult>) {
            Ok(Ok(kept)) => self.with_attached(id, cx, |image| image.kept = Some(kept.clone())),
            Ok(Err(error)) => self.image_lost(id, field, error.to_string(), cx),
            // A daemon from before the images.
            Err(error) if error.code == "bad_request" => {
                let why = "el daemon en marcha aún no admite imágenes: reinícialo";
                self.image_lost(id, field, why.into(), cx);
            }
            Err(error) => self.image_lost(id, field, error.message, cx),
        }
    }

    /// The connection was lost: the images on their way never arrived.
    pub(super) fn images_lost(&mut self, cx: &mut Context<Self>) {
        self.each_attached(cx, |list| list.retain(|image| image.kept.is_some()));
        self.pending
            .retain(|_, p| !matches!(p, Pending::ImageAdd(..) | Pending::Picture(_)));
    }

    /// The images just sent are the ones of the message that is coming.
    pub(super) fn show_sent(&mut self, attached: &[Attached]) {
        for image in attached {
            if let (Some(kept), Some(thumb)) = (&image.kept, &image.thumb) {
                self.pictures
                    .insert(kept.name.clone(), Some(Arc::clone(thumb)));
            }
        }
    }

    /// Asks the daemon for the images that are seen for the first time.
    pub(super) fn ask_pictures(&mut self) {
        let Some(view) = self.chat.as_ref().and_then(|chat| chat.view.as_ref()) else {
            return;
        };
        let mut missing: Vec<String> = Vec::new();
        for name in view.items.iter().flat_map(titan_agent::chat::images) {
            if !name.is_empty() && !self.pictures.contains_key(name) && !missing.contains(name) {
                missing.push(name.clone());
            }
        }
        for name in missing {
            let id = self
                .client
                .request(Request::ImageGet { name: name.clone() });
            self.pending.insert(id, Pending::Picture(name.clone()));
            self.pictures.insert(name, None);
        }
    }

    /// The answer of `image_get`. An error leaves the mark without image.
    pub(super) fn picture_arrived(
        &mut self,
        name: String,
        result: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let Ok(image) = serde_json::from_value::<ImageGetResult>(result) else {
            return;
        };
        let prepared = cx.background_executor().spawn(async move {
            let bytes = STANDARD.decode(image.data).ok()?;
            prepare(&Source::Bytes(bytes)).ok()
        });
        cx.spawn(async move |this, cx| {
            if let Some((_, thumb)) = prepared.await {
                let _ = this.update(cx, |this, cx| {
                    // Unless the conversation is another one by now.
                    if let Some(picture) = this.pictures.get_mut(&name) {
                        *picture = Some(thumb);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Another conversation: its images leave the memory of the GPU too.
    pub(super) fn forget_pictures(
        &mut self,
        mut window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        for picture in std::mem::take(&mut self.pictures).into_values().flatten() {
            cx.drop_image(picture, window.as_deref_mut());
        }
    }
}

/// A small image in at most `width` by `height`, or a mark in its place.
fn picture(thumb: Option<&Arc<RenderImage>>, width: f32, height: f32, mark: &'static str) -> Div {
    let frame = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(4.))
        .border_1()
        .border_color(hairline());
    match thumb {
        Some(thumb) => {
            let size = thumb.size(0);
            let (w, h) = fit(
                size.width.0.unsigned_abs(),
                size.height.0.unsigned_abs(),
                width,
                height,
            );
            frame.child(img(Arc::clone(thumb)).w(px(w)).h(px(h)))
        }
        None => frame
            .px(px(8.))
            .text_size(px(12.))
            .text_color(color(theme::MUTE))
            .child(mark),
    }
}

/// The images of a message of the user, under its text.
pub(super) fn message_images(names: &[String], pictures: &Pictures) -> Option<AnyElement> {
    (!names.is_empty()).then(|| {
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(8.))
            .py(px(4.))
            .children(names.iter().map(|name| {
                let thumb = pictures.get(name).and_then(Option::as_ref);
                picture(thumb, 240., 160., "[imagen]")
            }))
            .into_any_element()
    })
}

/// Height of the row of attached images in the field, with its gap.
pub(super) const ATTACHED_ROW: f32 = 64.;

/// The images attached to the field, above its text; `[x]` takes one out.
pub(super) fn attached_row(attached: &[Attached], cx: &mut Context<Composer>) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .h(px(ATTACHED_ROW))
        .pb(px(8.))
        .overflow_hidden()
        .children(attached.iter().map(|image| {
            let id = image.id;
            div()
                .flex()
                .flex_none()
                .items_start()
                .gap(px(4.))
                .child(
                    picture(image.thumb.as_ref(), 120., 54., "[>] preparando…")
                        .when(image.thumb.is_none(), |d| d.h(px(54.)))
                        .when(image.kept.is_none(), |d| d.opacity(0.5)),
                )
                .child(
                    div()
                        .id(("detach", id))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .text_color(color(theme::MUTE))
                        .hover(|d| d.text_color(color(theme::INK)))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |field, _, _, cx| {
                            field.attached.retain(|image| image.id != id);
                            field.attached_changed(cx);
                        }))
                        .child("[x]"),
                )
        }))
}
