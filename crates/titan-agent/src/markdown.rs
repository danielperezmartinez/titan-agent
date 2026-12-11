//! The markdown of the agent's text, as far as the chat paints it: headings,
//! list items, quotes, fenced code and, inside a line, `code`, **bold** and
//! *italic* (docs/Decisiones visuales/Conversación de sesión y campo de texto
//! común.md). Pure, so the parsing is tested without a window; the view
//! only paints the lines and spans it returns. Anything else stays as text.

use std::ops::Range;

/// One line of the agent's text, by how it is painted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MdLine {
    /// `# …` to `###### …`, with its level.
    Heading { level: u8, text: String },
    /// `- …`, `* …`, `+ …` or `1. …`; `marker` is `·` or the number with
    /// its dot, `depth` the nesting (two spaces each).
    Item {
        depth: usize,
        marker: String,
        text: String,
    },
    /// `> …`.
    Quote(String),
    /// The lines of a fenced block, verbatim.
    Code(Vec<String>),
    /// `---`, `***` or `___`.
    Rule,
    /// An empty line.
    Blank,
    /// Any other line.
    Text(String),
}

/// How a stretch of a line is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inline {
    Code,
    Bold,
    Italic,
}

/// The lines of `text`. An unclosed fence runs to the end (the text may
/// still be streaming).
pub fn parse(text: &str) -> Vec<MdLine> {
    let mut lines = Vec::new();
    let mut code: Option<Vec<String>> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            match code.take() {
                Some(block) => lines.push(MdLine::Code(block)),
                None => code = Some(Vec::new()),
            }
            continue;
        }
        if let Some(block) = code.as_mut() {
            block.push(line.to_string());
            continue;
        }
        lines.push(parse_line(line));
    }
    if let Some(block) = code {
        lines.push(MdLine::Code(block));
    }
    lines
}

fn parse_line(line: &str) -> MdLine {
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return MdLine::Blank;
    }
    let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
        return MdLine::Heading {
            level: hashes as u8,
            text: trimmed[hashes..].trim().to_string(),
        };
    }
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() >= 3
        && ["-", "*", "_"]
            .iter()
            .any(|c| compact.chars().all(|x| x.to_string() == *c))
    {
        return MdLine::Rule;
    }
    if let Some(rest) = trimmed.strip_prefix('>') {
        return MdLine::Quote(rest.trim_start().to_string());
    }
    let depth = (line.len() - trimmed.len()) / 2;
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(bullet) {
            return MdLine::Item {
                depth,
                marker: "·".into(),
                text: rest.trim_start().to_string(),
            };
        }
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && let Some(rest) = trimmed[digits..].strip_prefix(". ")
    {
        return MdLine::Item {
            depth,
            marker: trimmed[..digits + 1].to_string(),
            text: rest.trim_start().to_string(),
        };
    }
    MdLine::Text(line.trim_end().to_string())
}

/// A line without its inline marks and the byte ranges, in the returned
/// text, of each painted stretch. A mark without its closing pair stays
/// as text.
pub fn inline(line: &str) -> (String, Vec<(Range<usize>, Inline)>) {
    let mut out = String::with_capacity(line.len());
    let mut spans = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        // `**` before `*`; a bold or italic stretch does not start or end
        // with a space (`a * b * c` is text).
        let found = [
            ("`", Inline::Code),
            ("**", Inline::Bold),
            ("*", Inline::Italic),
        ]
        .into_iter()
        .find_map(|(mark, kind)| {
            let after = rest.strip_prefix(mark)?;
            let end = after.find(mark)?;
            let inner = &after[..end];
            let padded = inner.starts_with(' ') || inner.ends_with(' ');
            (!inner.is_empty() && (kind == Inline::Code || !padded)).then_some((
                mark.len(),
                inner,
                kind,
            ))
        });
        match found {
            Some((len, inner, kind)) => {
                let start = out.len();
                out.push_str(inner);
                spans.push((start..out.len(), kind));
                rest = &rest[len + inner.len() + len..];
            }
            None => {
                let ch = rest.chars().next().expect("rest is not empty");
                out.push(ch);
                rest = &rest[ch.len_utf8()..];
            }
        }
    }
    (out, spans)
}
