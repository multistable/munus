// SPDX-License-Identifier: Apache-2.0
//! A bell and a door's reply as they travel over HTTP: the examples of each, a reply read from an
//! answer's body, and the compatibility rule on their schemas; and, beside them, a wake's call and
//! the door's answer to it (`calls`).

use munus_wire::{Bell, Reply, Rung};
use serde_json::json;

use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};
use crate::shapes::shape_breaks;

mod calls;

const BELL_VALID: &str = include_str!("../../fixtures/bell/valid.ndjson");
const BELL_NEWER: &str = include_str!("../../fixtures/bell/newer.json");
const BELL_INVALID: &str = include_str!("../../fixtures/bell/invalid.json");
const RUNG_VALID: &str = include_str!("../../fixtures/rung/valid.ndjson");
const RUNG_NEWER: &str = include_str!("../../fixtures/rung/newer.json");
const RUNG_INVALID: &str = include_str!("../../fixtures/rung/invalid.json");

written_by_the_library!(Bell, Rung);

/// Every valid bell and every valid reply is written back byte for byte.
///
/// Scenario: the bells that every language reads as valid, one a line: a first attempt, and a
/// fourth whose reply counts until the largest time of 64 bits; and the three replies (§8.4,
/// rules 1 and 2).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the bells name the hands `h1` and `h9`, both for `t1` at `review/c7`, attempts 1 and 4;
/// - the replies are `taken`, `refused` and `gone`.
#[test]
fn every_valid_bell_and_reply_is_written_back_byte_for_byte() {
    let bells: Vec<Bell> = written_back(BELL_VALID).unwrap();
    let rungs: Vec<Rung> = written_back(RUNG_VALID).unwrap();

    let named: Vec<(&str, &str, &str, u64)> = (bells.iter())
        .map(|bell| {
            (
                bell.hand.as_str(),
                bell.task.as_str(),
                bell.address.as_str(),
                bell.attempt.get(),
            )
        })
        .collect();
    let replies: Vec<Reply> = rungs.iter().map(|rung| rung.reply).collect();
    assert_eq!(
        named,
        [("h1", "t1", "review/c7", 1), ("h9", "t1", "review/c7", 4)]
    );
    assert_eq!(bells[1].counts_until.get(), u64::MAX);
    assert_eq!(replies, Reply::ALL);
}

/// A newer bell or reply is written back without what it added, and an invalid one is refused in
/// the words its example states.
///
/// Scenario: a bell and a reply each with a field this version does not know; and the bells and
/// replies that every language must refuse: a bell with no time, an attempt given as a JSON
/// number, an empty hand and a list; a reply that names none, an unknown one and one in capitals.
///
/// Expected behavior:
/// - each newer line is written back as its line written back: one of each;
/// - each invalid example is refused for its reason: four bells and three replies.
#[test]
fn a_newer_bell_is_written_back_without_what_it_added_and_an_invalid_one_refused() {
    assert_eq!(newer_written_back::<Bell>(BELL_NEWER), Ok(1));
    assert_eq!(newer_written_back::<Rung>(RUNG_NEWER), Ok(1));
    assert_eq!(refused::<Bell>(BELL_INVALID), Ok(4));
    assert_eq!(refused::<Rung>(RUNG_INVALID), Ok(3));
}

/// A reply is read from an answer's body, and anything else is no reply.
///
/// Scenario: the bodies of the three replies, of a reply with a field a later version added, and
/// of an unknown reply, a reply in capitals, a body of no JSON, an empty body, the reply alone as
/// a JSON string, and a list (§8.4, rule 2).
///
/// Expected behavior:
/// - the first four are their replies; every other is no reply.
#[test]
fn a_reply_is_read_from_an_answer_s_body_and_anything_else_is_no_reply() {
    let bodies: [&[u8]; 10] = [
        br#"{"reply":"taken"}"#,
        br#"{"reply":"refused"}"#,
        br#"{"reply":"gone"}"#,
        br#"{"reply":"taken","run":"r7"}"#,
        br#"{"reply":"later"}"#,
        br#"{"reply":"Taken"}"#,
        b"taken",
        b"",
        br#""taken""#,
        br#"[{"reply":"taken"}]"#,
    ];

    let read = bodies.map(Rung::read);

    assert_eq!(
        read,
        [
            Some(Reply::Taken),
            Some(Reply::Refused),
            Some(Reply::Gone),
            Some(Reply::Taken),
            None,
            None,
            None,
            None,
            None,
            None
        ]
    );
}

/// A bell's and a reply's schemas change only in a way that an older client can read (OUT-003).
///
/// Scenario: the schemas that the types derive, each held by the crate's one compatibility test
/// against itself after one change: the bell's `attempt` made a JSON integer; the reply no longer
/// required; and an optional field added to each.
///
/// Expected behavior:
/// - the bell breaks once, at `attempt`, whose `type` changed;
/// - the reply breaks once, as `reply` is no longer required;
/// - neither added field breaks.
#[test]
fn a_bell_s_schemas_change_only_as_an_older_client_reads() {
    let integer = shape_breaks("bell", |schema| {
        schema["properties"]["attempt"]["type"] = json!("integer");
    })
    .unwrap();
    let optional = shape_breaks("rung", |schema| {
        schema["required"] = json!([]);
    })
    .unwrap();
    let added = ["bell", "rung"].map(|name| {
        shape_breaks(name, |schema| {
            schema["properties"]["at"] = json!({ "type": "string" });
        })
        .unwrap()
    });

    assert_eq!(integer.len(), 1, "{integer:?}");
    assert!(integer[0].starts_with("the shape.attempt:"), "{integer:?}");
    assert_eq!(optional.len(), 1, "{optional:?}");
    assert!(optional[0].contains("`reply`"), "{optional:?}");
    assert_eq!(added, [Vec::<String>::new(), Vec::new()]);
}
