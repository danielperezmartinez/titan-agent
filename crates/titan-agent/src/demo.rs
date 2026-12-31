//! Demo-only variables of the window, for the demo kit (scripts/demo/):
//! `TITAN_AGENT_DEMO_SIZE` (initial window size) and `TITAN_AGENT_DEMO_KEYS`
//! (keys applied to the window after it opens). Parsing lives here, without
//! a window, so it is tested; `main.rs` only applies the result.

use std::time::Duration;

use gpui::{Keystroke, Modifiers};

/// One step of a key script.
#[derive(Debug, Clone, PartialEq)]
pub enum DemoStep {
    /// A keystroke dispatched to the window as if it were pressed.
    Key(Keystroke),
    /// The left button of the mouse or a move with it pressed, at a point of
    /// the window in logical pixels.
    Mouse(MouseStep, f32, f32),
    /// The wheel over a point: lines down (up when negative).
    Wheel(f32, f32, f32),
    /// Wait before the next step.
    Pause(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseStep {
    Down,
    /// The right button.
    Right,
    Drag,
    Up,
}

// From a phone's narrow window (Fase 4) to an 8K screen.
const WIDTH: std::ops::RangeInclusive<u32> = 320..=7680;
const HEIGHT: std::ops::RangeInclusive<u32> = 320..=4320;
const MAX_PAUSE_MS: u64 = 10_000;
const NAMED_KEYS: [&str; 15] = [
    "f2",
    "enter",
    "tab",
    "escape",
    "backspace",
    "delete",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "space",
];

/// Parses `<width>x<height>` in logical pixels, within 320..=7680 by
/// 320..=4320.
pub fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let bad = || format!("tamaño no válido: «{text}» (se espera ANCHOxALTO, p. ej. 1100x800)");
    let (w, h) = text.split_once('x').ok_or_else(bad)?;
    let number = |part: &str| -> Result<u32, String> {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        part.parse().map_err(|_| bad())
    };
    let (w, h) = (number(w)?, number(h)?);
    if !WIDTH.contains(&w) || !HEIGHT.contains(&h) {
        return Err(format!(
            "tamaño fuera de rango: {w}x{h} (ancho {}..={}, alto {}..={})",
            WIDTH.start(),
            WIDTH.end(),
            HEIGHT.start(),
            HEIGHT.end()
        ));
    }
    Ok((w, h))
}

/// Parses a key script: plain text is typed character by character,
/// `{[ctrl-][alt-][shift-]key}` presses a named key or a single character,
/// `{pause N}` waits N ms (0..=10000), `{down X Y}`, `{drag X Y}` and
/// `{up X Y}` use the left button of the mouse at that point,
/// `{right X Y}` clicks with the right one, `{wheel X Y N}`
/// turns the wheel N lines down there (up when negative), and `{{` / `}}`
/// type a brace.
pub fn parse_keys(script: &str) -> Result<Vec<DemoStep>, String> {
    let mut steps = Vec::new();
    let mut chars = script.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                steps.push(DemoStep::Key(typed('{')));
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                steps.push(DemoStep::Key(typed('}')));
            }
            '}' => return Err("llave «}» suelta (para escribirla, «}}»)".into()),
            '{' => {
                let mut inner = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) => inner.push(c),
                        None => return Err(format!("llave sin cerrar: «{{{inner}»")),
                    }
                }
                steps.push(braced(&inner)?);
            }
            '\n' | '\r' | '\t' => {
                return Err(
                    "salto de línea o tabulador en el texto: usa {enter}, {shift-enter} o {tab}"
                        .into(),
                );
            }
            c => steps.push(DemoStep::Key(typed(c))),
        }
    }
    Ok(steps)
}

/// The keystroke that types one character.
fn typed(c: char) -> Keystroke {
    if c == ' ' {
        return Keystroke {
            modifiers: Modifiers::default(),
            key: "space".into(),
            key_char: Some(" ".into()),
        };
    }
    Keystroke {
        modifiers: Modifiers {
            shift: c.is_uppercase(),
            ..Modifiers::default()
        },
        key: c.to_lowercase().collect(),
        key_char: Some(c.to_string()),
    }
}

/// What goes between braces: a pause, the mouse or a named key with modifiers.
fn braced(inner: &str) -> Result<DemoStep, String> {
    if let Some(text) = inner.strip_prefix("pause ") {
        let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        return match text.parse::<u64>() {
            Ok(ms) if digits && ms <= MAX_PAUSE_MS => {
                Ok(DemoStep::Pause(Duration::from_millis(ms)))
            }
            _ => Err(format!(
                "pausa no válida: «{{{inner}}}» (0..={MAX_PAUSE_MS} ms)"
            )),
        };
    }
    for (name, step) in [
        ("down ", MouseStep::Down),
        ("right ", MouseStep::Right),
        ("drag ", MouseStep::Drag),
        ("up ", MouseStep::Up),
    ] {
        if let Some(point) = inner.strip_prefix(name) {
            let number = |text: &str| text.parse::<u16>().ok().map(f32::from);
            return point
                .split_once(' ')
                .and_then(|(x, y)| Some(DemoStep::Mouse(step, number(x)?, number(y)?)))
                .ok_or_else(|| format!("punto no válido: «{{{inner}}}» (se espera X Y)"));
        }
    }
    if let Some(wheel) = inner.strip_prefix("wheel ") {
        let parts: Vec<&str> = wheel.split(' ').collect();
        let parsed = match parts[..] {
            [x, y, lines] => x.parse::<u16>().ok().zip(y.parse::<u16>().ok()).zip(
                lines
                    .parse::<i16>()
                    .ok()
                    .filter(|_| !lines.starts_with('+')),
            ),
            _ => None,
        };
        return parsed
            .map(|((x, y), lines)| DemoStep::Wheel(x.into(), y.into(), lines.into()))
            .ok_or_else(|| format!("rueda no válida: «{{{inner}}}» (se espera X Y LÍNEAS)"));
    }
    let unknown = || format!("tecla desconocida: «{{{inner}}}»");
    let mut modifiers = Modifiers::default();
    let mut rest = inner;
    loop {
        let flag = if let Some(r) = rest.strip_prefix("ctrl-") {
            rest = r;
            &mut modifiers.control
        } else if let Some(r) = rest.strip_prefix("alt-") {
            rest = r;
            &mut modifiers.alt
        } else if let Some(r) = rest.strip_prefix("shift-") {
            rest = r;
            &mut modifiers.shift
        } else {
            break;
        };
        if *flag {
            return Err(format!("modificador repetido: «{{{inner}}}»"));
        }
        *flag = true;
    }
    let mut chars = rest.chars();
    let single = matches!(
        (chars.next(), chars.next()),
        (Some(c), None) if !c.is_control() && !c.is_whitespace()
    );
    if !single && !NAMED_KEYS.contains(&rest) {
        return Err(unknown());
    }
    Ok(DemoStep::Key(Keystroke {
        modifiers,
        key: rest.to_lowercase(),
        key_char: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(step: &DemoStep) -> &Keystroke {
        match step {
            DemoStep::Key(k) => k,
            other => panic!("not a key: {other:?}"),
        }
    }

    #[test]
    fn mouse_steps_take_a_point() {
        assert_eq!(
            parse_keys("{down 10 20}{drag 10 90}{up 10 90}{down}").unwrap()[..3],
            [
                DemoStep::Mouse(MouseStep::Down, 10., 20.),
                DemoStep::Mouse(MouseStep::Drag, 10., 90.),
                DemoStep::Mouse(MouseStep::Up, 10., 90.),
            ]
        );
        for bad in ["{down 10}", "{drag -1 5}", "{up a b}", "{up 1 2 3}"] {
            assert!(parse_keys(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_wheel_takes_a_point_and_lines() {
        assert_eq!(
            parse_keys("{wheel 10 20 -3}").unwrap(),
            [DemoStep::Wheel(10., 20., -3.)]
        );
        for bad in ["{wheel 10 20}", "{wheel 10 20 +3}", "{wheel 1 2 3 4}"] {
            assert!(parse_keys(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_dash_after_modifiers_is_the_key() {
        let steps = parse_keys("{ctrl--}").unwrap();
        assert_eq!(key(&steps[0]).key, "-");
        assert!(key(&steps[0]).modifiers.control);
        // A modifier name alone is a single-letter key only when it is one.
        assert!(parse_keys("{ctrl-}").is_err());
        assert!(parse_keys("{pause -1}").is_err());
        assert!(parse_keys("{pause +5}").is_err());
        assert!(parse_keys("{Enter}").is_err());
    }
}
