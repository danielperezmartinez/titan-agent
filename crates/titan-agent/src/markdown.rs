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
    /// A table, already drawn: its lines, with every column as wide as its
    /// widest cell.
    Table(Vec<String>),
    /// A table in the narrow window ([`parse_narrow`]): each row as its
    /// cells with their column's header, `(header, cell)`.
    Records(Vec<Vec<(String, String)>>),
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
    parse_in(text, false)
}

/// [`parse`] for a narrow window, where nothing scrolls sideways: a table
/// comes as [`MdLine::Records`], one per row under its header.
pub fn parse_narrow(text: &str) -> Vec<MdLine> {
    parse_in(text, true)
}

fn parse_in(text: &str, records: bool) -> Vec<MdLine> {
    let mut lines = Vec::new();
    let mut code: Option<Vec<String>> = None;
    let source: Vec<&str> = text.lines().collect();
    let mut next = 0;
    while next < source.len() {
        let line = source[next];
        next += 1;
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
        // A table is its header, the line of dashes and its rows.
        if trimmed.starts_with('|')
            && let Some(dashes) = source.get(next).filter(|l| is_dashes(l))
        {
            let columns = cells(dashes).len();
            let mut rows = vec![cells(line)];
            next += 1;
            while let Some(row) = source.get(next).filter(|l| l.trim_start().starts_with('|')) {
                rows.push(cells(row));
                next += 1;
            }
            lines.push(if records {
                MdLine::Records(as_records(rows))
            } else {
                MdLine::Table(draw_table(rows, columns))
            });
            continue;
        }
        lines.push(parse_line(line));
    }
    if let Some(block) = code {
        lines.push(MdLine::Code(block));
    }
    lines
}

/// The rows of a table under its header, without the empty cells.
fn as_records(mut rows: Vec<Vec<String>>) -> Vec<Vec<(String, String)>> {
    let header = rows.remove(0);
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .enumerate()
                .filter(|(_, cell)| !cell.is_empty())
                .map(|(i, cell)| (header.get(i).cloned().unwrap_or_default(), cell))
                .collect()
        })
        .collect()
}

/// Characters of a cell in one line of a table; a longer one takes more
/// lines.
const CELL_WIDTH: usize = 44;

/// `|---|:-:|`: the line under a table's header.
fn is_dashes(line: &str) -> bool {
    let line = line.trim();
    line.starts_with('|') && line.contains('-') && line.chars().all(|c| "|-: ".contains(c))
}

/// The cells of a row, without their inline marks.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim().trim_start_matches('|');
    let line = line.strip_suffix('|').unwrap_or(line);
    let mut cells = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cells.last_mut().expect("one cell").push('|');
            }
            '|' => cells.push(String::new()),
            c => cells.last_mut().expect("one cell").push(c),
        }
    }
    cells.iter().map(|cell| inline(cell.trim()).0).collect()
}

/// `text` in lines of [`CELL_WIDTH`] at most, broken between words.
fn wrap_cell(text: &str) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let line = lines.last_mut().expect("one line");
            let used = line.chars().count();
            let space = usize::from(used > 0);
            if used + space + word.len() <= CELL_WIDTH {
                if space == 1 {
                    line.push(' ');
                }
                line.extend(word.iter());
                break;
            }
            if used > 0 {
                lines.push(String::new());
                continue;
            }
            // A word longer than a line.
            line.extend(word.drain(..CELL_WIDTH));
            lines.push(String::new());
        }
    }
    lines
}

fn draw_table(rows: Vec<Vec<String>>, columns: usize) -> Vec<String> {
    let rows: Vec<Vec<Vec<String>>> = rows
        .into_iter()
        .map(|row| {
            let mut row: Vec<_> = row.iter().take(columns).map(|c| wrap_cell(c)).collect();
            row.resize(columns, vec![String::new()]);
            row
        })
        .collect();
    let width = |column: usize| {
        rows.iter()
            .flat_map(|row| &row[column])
            .map(|line| line.chars().count())
            .max()
            .unwrap_or(0)
    };
    let widths: Vec<usize> = (0..columns).map(width).collect();
    let rule = |left: &str, middle: &str, right: &str| {
        let bars: Vec<String> = widths.iter().map(|w| "─".repeat(w + 2)).collect();
        format!("{left}{}{right}", bars.join(middle))
    };
    let mut lines = vec![rule("┌", "┬", "┐")];
    for (n, row) in rows.iter().enumerate() {
        if n > 0 {
            lines.push(rule("├", "┼", "┤"));
        }
        let height = row.iter().map(Vec::len).max().unwrap_or(1);
        for at in 0..height {
            let line: Vec<String> = row
                .iter()
                .zip(&widths)
                .map(|(cell, width)| {
                    let text = cell.get(at).map_or("", String::as_str);
                    format!(" {text}{} ", " ".repeat(width - text.chars().count()))
                })
                .collect();
            lines.push(format!("│{}│", line.join("│")));
        }
    }
    lines.push(rule("└", "┴", "┘"));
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
