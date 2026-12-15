// SPDX-License-Identifier: Apache-2.0
//! What a card says its address is for, and the read of an address's card: each enters the
//! published shapes as an addition that a client written before it reads.

use munus_wire::{Card, CardSeen, Purpose, Read, Seen, Signal, Skill, Thing};
use serde_json::json;

use crate::compat::breaks;
use crate::derived;

/// The fields that say what an address is for, each of a card and of a card seen.
const PURPOSE: [&str; 6] = ["name", "summary", "version", "skills", "accepts", "gives"];

/// What a card says its address is for, and a read of a card, enter the published shapes as no
/// break, and a field of it made required would break.
///
/// Scenario: the schema of a signal, against itself with a card's six new fields taken out; the
/// schemas of a read and of what is seen, each against itself with the member `card` taken out and
/// its key left out of the catch-all; and the schema of a signal with a card's `name` made required
/// (§12).
///
/// Expected behavior:
/// - none of the three breaks, so that a client of the version before sends its card as it did, and
///   reads a card as a thing it does not know;
/// - `name` made required breaks once, naming it.
#[test]
fn a_card_s_purpose_and_its_read_enter_as_no_break() {
    let without_card = |name: &str, sum: &[&str]| {
        let derived = derived::schema(name).unwrap();
        let mut before = derived.clone();
        let at = sum.iter().fold(&mut before, |value, key| &mut value[*key]);
        let members = at["anyOf"][0]["oneOf"].as_array_mut().unwrap();
        members.retain(|member| member["required"] != json!(["card"]));
        let known = at["anyOf"][1]["propertyNames"]["not"]["enum"]
            .as_array_mut()
            .unwrap();
        known.retain(|key| key != "card");
        breaks(&before, &derived)
    };
    let signal = derived::schema("signal").unwrap();
    let mut before = signal.clone();
    let fields = before["$defs"]["Card"]["properties"].as_object_mut();
    fields
        .unwrap()
        .retain(|field, _| !PURPOSE.contains(&field.as_str()));
    let mut required = signal.clone();
    required["$defs"]["Card"]["required"]
        .as_array_mut()
        .unwrap()
        .push(json!("name"));

    let entered = [
        breaks(&before, &signal),
        without_card("read", &["$defs", "Thing"]),
        without_card("seen", &[]),
    ];
    let broke = breaks(&signal, &required);

    assert_eq!(entered, [const { Vec::<String>::new() }; 3]);
    assert_eq!(broke.len(), 1);
    assert!(broke[0].contains("`name`"), "{broke:?}");
}

/// What is seen of a card is all the card says, and never whose it is.
///
/// Scenario: a card of the registration `r1` with every field, as its runtime sends it, and what is
/// seen of it (§12).
///
/// Expected behavior:
/// - what is seen holds each field of the card, each with the value sent, and no `registration`.
#[test]
fn what_is_seen_of_a_card_is_all_it_says_and_never_whose_it_is() {
    let sent = json!({ "registration": "r1", "wait": "60", "repeat_safe": true, "shared_state": true,
        "wakeable": true, "arrivals_wake": true, "name": "Sums", "summary": "Answers sums.",
        "version": "2.1", "skills": [{ "id": "sums", "summary": "Adds." }],
        "accepts": ["text/plain"], "gives": ["text/plain"] });
    let card: Card = serde_json::from_value(sent.clone()).unwrap();

    let seen = serde_json::to_value(Seen::Card(CardSeen::from(card))).unwrap();

    let mut due = sent;
    due.as_object_mut().unwrap().remove("registration");
    assert_eq!(seen, json!({ "card": due }));
}

/// A field nobody knows is never an error, and what a card says is read apart from how its runtime
/// is reached.
///
/// Scenario: what a card says of its address alone, with a field that a later version added; and
/// the lines of a card and of a read of one.
///
/// Expected behavior:
/// - the field nobody knows is left out, and every other is there;
/// - the signal is a card whose purpose is said, and the read names the address.
#[test]
fn what_a_card_says_is_read_past_what_a_later_version_added() {
    let said = r#"{"name":"Sums","price":"free","skills":[{"id":"sums","summary":"Adds."}]}"#;
    let signal = r#"{"card":{"registration":"r1","summary":"Answers sums."}}"#;
    let read = r#"{"as":"owner","of":{"card":"agent/bo"}}"#;

    let purpose: Purpose = serde_json::from_str(said).unwrap();
    let Signal::Card(card) = serde_json::from_str(signal).unwrap() else {
        panic!("the signal is a card");
    };
    let Thing::Card(address) = serde_json::from_str::<Read>(read).unwrap().of else {
        panic!("the thing read is a card");
    };

    let skill: Skill = serde_json::from_value(json!({ "id": "sums", "summary": "Adds." })).unwrap();
    assert_eq!(purpose.skills, [skill]);
    assert_eq!(
        serde_json::to_string(&purpose).unwrap(),
        r#"{"name":"Sums","skills":[{"id":"sums","summary":"Adds."}]}"#
    );
    assert!(!card.purpose.is_unsaid());
    assert_eq!(address.as_str(), "agent/bo");
}
