//! How the common text field shows the markdown the user types: lists with
//! their bullet, and bold, italic, code, quotes and headings with their
//! marks dimmed. Only the look: the text stays as it was typed, and is sent
//! that way.

/// The look of a run of text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub struck: bool,
    pub code: bool,
    pub quote: bool,
    /// A mark of the markdown itself (`**`, `#`, a number of a list).
    pub mark: bool,
    /// The dash of a list: a bullet is painted in its place.
    pub bullet: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkedLine {
    /// Bytes of the beginning that stay out of the wrapped text (the indent
    /// and bullet of a list, the `> ` of a quote).
    pub hang: usize,
    /// Length in bytes and look of each run; they cover the line.
    pub runs: Vec<(usize, Look)>,
}

/// What starts a line that goes on in the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefix {
    /// Bytes of the indent, and of the whole prefix.
    pub indent: usize,
    pub len: usize,
    /// The marker of the next item, without the indent (`- `, `3. `).
    pub next: String,
    kind: PrefixKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PrefixKind {
    Bullet,
    Number,
    Quote,
}

/// The list (`- `, `* `, `+ `, `1. `, `1) `) or quote (`> `) prefix of a
/// line, if it has one.
pub fn prefix(line: &str) -> Option<Prefix> {
    let indent = line.len() - line.trim_start_matches(['\t', ' ']).len();
    let rest = &line[indent..];
    for (mark, kind) in [
        ("- ", PrefixKind::Bullet),
        ("* ", PrefixKind::Bullet),
        ("+ ", PrefixKind::Bullet),
        ("> ", PrefixKind::Quote),
    ] {
        if rest.starts_with(mark) {
            return Some(Prefix {
                indent,
                len: indent + mark.len(),
                next: mark.into(),
                kind,
            });
        }
    }
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let end = rest.get(digits..digits + 2)?;
    if !(1..=3).contains(&digits) || !matches!(end, ". " | ") ") {
        return None;
    }
    let number: u32 = rest[..digits].parse().ok()?;
    Some(Prefix {
        indent,
        len: indent + digits + 2,
        next: format!("{}{end}", number + 1),
        kind: PrefixKind::Number,
    })
}

/// The look of every line of `text`.
pub fn marked_lines(text: &str) -> Vec<MarkedLine> {
    let mut fenced = false;
    text.split('\n')
        .map(|line| {
            let code = Look {
                code: true,
                ..Default::default()
            };
            let mark = Look {
                mark: true,
                ..Default::default()
            };
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                return whole(line, mark);
            }
            if fenced {
                return whole(line, code);
            }
            marked_line(line, mark)
        })
        .collect()
}

fn whole(line: &str, look: Look) -> MarkedLine {
    let mut out = MarkedLine::default();
    push(&mut out.runs, line.len(), look);
    out
}

fn marked_line(line: &str, mark: Look) -> MarkedLine {
    let mut out = MarkedLine::default();
    let mut base = Look::default();
    let mut at = 0;
    if let Some(prefix) = prefix(line) {
        out.hang = prefix.len;
        at = prefix.len;
        push(&mut out.runs, prefix.indent, Look::default());
        if prefix.kind == PrefixKind::Bullet {
            let bullet = Look {
                bullet: true,
                ..Default::default()
            };
            push(&mut out.runs, 1, bullet);
            push(&mut out.runs, 1, Look::default());
        } else {
            push(&mut out.runs, prefix.len - prefix.indent, mark);
        }
        base.quote = prefix.kind == PrefixKind::Quote;
    } else {
        let level = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&level) && line[level..].starts_with(' ') {
            push(&mut out.runs, level + 1, mark);
            at = level + 1;
            base.bold = true;
        }
    }
    inline(&line[at..], base, &mut out.runs);
    out
}

/// Bold, italic, struck and code inside a line; not one inside another.
fn inline(text: &str, base: Look, runs: &mut Vec<(usize, Look)>) {
    let mut at = 0;
    let mut plain = 0;
    while at < text.len() {
        let rest = &text[at..];
        let before = text[..at].chars().next_back();
        let found = ["`", "**", "__", "~~", "*", "_"]
            .into_iter()
            .find(|m| rest.starts_with(m))
            .and_then(|m| closing(rest, m, before).map(|end| (m, end)));
        let Some((marker, end)) = found else {
            // Not the half of a longer mark: `**` without its end is text.
            let same = rest.chars().next().unwrap_or_default();
            let skip = rest.chars().take_while(|c| *c == same).count();
            let marks = matches!(same, '`' | '*' | '_' | '~');
            at += same.len_utf8() * if marks { skip } else { 1 };
            continue;
        };
        push(runs, at - plain, base);
        let mark = Look { mark: true, ..base };
        let look = match marker {
            "`" => Look { code: true, ..base },
            "**" | "__" => Look { bold: true, ..base },
            "~~" => Look {
                struck: true,
                ..base
            },
            _ => Look {
                italic: true,
                ..base
            },
        };
        push(runs, marker.len(), mark);
        push(runs, end - marker.len(), look);
        push(runs, marker.len(), mark);
        at += end + marker.len();
        plain = at;
    }
    push(runs, text.len() - plain, base);
}

/// Where the mark that closes `marker`, at the start of `text`, begins.
/// As in markdown, the text touches its marks, and `_` or `*` inside a word
/// (`un_nombre`) are letters like any other.
fn closing(text: &str, marker: &str, before: Option<char>) -> Option<usize> {
    let inner = &text[marker.len()..];
    let code = marker == "`";
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    if !code && (word(before) || space(inner.chars().next())) {
        return None;
    }
    let same = marker.chars().next()?;
    let mut from = 0;
    while let Some(found) = inner[from..].find(marker) {
        let end = from + found;
        let after = inner[end + marker.len()..].chars().next();
        let last = inner[..end].chars().next_back();
        if end > 0 && (code || (!space(last) && !word(after) && after != Some(same))) {
            return Some(marker.len() + end);
        }
        from = end + marker.len();
    }
    None
}

fn push(runs: &mut Vec<(usize, Look)>, len: usize, look: Look) {
    if len == 0 {
        return;
    }
    match runs.last_mut() {
        Some((last, same)) if *same == look => *last += len,
        _ => runs.push((len, look)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces of a line with a letter for each look.
    fn pieces(line: &str) -> Vec<(String, &'static str)> {
        let marked = &marked_lines(line)[0];
        let mut at = 0;
        let out = marked
            .runs
            .iter()
            .map(|(len, look)| {
                let text = line[at..at + len].to_string();
                at += len;
                let name = match look {
                    Look { mark: true, .. } => "mark",
                    Look { bullet: true, .. } => "bullet",
                    Look { code: true, .. } => "code",
                    Look { bold: true, .. } => "bold",
                    Look { italic: true, .. } => "italic",
                    Look { struck: true, .. } => "struck",
                    Look { quote: true, .. } => "quote",
                    _ => "",
                };
                (text, name)
            })
            .collect();
        assert_eq!(at, line.len(), "the runs cover «{line}»");
        out
    }

    fn looks(line: &str) -> Vec<String> {
        pieces(line)
            .into_iter()
            .filter(|(_, look)| !look.is_empty())
            .map(|(text, look)| format!("{look}:{text}"))
            .collect()
    }

    #[test]
    fn lists_numbers_and_quotes_hang() {
        assert_eq!(looks("\t- añade"), ["bullet:-"]);
        assert_eq!(marked_lines("\t- añade")[0].hang, 3);
        assert_eq!(looks("12. doce"), ["mark:12. "]);
        assert_eq!(marked_lines("12. doce")[0].hang, 4);
        assert_eq!(looks("> cita"), ["mark:> ", "quote:cita"]);
        for plain in ["-sin espacio", "1.5 litros", "1234. año", "", "ñ"] {
            assert_eq!(marked_lines(plain)[0].hang, 0, "{plain}");
            assert!(looks(plain).is_empty(), "{plain}");
        }
        assert_eq!(prefix("9) nueve").unwrap().next, "10) ");
    }

    #[test]
    fn inline_marks() {
        assert_eq!(
            looks("un **ñu** y `a*b*` o _así_ ~~no~~"),
            [
                "mark:**",
                "bold:ñu",
                "mark:**",
                "mark:`",
                "code:a*b*",
                "mark:`",
                "mark:_",
                "italic:así",
                "mark:_",
                "mark:~~",
                "struck:no",
                "mark:~~"
            ]
        );
        for plain in [
            "un_nombre_largo",
            "2 * 3 * 4",
            "**",
            "** a **",
            "`",
            "a*b*c",
            "**sin fin",
        ] {
            assert!(looks(plain).is_empty(), "{plain}: {:?}", looks(plain));
        }
        assert_eq!(looks("## Título"), ["mark:## ", "bold:Título"]);
    }

    #[test]
    fn fences_are_code_until_they_close() {
        let lines = marked_lines("```sh\n- ls **x**\n```\n- uno");
        assert!(lines[0].runs[0].1.mark);
        assert!(lines[1].runs[0].1.code && lines[1].runs.len() == 1 && lines[1].hang == 0);
        assert_eq!(lines[3].hang, 2);
    }
}
