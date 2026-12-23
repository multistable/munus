// SPDX-License-Identifier: Apache-2.0
//! What a server answers its operator's read of a space's health, `health.v1`: the examples every
//! language reads, the sentence that says which of its values callers chose, and its lists' bound.

use munus_wire::{Health, Natural, Open, Position, SHOWN, Text, UNTRUSTED};

use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};

const HEALTH_VALID: &str = include_str!("../../../fixtures/health/valid.ndjson");
const HEALTH_NEWER: &str = include_str!("../../../fixtures/health/newer.json");
const HEALTH_INVALID: &str = include_str!("../../../fixtures/health/invalid.json");

written_by_the_library!(Health);

/// Every valid answer of a space's health is written back byte for byte, and says what it shows.
///
/// Scenario: a quiet space, and one whose oldest task has waited since `1799990000`, two of whose
/// doors read `unreached` with three more, whose oldest due fell due a minute before the read, one
/// of whose tasks is set aside, and whose server has dropped twelve lines.
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the quiet space shows no task waiting, no door, no due time and no task set aside;
/// - the other shows `t1` waiting at `review/c7`, the doors of `r2`, at `review/c7`, and of `r5`,
///   which names no seat, with three more, its oldest due at `1799999940`, `t4` set aside, and
///   twelve lines dropped;
/// - each says which of its values callers chose, in the crate's one sentence.
#[test]
fn every_valid_answer_of_a_space_s_health_is_written_back_byte_for_byte() {
    let answers: Vec<Health> = written_back(HEALTH_VALID).unwrap();

    let [quiet, busy] = answers.as_slice() else {
        panic!("two answers: {answers:?}");
    };
    assert_eq!(quiet.waiting, None);
    assert!(quiet.doors.unreached.is_empty() && quiet.set_aside.tasks.is_empty());
    assert_eq!(quiet.courier.oldest_due, None);
    let waiting = busy.waiting.as_ref().unwrap();
    assert_eq!(
        (
            waiting.id.as_ref().map(Text::as_str),
            waiting.to.as_ref().map(Text::as_str)
        ),
        (Some("t1"), Some("review/c7"))
    );
    let doors: Vec<(&str, Option<&str>)> = (busy.doors.unreached.iter())
        .map(|door| {
            (
                door.registration.as_str(),
                door.seat.as_ref().map(Text::as_str),
            )
        })
        .collect();
    assert_eq!(doors, [("r2", Some("review/c7")), ("r5", None)]);
    assert_eq!(busy.doors.more.get(), 3);
    assert_eq!(
        busy.courier.oldest_due.as_ref().map(Natural::get),
        Some(1_799_999_940)
    );
    let aside = &busy.set_aside.tasks[0];
    assert_eq!(aside.position, Open::Known(Position::SetAside));
    assert_eq!(busy.dropped.get(), 12);
    assert!(
        answers
            .iter()
            .all(|each| each.untrusted.as_str() == UNTRUSTED)
    );
}

/// A newer answer is written back without what it added, and an invalid one is refused in the
/// words its example states.
///
/// Scenario: a quiet space's answer with a field this version does not know at its top, and one
/// with such a field in its doors; and the answers every language must refuse: one that does not
/// say which values callers chose, one that names no release, a count given as a JSON number and
/// a door that names no registration.
///
/// Expected behavior:
/// - each newer line is written back as its line written back: two;
/// - each invalid example is refused for its reason: four.
#[test]
fn a_newer_answer_is_written_back_without_what_it_added_and_an_invalid_one_refused() {
    assert_eq!(newer_written_back::<Health>(HEALTH_NEWER), Ok(2));
    assert_eq!(refused::<Health>(HEALTH_INVALID), Ok(4));
}

/// Each list shows at most ten items, and the sentence on callers' values is a text.
///
/// Scenario: the bound each list of a space's health is cut at, and the sentence its `untrusted`
/// holds.
///
/// Expected behavior:
/// - the bound is ten;
/// - the sentence is a text the wire takes, which names each field that holds a seat.
#[test]
fn each_list_shows_at_most_ten_and_the_sentence_names_each_seat_a_caller_chose() {
    let sentence = Text::new(UNTRUSTED).unwrap();

    assert_eq!(SHOWN, 10);
    for field in ["`from`", "`to`", "`seat`"] {
        assert!(sentence.as_str().contains(field), "{field}");
    }
}
