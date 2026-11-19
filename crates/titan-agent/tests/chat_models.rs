//! Own tests of the chat's pure models (the acceptance tests are in
//! `chat_acceptance.rs`).

use std::collections::BTreeMap;

use titan_agent::chat::{field_hint, question_answers};
use titan_agent::composer_menu::{Selection, still_open, trigger, window};
use titan_agent_core::chat::{ChatState, ChatStatus, Question};

fn question(id: &str) -> Question {
    Question {
        id: id.into(),
        header: "H".into(),
        question: "¿?".into(),
        options: vec![],
        other: true,
    }
}

#[test]
fn questions_are_answered_only_when_all_have_a_choice() {
    let questions = [question("a"), question("b")];
    let mut chosen = BTreeMap::from([("a".to_string(), "Rojo".to_string())]);
    assert_eq!(question_answers(&questions, &chosen), None);
    chosen.insert("b".into(), "   ".into());
    assert_eq!(question_answers(&questions, &chosen), None, "blank «otra»");
    chosen.insert("b".into(), " mi texto ".into());
    let answers = question_answers(&questions, &chosen).unwrap();
    assert_eq!(answers["b"], "mi texto");
}

#[test]
fn the_menu_window_follows_the_selection() {
    let mut s = Selection::new(12);
    assert_eq!(window(&s, 9), 0..9);
    for _ in 0..10 {
        s.down();
    }
    assert_eq!(s.index, 10);
    assert_eq!(window(&s, 9), 2..11);
    s.up(); // 9
    assert!(window(&s, 9).contains(&9));
    assert_eq!(window(&Selection::new(3), 9), 0..3);
    assert_eq!(window(&Selection::new(0), 9), 0..0);
}

#[test]
fn a_trigger_left_behind_by_the_cursor_is_no_longer_open() {
    let text = "mira @a";
    let t = trigger(text, text.len()).unwrap();
    assert!(still_open(&t, text, text.len()));
    assert!(!still_open(&t, text, 0), "Home: the menu must not accept");
}

#[test]
fn the_field_hint_says_when_the_message_goes() {
    let mut state = ChatState::default();
    assert!(field_hint(&state, "sol").starts_with("escribe a sol… · /"));
    state.status = ChatStatus::Working;
    assert_eq!(
        field_hint(&state, "sol"),
        "escribe a sol… · se enviará al acabar el turno"
    );
}
