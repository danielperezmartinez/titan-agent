//! The images the user attaches to a message (docs/Decisiones/ADR-0021): how
//! they are named, how they travel to each CLI and how they are found again
//! in its conversation. Pure: the daemon keeps the files.
//!
//! An image is named after its content (`<sha256>.<ext>`). Codex takes them
//! as an input of their own. Claude Code has no argument for them, but it
//! reads the files the user mentions with `@`, so they go in mentions at the
//! end of the message ([`with_images`]), and [`split_images`] takes them out
//! again to show what the user wrote.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Largest image taken.
pub const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
/// Images in one message at most.
pub const MAX_IMAGES: usize = 10;

/// The extension of the formats both CLI take, from the first bytes.
pub fn format_of(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// The name of an image, if it is one of the formats taken.
pub fn image_name(bytes: &[u8]) -> Option<String> {
    let extension = format_of(bytes)?;
    let mut name: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    name.push('.');
    name.push_str(extension);
    Some(name)
}

/// Whether `name` is one given by [`image_name`]: never a path.
pub fn is_image_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(hash, extension)| {
        hash.len() == 64
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && ["png", "jpg", "gif", "webp"].contains(&extension)
    })
}

/// `text` with a mention of each file after it, as Claude Code reads them.
pub fn with_images(text: &str, paths: &[String]) -> String {
    if paths.is_empty() {
        return text.to_string();
    }
    let mentions: Vec<String> = paths.iter().map(|path| format!("@\"{path}\"")).collect();
    let text = text.trim_end();
    let gap = if text.is_empty() { "" } else { "\n\n" };
    format!("{text}{gap}{}", mentions.join("\n"))
}

/// The inverse of [`with_images`]: the text and the names of the images.
/// Only mentions of files named by [`image_name`] count, so whatever else
/// the user mentions stays in the text.
pub fn split_images(text: &str) -> (String, Vec<String>) {
    let mut rest = text;
    let mut names = Vec::new();
    loop {
        let trimmed = rest.trim_end();
        let (before, line) = trimmed.rsplit_once('\n').unwrap_or(("", trimmed));
        let name = line
            .strip_prefix("@\"")
            .and_then(|line| line.strip_suffix('"'))
            .and_then(|path| path.rsplit(['/', '\\']).next())
            .filter(|name| is_image_name(name));
        let Some(name) = name else {
            break;
        };
        names.push(name.to_string());
        rest = before;
    }
    if names.is_empty() {
        return (text.to_string(), names);
    }
    names.reverse();
    (rest.trim_end().to_string(), names)
}

/// The name of an image that a CLI keeps in base64 (with the `data:` prefix
/// or without it). One that is not recognized still counts as an image.
pub fn embedded_name(data: &str) -> String {
    let encoded = data.split_once("base64,").map_or(data, |(_, rest)| rest);
    STANDARD
        .decode(encoded)
        .ok()
        .and_then(|bytes| image_name(&bytes))
        .unwrap_or_default()
}

/// The images among the parts of a message: Codex's `image` (a `data:` URL)
/// and `localImage` (a path), and Claude Code's `image` (its base64).
pub fn part_images(parts: Option<&Value>) -> Vec<String> {
    parts
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| match part.get("type").and_then(Value::as_str)? {
            "image" => {
                let data = part
                    .get("url")
                    .or_else(|| part.pointer("/source/data"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                Some(embedded_name(data))
            }
            "localImage" => {
                let path = part.get("path").and_then(Value::as_str).unwrap_or_default();
                let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
                Some(if is_image_name(name) { name } else { "" }.to_string())
            }
            _ => None,
        })
        .collect()
}

/// A message in one line of text (the queue): what it says and, after it,
/// how many images it has.
pub fn label(text: &str, images: usize) -> String {
    let count = match images {
        0 => return text.to_string(),
        1 => "[imagen]".to_string(),
        n => format!("[{n} imágenes]"),
    };
    if text.is_empty() {
        count
    } else {
        format!("{text} {count}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    fn path(bytes: &[u8]) -> String {
        format!("/home/a b/images/{}", image_name(bytes).unwrap())
    }

    #[test]
    fn names_come_from_the_content_and_are_never_paths() {
        let name = image_name(PNG).unwrap();
        assert!(is_image_name(&name) && name.ends_with(".png"), "{name}");
        assert_eq!(image_name(b"\xff\xd8\xff\xe0").unwrap().len(), 68);
        assert_eq!(image_name(b"BM-a-bitmap"), None);
        assert!(!is_image_name(&format!("../{name}")));
        assert!(!is_image_name(&name.replace(".png", ".svg")));
        assert!(!is_image_name("captura.png"));
    }

    #[test]
    fn mentions_go_after_the_text_and_come_back_out() {
        let paths = [path(PNG), path(b"GIF89a")];
        let names: Vec<String> = [image_name(PNG), image_name(b"GIF89a")]
            .into_iter()
            .flatten()
            .collect();
        let sent = with_images("mira esto\n", &paths);
        assert_eq!(
            sent,
            format!("mira esto\n\n@\"{}\"\n@\"{}\"", paths[0], paths[1])
        );
        assert_eq!(split_images(&sent), ("mira esto".into(), names.clone()));
        assert_eq!(
            split_images(&with_images("", &paths)),
            (String::new(), names)
        );
        assert_eq!(with_images("igual\n", &[]), "igual\n");
    }

    #[test]
    fn other_mentions_stay_in_the_text() {
        for text in ["mira @\"/tmp/captura.png\"", "a\n@\"/tmp/b.png\"\n", ""] {
            assert_eq!(split_images(text), (text.to_string(), Vec::new()));
        }
    }

    #[test]
    fn images_of_each_cli() {
        let name = image_name(PNG).unwrap();
        let data = STANDARD.encode(PNG);
        let parts = json!([
            {"type": "text", "text": "x"},
            {"type": "image", "url": format!("data:image/png;base64,{data}")},
            {"type": "localImage", "path": path(PNG)},
            {"type": "image", "source": {"type": "base64", "data": data}},
            {"type": "image", "url": "https://example.com/a.png"},
        ]);
        assert_eq!(
            part_images(Some(&parts)),
            [name.clone(), name.clone(), name, String::new()]
        );
    }

    #[test]
    fn labels() {
        assert_eq!(label("hola", 0), "hola");
        assert_eq!(label("hola", 1), "hola [imagen]");
        assert_eq!(label("", 2), "[2 imágenes]");
    }
}
