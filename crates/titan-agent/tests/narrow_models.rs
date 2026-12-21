//! The director's own tests of the narrow window's pure models (the
//! acceptance tests are in `narrow_acceptance.rs`).

use titan_agent::markdown::{MdLine, parse, parse_narrow};

#[test]
fn a_table_in_the_narrow_window_is_one_record_per_row() {
    let text = "Antes\n| Opción | Orden | Alias |\n|---|---|---|\n| Conjunto | se conserva | |\n| Ordenar | se pierde | el último |\nDespués";
    let lines = parse_narrow(text);
    assert_eq!(lines[0], MdLine::Text("Antes".into()));
    assert_eq!(
        lines[1],
        MdLine::Records(vec![
            vec![
                ("Opción".into(), "Conjunto".into()),
                ("Orden".into(), "se conserva".into()),
            ],
            vec![
                ("Opción".into(), "Ordenar".into()),
                ("Orden".into(), "se pierde".into()),
                ("Alias".into(), "el último".into()),
            ],
        ])
    );
    assert_eq!(lines[2], MdLine::Text("Después".into()));
    // The wide window keeps drawing it.
    assert!(matches!(parse(text)[1], MdLine::Table(_)));
}

#[test]
fn the_narrow_parse_is_the_wide_one_without_tables() {
    let text = "# Título\n- uno\n```\ncódigo\n```\n> cita";
    assert_eq!(parse_narrow(text), parse(text));
}

#[test]
fn the_editor_buttons_write_over_the_selection_or_at_the_line_start() {
    use titan_agent::narrow::tool_insert;
    let text = "uno\ndos tres";
    // `/` and `@` replace the selection, wherever it is.
    assert_eq!(tool_insert(text, 4..7, "/", false), Some(4..7));
    assert_eq!(tool_insert(text, 2..2, "@", false), Some(2..2));
    // `- lista` goes to the start of the cursor's line, once.
    assert_eq!(tool_insert(text, 8..8, "- ", true), Some(4..4));
    assert_eq!(tool_insert(text, 1..1, "- ", true), Some(0..0));
    assert_eq!(tool_insert("uno\n- dos", 9..9, "- ", true), None);
    assert_eq!(tool_insert("", 0..0, "- ", true), Some(0..0));
}
