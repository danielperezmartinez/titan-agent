//! The images attached to the messages (docs/Decisiones/ADR-0022): one file
//! per image, named after its content, in `images/` of titan-agent's
//! settings folder and readable only by this user. The CLI read them from
//! there when they take the message and keep their own copy, so old files
//! are deleted.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::json;
use titan_agent_core::images::{MAX_IMAGE_BYTES, MAX_IMAGES, image_name, is_image_name};
use titan_agent_core::protocol::{ImageAddResult, ImageGetResult, Request, ServerMessage};

use super::{Hub, send_to};

/// How long a file is kept since it was last attached.
const KEPT: Duration = Duration::from_secs(30 * 24 * 60 * 60);

type Failure = (&'static str, String);

impl Hub {
    /// `image_add` and `image_get`.
    pub(super) fn image_request(&self, client: u64, id: Option<u64>, request: Request) {
        let answer = match request {
            Request::ImageAdd { data } => self.image_add(&data).map(|added| json!(added)),
            Request::ImageGet { name } => self.image_get(&name).map(|image| json!(image)),
            _ => return,
        };
        if let Some(id) = id {
            let message = match answer {
                Ok(result) => ServerMessage::result(id, &result),
                Err((code, text)) => ServerMessage::error(id, code, text),
            };
            send_to(&self.lock(), client, message);
        }
    }

    fn image_get(&self, name: &str) -> Result<ImageGetResult, Failure> {
        let bytes = std::fs::read(self.image_path(name)?)
            .map_err(|error| ("not_found", error.to_string()))?;
        Ok(ImageGetResult {
            data: STANDARD.encode(bytes),
        })
    }

    fn images_dir(&self) -> Result<PathBuf, Failure> {
        self.config
            .config_dir
            .as_ref()
            .map(|dir| dir.join("images"))
            .ok_or_else(|| ("image_failed", "no hay carpeta de configuración".into()))
    }

    fn image_add(&self, data: &str) -> Result<ImageAddResult, Failure> {
        let bytes = STANDARD
            .decode(data)
            .map_err(|_| ("bad_image", "la imagen no llegó bien".to_string()))?;
        if bytes.len() > MAX_IMAGE_BYTES {
            let limit = MAX_IMAGE_BYTES / (1024 * 1024);
            return Err(("bad_image", format!("la imagen pasa de {limit} MB")));
        }
        let name = image_name(&bytes).ok_or_else(|| {
            let text = "solo se admiten imágenes PNG, JPEG, GIF y WebP";
            ("bad_image", text.to_string())
        })?;
        let dir = self.images_dir()?;
        let path = dir.join(&name);
        store(&dir, &path, &bytes)
            .map_err(|e| ("image_failed", format!("no se pudo guardar la imagen: {e}")))?;
        prune(&dir);
        Ok(ImageAddResult {
            name,
            path: path.to_string_lossy().into_owned(),
        })
    }

    /// The file of an image kept here.
    fn image_path(&self, name: &str) -> Result<PathBuf, Failure> {
        let gone = || ("not_found", "la imagen ya no está guardada".to_string());
        if !is_image_name(name) {
            return Err(gone());
        }
        let path = self.images_dir()?.join(name);
        path.is_file().then_some(path).ok_or_else(gone)
    }

    /// The files of the images of a message.
    pub(super) fn image_paths(&self, names: &[String]) -> Result<Vec<String>, Failure> {
        if names.len() > MAX_IMAGES {
            return Err((
                "bad_image",
                format!("un mensaje lleva {MAX_IMAGES} imágenes como máximo"),
            ));
        }
        names
            .iter()
            .map(|name| Ok(self.image_path(name)?.to_string_lossy().into_owned()))
            .collect()
    }

    /// Whether a launch only names files kept here: the CLI would read any
    /// other one too.
    pub(super) fn launch_images(&self, paths: &[String]) -> Result<(), Failure> {
        let names: Vec<String> = paths
            .iter()
            .map(|path| {
                let name = Path::new(path).file_name().unwrap_or_default();
                name.to_string_lossy().into_owned()
            })
            .collect();
        if self.image_paths(&names)? == paths {
            Ok(())
        } else {
            Err(("bad_image", "la imagen no es una de las adjuntadas".into()))
        }
    }
}

/// Writes the file whole or not at all; one already there only counts as
/// attached again.
fn store(dir: &Path, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Ok(file) = std::fs::File::options().write(true).open(path) {
        return file.set_modified(SystemTime::now());
    }
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(true);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        std::os::unix::fs::DirBuilderExt::mode(&mut folder, 0o700);
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    }
    folder.create(dir)?;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let next = dir.join(format!("{}-{n}.part", std::process::id()));
    let written = options
        .open(&next)
        .and_then(|mut file| std::io::Write::write_all(&mut file, bytes))
        .and_then(|()| std::fs::rename(&next, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&next);
    }
    written
}

/// Deletes the files that nobody attached in a long time. Only files this
/// module names: nothing else in the folder is touched.
fn prune(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_str().is_some_and(is_image_name);
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > KEPT));
        if ours && old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
