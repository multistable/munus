// SPDX-License-Identifier: Apache-2.0
//! A wake's call and a door's answer to it as they travel over HTTP: the examples of each, an
//! answer read from an answer's body, and the compatibility rule on their schemas.

use munus_wire::{Answer, Call, Called};
use serde_json::json;

use crate::fixtures::{newer_written_back, refused, written_back, written_by_the_library};
use crate::shapes::shape_breaks;

const CALL_VALID: &str = include_str!("../../../fixtures/call/valid.ndjson");
const CALL_NEWER: &str = include_str!("../../../fixtures/call/newer.json");
const CALL_INVALID: &str = include_str!("../../../fixtures/call/invalid.json");
const CALLED_VALID: &str = include_str!("../../../fixtures/called/valid.ndjson");
const CALLED_NEWER: &str = include_str!("../../../fixtures/called/newer.json");
const CALLED_INVALID: &str = include_str!("../../../fixtures/called/invalid.json");

written_by_the_library!(Call, Called);

/// Every valid call and every valid answer is written back byte for byte.
///
/// Scenario: the calls that every language reads as valid, one a line: a first attempt, and a
/// fourth whose answer counts until the largest time of 64 bits; and the one answer, `ok` (§8.4,
/// rule 7).
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - both calls name the wake of `t1` at `review/c7`, attempts 1 and 4;
/// - the answer is `ok`.
#[test]
fn every_valid_call_and_answer_is_written_back_byte_for_byte() {
    let calls: Vec<Call> = written_back(CALL_VALID).unwrap();
    let answers: Vec<Called> = written_back(CALLED_VALID).unwrap();

    let named: Vec<(&str, &str, u64)> = (calls.iter())
        .map(|call| {
            (
                call.wake.as_str(),
                call.address.as_str(),
                call.attempt.get(),
            )
        })
        .collect();
    let replies: Vec<Answer> = answers.iter().map(|called| called.reply).collect();
    assert_eq!(named, [("t1", "review/c7", 1), ("t1", "review/c7", 4)]);
    assert_eq!(calls[1].counts_until.get(), u64::MAX);
    assert_eq!(replies, [Answer::Ok]);
}

/// A newer call or answer is written back without what it added, and an invalid one is refused
/// for its reason.
///
/// Scenario: a call and an answer each with a field this version does not know; and the calls
/// and answers that every language must refuse: a call with no time, an attempt given as a JSON
/// number, an empty wake, a bell, a list; an answer with no reply, a bell's reply, and `ok` in
/// capitals.
///
/// Expected behavior:
/// - each newer line is written back as its line written back: one of each;
/// - each invalid example is refused for its reason: five calls and three answers.
#[test]
fn a_newer_call_is_written_back_without_what_it_added_and_an_invalid_one_refused() {
    assert_eq!(newer_written_back::<Call>(CALL_NEWER), Ok(1));
    assert_eq!(newer_written_back::<Called>(CALLED_NEWER), Ok(1));
    assert_eq!(refused::<Call>(CALL_INVALID), Ok(5));
    assert_eq!(refused::<Called>(CALLED_INVALID), Ok(3));
}

/// An answer is read from an answer's body, and anything else is none, a bell's reply among them.
///
/// Scenario: the bodies of `ok`, of `ok` with a field a later version added, of a bell's reply
/// `taken`, of `ok` in capitals, of a body of no JSON, of an empty body, of the answer alone as a
/// JSON string, and of a list (§8.4, rule 7).
///
/// Expected behavior:
/// - the first two are `ok`; every other is none.
#[test]
fn an_answer_is_read_from_an_answer_s_body_and_anything_else_is_none() {
    let bodies: [&[u8]; 8] = [
        br#"{"reply":"ok"}"#,
        br#"{"reply":"ok","run":"r7"}"#,
        br#"{"reply":"taken"}"#,
        br#"{"reply":"OK"}"#,
        b"ok",
        b"",
        br#""ok""#,
        br#"[{"reply":"ok"}]"#,
    ];

    let read = bodies.map(Called::read);

    assert_eq!(
        read,
        [
            Some(Answer::Ok),
            Some(Answer::Ok),
            None,
            None,
            None,
            None,
            None,
            None
        ]
    );
}

/// A call's and an answer's schemas change only in a way that an older client can read (OUT-003).
///
/// Scenario: the schemas that the types derive, each held by the crate's one compatibility test
/// against itself after one change: the call's `attempt` made a JSON integer; the answer no
/// longer required; and an optional field added to each.
///
/// Expected behavior:
/// - the call breaks once, at `attempt`, whose `type` changed;
/// - the answer breaks once, as `reply` is no longer required;
/// - neither added field breaks.
#[test]
fn a_call_s_schemas_change_only_as_an_older_client_reads() {
    let integer = shape_breaks("call", |schema| {
        schema["properties"]["attempt"]["type"] = json!("integer");
    })
    .unwrap();
    let optional = shape_breaks("called", |schema| {
        schema["required"] = json!([]);
    })
    .unwrap();
    let added = ["call", "called"].map(|name| {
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
