// SPDX-License-Identifier: Apache-2.0
//! The leaf `card`, which says what a session's address is for from a file that holds the whole
//! card, the read of an address's card, and the read of the door of a session's own registration.

use munus_cli::SystemRandom;
use munus_cli::session::Sessions;
use serde_json::{Value, json};

use super::{CARD, DOOR, Failed, KEY, Place, answered};

/// Returns what `munus card <file>` answers in `place`, whose directory holds `text` at `file`.
fn said(place: &Place, file: &str, text: &str) -> Result<Value, Failed> {
    std::fs::write(place.root().join(file), text)?;
    answered(&place.tree(&[])?, &["card", file])
}

/// A session says the card its file holds, as its own registration, and the plane is sent the file's
/// every field and nothing else.
///
/// Scenario: the session `ana`, whose hold is `hold-0`, and a file beside it that holds a card with
/// a name, a skill, the media types it gives, and the truths of how its runtime is reached, one of
/// them `false` written out; `munus card` is run on it twice.
///
/// Expected behavior:
/// - each run answers the card of `hold-0` as the plane says it now stands, whole;
/// - the plane is sent the same card twice, naming `hold-0`, its `false` left out as the wire writes
///   it.
#[test]
fn a_session_says_the_card_its_file_holds() -> Result<(), Failed> {
    let place = Place::new("card")?;
    let file = r#"{"name":"Sums","wakeable":true,"repeat_safe":false,
        "skills":[{"id":"sums","summary":"Adds.","examples":["2+2?"]}],"gives":["text/plain"]}"#;

    let first = said(&place, "mine.json", file)?;
    let again = said(&place, "mine.json", file)?;

    let sent = r#"{"card":{"registration":"hold-0","wakeable":true,"name":"Sums","skills":[{"id":"sums","summary":"Adds.","examples":["2+2?"]}],"gives":["text/plain"]}}"#;
    let stands: Value = serde_json::from_str(sent)?;
    assert_eq!((&first["ok"], &first["result"]), (&json!(true), &stands));
    assert_eq!(again, first);
    assert_eq!(place.plane.order(), [sent, sent]);
    Ok(())
}

/// A file that holds no card is refused, saying what it should hold, and nothing is sent.
///
/// Scenario: `munus card` run on a file that is not there; one that is no JSON; one that holds a
/// list; a card that misspells `summary`; one whose skill has a field no skill has; one that names a
/// registration; one whose name is `null`; one whose skill does not say what it is; one that says
/// `wakeable` twice, `true` then `false`, which read as the last would take its wake back; one whose
/// skill gives its `id` twice; and one of more bytes than a call's body.
///
/// Expected behavior:
/// - each is refused `invalid_value`, naming `<file>` and the file as the line gave it;
/// - what was expected names the field misspelt, the skill's, `registration`, the key given twice,
///   and the wire's own words for the two the wire refuses;
/// - the plane is sent nothing.
#[test]
fn a_file_that_holds_no_card_is_refused_saying_what_is_wrong() -> Result<(), Failed> {
    let place = Place::new("card-refused")?;
    let long = format!(r#"{{"summary":"{}"}}"#, "a".repeat(wire::BODY_BOUND));
    let files = [
        ("no JSON", "a JSON object: "),
        ("[]", "a JSON object: "),
        (r#"{"sumary":"Adds."}"#, "`summary`, `version`"),
        (r#"{"sumary":"Adds."}"#, "`sumary` is none"),
        (
            r#"{"skills":[{"id":"sums","summary":"Adds.","price":1}]}"#,
            "a skill whose every field is one of `id`, `summary`, `name`, `tags`, `examples`, and `price` is none",
        ),
        (r#"{"registration":"hold-9"}"#, "no `registration`"),
        (r#"{"name":null}"#, "expected a text, not `null`"),
        (r#"{"skills":[{"id":"sums"}]}"#, "missing field `summary`"),
        (
            r#"{"wakeable":true,"name":"Sums","wakeable":false}"#,
            "duplicate field `wakeable`",
        ),
        (
            r#"{"skills":[{"id":"sums","summary":"Adds.","id":"adds"}]}"#,
            "duplicate field `id`",
        ),
        (&long, "at most 1048576 bytes"),
    ];

    let missing = answered(&place.tree(&[])?, &["card", "nowhere.json"])?;
    let refused = files
        .iter()
        .map(|(text, _)| said(&place, "mine.json", text))
        .collect::<Result<Vec<_>, _>>()?;

    let of = |answer: &Value| -> (Value, Value, Value) {
        let error = &answer["error"];
        (
            error["reason"].clone(),
            error["details"]["option"].clone(),
            error["details"]["value"].clone(),
        )
    };
    let due = |file: &str| (json!("invalid_value"), json!("<file>"), json!(file));
    assert_eq!(of(&missing), due("nowhere.json"));
    for (answer, (_, wanted)) in refused.iter().zip(&files) {
        assert_eq!(of(answer), due("mine.json"));
        let expected = answer["error"]["details"]["expected"].as_str();
        assert!(
            expected.is_some_and(|expected| expected.contains(wanted)),
            "no `{wanted}` in {expected:?}"
        );
    }
    assert_eq!(place.plane.order(), Vec::<String>::new());
    Ok(())
}

/// A session with no hold, a start that never landed, says no card; and the card of an address is
/// read by its seat.
///
/// Scenario: the session `ana` kept with no hold, and `munus card card.json`; then, in a place whose
/// session stands, `munus read card agent/bo` and `munus read card` with no address.
///
/// Expected behavior:
/// - the first is refused `no_session`, and nothing is sent;
/// - the read answers the card as the plane gave it, and the read of no address is refused
///   `invalid_usage`.
#[test]
fn a_card_needs_a_hold_to_say_it_and_an_address_to_read_it() -> Result<(), Failed> {
    let unheld = Place::new("card-unheld")?;
    let mut session = unheld.session(KEY);
    session.hold = None;
    Sessions::at(&unheld.state())?.write(&session, &SystemRandom)?;
    let place = Place::new("card-read")?;

    let unsaid = answered(&unheld.tree(&[])?, &["card", "card.json"])?;
    let read = answered(&place.tree(&[])?, &["read", "card", "agent/bo"])?;
    let no_address = answered(&place.tree(&[])?, &["read", "card"])?;

    assert_eq!(unsaid["error"]["reason"], "no_session");
    assert_eq!(unheld.plane.order(), Vec::<String>::new());
    let card: Value = serde_json::from_str(CARD)?;
    assert_eq!(read["result"], card);
    assert_eq!(read["args"], json!({ "thing": "card", "id": "agent/bo" }));
    assert_eq!(no_address["error"]["reason"], "invalid_usage");
    Ok(())
}

/// A card's id that is no address `<role>/<key>` is refused before any call, in the words a
/// send's address gets, naming the word the line gives it, `<id>`.
///
/// Scenario: the session `ana`; `munus read card bo`, and `munus read card agent/`, whose key is
/// empty (§1.1, §12).
///
/// Expected behavior:
/// - each is refused `invalid_value`, its option `<id>`, its value the word given, and what it
///   expects an address `<role>/<key>` of at most 128 characters, in exit class 2;
/// - the plane is given nothing.
#[test]
fn a_card_s_id_that_is_no_address_is_refused_before_any_call() -> Result<(), Failed> {
    let place = Place::new("card-odd")?;
    let tree = place.tree(&[])?;

    let mut seen = Vec::new();
    for id in ["bo", "agent/"] {
        let line = ["read", "card", id].map(str::to_owned);
        let answered = munus_cli::answer(
            &tree,
            &line,
            &munus_cli::Settings::default(),
            &munus_cli::SystemClock,
        )?;
        let output: Value = serde_json::from_str(&answered.output().line()?)?;
        seen.push((
            output["error"]["reason"].clone(),
            output["error"]["details"].clone(),
            answered.output().exit_class().number(),
        ));
    }

    let expected = "an address `<role>/<key>` of at most 128 characters";
    let refused = |id: &str| {
        (
            json!("invalid_value"),
            json!({ "option": "<id>", "value": id, "expected": expected }),
            2,
        )
    };
    assert_eq!(seen, [refused("bo"), refused("agent/")]);
    assert_eq!(place.plane.order(), Vec::<String>::new());
    Ok(())
}

/// A card's id that the server takes as a seat is not refused by the program: the check before
/// the call refuses only what the plane would.
///
/// Scenario: the session `ana`; `munus read card` of ` agent/bo`, whose role begins with a space,
/// of `agent/a/b`, whose key holds a `/`, and of an address of 128 characters (§1.1, §12).
///
/// Expected behavior:
/// - each read answers the card as the plane gave it, its `id` the word given.
#[test]
fn a_card_s_id_that_the_server_takes_reaches_it() -> Result<(), Failed> {
    let place = Place::new("card-taken")?;
    let longest = format!("agent/{}", "b".repeat(122));
    let card: Value = serde_json::from_str(CARD)?;

    let mut seen = Vec::new();
    for id in [" agent/bo", "agent/a/b", longest.as_str()] {
        let read = answered(&place.tree(&[])?, &["read", "card", id])?;
        seen.push((read["result"].clone(), read["args"].clone()));
    }

    let reached = |id: &str| (card.clone(), json!({ "thing": "card", "id": id }));
    assert_eq!(longest.chars().count(), 128);
    assert_eq!(
        seen,
        [
            reached(" agent/bo"),
            reached("agent/a/b"),
            reached(&longest)
        ]
    );
    Ok(())
}

/// A session reads its own registration's door by the registration's id, the hold its start
/// answered, as the server's log line `bell.unanswered` names it; a read that names none is
/// refused.
///
/// Scenario: the session `ana`, whose hold is `hold-0`; `munus read door hold-0`, then `munus read
/// door` with no registration.
///
/// Expected behavior:
/// - the read answers the door as the plane gave it, of `hold-0`;
/// - the read of no registration is refused `invalid_usage`.
#[test]
fn a_session_reads_its_own_registration_s_door_by_its_id() -> Result<(), Failed> {
    let place = Place::new("door-read")?;

    let read = answered(&place.tree(&[])?, &["read", "door", "hold-0"])?;
    let none = answered(&place.tree(&[])?, &["read", "door"])?;

    let door: Value = serde_json::from_str(DOOR)?;
    assert_eq!(read["result"], door);
    assert_eq!(read["args"], json!({ "thing": "door", "id": "hold-0" }));
    assert_eq!(none["error"]["reason"], "invalid_usage");
    Ok(())
}
