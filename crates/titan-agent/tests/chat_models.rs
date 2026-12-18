//! Own tests of the chat's pure models (the acceptance tests are in
//! `chat_acceptance.rs`).

use std::collections::BTreeMap;

use titan_agent::chat::{Pick, field_hint, next_tab, pick_answers, question_answers, tab_label};
use titan_agent::composer_menu::{Selection, still_open, trigger, window};
use titan_agent_core::chat::{ChatState, ChatStatus, Question, QuestionOption};

fn question(id: &str) -> Question {
    Question {
        id: id.into(),
        header: "H".into(),
        question: "¿?".into(),
        options: vec![],
        other: true,
        multi: false,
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

fn with_options(id: &str, multi: bool) -> Question {
    let option = |label: &str| QuestionOption {
        label: label.into(),
        description: String::new(),
    };
    Question {
        options: vec![option("Rojo"), option("Azul"), option("Verde")],
        multi,
        ..question(id)
    }
}

#[test]
fn one_choice_replaces_the_other_and_closes_own_words() {
    let q = with_options("a", false);
    let mut pick = Pick::default();
    assert!(pick.other(&q));
    pick.own = Some("Rojo".into());
    assert!(!pick.chosen("Rojo"), "the same words are not the option");
    pick.option(&q, "Azul");
    assert_eq!(pick.own, None);
    pick.option(&q, "Rojo");
    assert_eq!(pick.answer(&q).as_deref(), Some("Rojo"));
    assert!(pick.other(&q));
    assert_eq!(pick.answer(&q), None, "«otra» open and blank");
}

#[test]
fn several_choices_go_in_the_question_order_with_own_words_last() {
    let q = with_options("a", true);
    let mut pick = Pick::default();
    pick.option(&q, "Verde");
    pick.option(&q, "Rojo");
    pick.option(&q, "Azul");
    pick.option(&q, "Azul");
    assert!(pick.other(&q));
    pick.own = Some(" y lila ".into());
    assert_eq!(pick.answer(&q).as_deref(), Some("Rojo, Verde, y lila"));
    assert!(!pick.other(&q), "a second click closes «otra»");
    assert_eq!(pick.answer(&q).as_deref(), Some("Rojo, Verde"));
    let picks = BTreeMap::from([("a".to_string(), pick)]);
    assert_eq!(
        pick_answers(&[q, with_options("b", false)], &picks),
        None,
        "b has no answer"
    );
}

#[test]
fn tabs_go_forward_to_the_review_and_mark_what_is_answered() {
    assert_eq!(next_tab(0, 3), 1);
    assert_eq!(next_tab(2, 3), 3, "after the last, the review");
    assert_eq!(next_tab(3, 3), 3);
    let mut q = question("a");
    assert_eq!(tab_label(&q, 0, true), "[x] H");
    q.header = " ".into();
    assert_eq!(tab_label(&q, 1, false), "[ ] pregunta 2");
}
