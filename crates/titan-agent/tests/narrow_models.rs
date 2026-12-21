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
