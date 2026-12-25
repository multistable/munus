// SPDX-License-Identifier: Apache-2.0
//! A body that holds a field the server does not know is refused before the machine is asked, over
//! the machine as a host runs it; and an act that landed, sent again with such a field and refused,
//! is answered its first receipt once it is sent without it.

use serde_json::{Value, json};
use wire::{Problem, Reason};

use super::live::{Live, START};
use super::served::{act, dev};

/// The answer `raw` holds: its status and its body.
fn answered(raw: &[u8]) -> (u16, String) {
    let answer = String::from_utf8_lossy(raw);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    (
        head.split(' ').nth(1).unwrap().parse().unwrap(),
        body.to_owned(),
    )
}

/// The status of the answer `raw`, whether its problem is `malformed`, and what the reader said,
/// cut before the place in the body; the body where it is no problem.
fn refused(raw: &[u8]) -> (u16, bool, String) {
    let (status, body) = answered(raw);
    let Ok(problem) = serde_json::from_str::<Problem>(&body) else {
        return (status, false, body);
    };
    let said = problem.refusal().details().get("said").cloned();
    let said = said.as_ref().and_then(Value::as_str).unwrap_or_default();
    let said = said.split_once(" at line ").map_or(said, |(said, _)| said);
    let malformed = problem.refusal().reason() == &wire::Open::Known(Reason::Malformed);
    (status, malformed, said.to_owned())
}

/// Every line of the wire's that a later version wrote is refused for its field, whatever the
/// machine would have said of it.
///
/// Scenario: a space on a held clock, where ana, bo and cy registered. Bo posts, byte for byte,
/// the eight lines of the wire's `newer.json` of an act, a signal, a read and a move of the
/// clock, each to its route: a send the machine would take, an attend it does not read, a pull of
/// a task he does not hold, a cursor, a door and a card of a registration that is not his, a read
/// of a task that does not exist, and a move to 120.
///
/// Expected behavior:
/// - each is answered 400 `malformed`, whose `said` names the field the line added;
/// - the clock still holds the time it started at, and cy's seat holds no task.
#[test]
fn every_line_a_later_version_wrote_is_refused_before_the_machine_is_asked() {
    let live = Live::new("routes-known", &["ana", "bo", "cy"]);
    let lines = [
        (
            "/v1/spaces/dev/acts",
            r#"{"id":"a1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/cy",["deadline","1209600"]],"content":"A quote, please.","note":"a later field"}"#,
            "note",
        ),
        (
            "/v1/spaces/dev/acts",
            r#"{"id":"a1","act":"attend","as":{"seat":"agent/bo"},"declared":[],"expires":"86400"}"#,
            "expires",
        ),
        (
            "/v1/spaces/dev/signals",
            r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["t1"],"limit":"3"}}"#,
            "limit",
        ),
        (
            "/v1/spaces/dev/signals",
            r#"{"cursor":{"as":{"seat":"agent/bo"},"task":"t1","through":"12"}}"#,
            "through",
        ),
        (
            "/v1/spaces/dev/signals",
            r#"{"door":{"registration":"r1","url":"http://door.example/bell","push":true}}"#,
            "push",
        ),
        (
            "/v1/spaces/dev/signals",
            r#"{"card":{"registration":"r1","name":"Sums","price":"free","skills":[{"id":"sums","summary":"Adds.","level":3}]}}"#,
            "price",
        ),
        (
            "/v1/spaces/dev/reads",
            r#"{"as":{"seat":"agent/bo"},"of":{"task":"t1"},"grade":"envelope"}"#,
            "grade",
        ),
        (
            "/v1/clock",
            r#"{"to":"120","why":"a later version's"}"#,
            "why",
        ),
    ];

    let answers = lines.map(|(path, body, _)| refused(&live.sent(&live.post("bo", path, body))));

    let expected = lines.map(|(_, _, field)| (400, true, format!("unknown field `{field}`")));
    assert_eq!(answers, expected);
    assert_eq!(live.clock.now(), START);
    assert_eq!(waiting(&live, "cy"), json!([]));
}

/// What waits for a holder at the seat of `who`, as they read it.
fn waiting(live: &Live, who: &str) -> Value {
    let read = format!(r#"{{"as":{{"seat":"agent/{who}"}},"of":{{"seat":"agent/{who}"}}}}"#);
    let (status, body) = answered(&live.sent(&live.post(who, "/v1/spaces/dev/reads", &read)));
    assert_eq!(status, 200, "{body}");
    let seen: Value = serde_json::from_str(&body).unwrap();
    seen["seat"]["waiting"].clone()
}

/// An act that landed, sent again under its id with a field the server does not know, is refused
/// for the field; sent again without it, it is answered its first receipt, and lands once.
///
/// Scenario: a space where ana and bo registered. Ana sends bo a message under the hold her
/// registration began, and it lands. She posts the act again under the same id, byte for byte but
/// for one more field, `note`: once among the act's own fields, and once in its `under`. Then she
/// posts it again as it was first sent.
///
/// Expected behavior:
/// - each of the two with the field is answered 400 `malformed`, whose `said` names `note`;
/// - the one without it is answered 200, byte for byte the receipt the act was first answered;
/// - one task waits at bo's seat.
#[test]
fn an_act_that_landed_is_answered_its_first_receipt_once_sent_without_the_field() {
    let live = Live::new("routes-kept", &["ana", "bo"]);
    let acts = "/v1/spaces/dev/acts";
    let post = |body: &str| live.sent(&live.post("ana", acts, body));
    let registered =
        act(r#"{"id":"r-ana","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#);
    let receipt = live.client("ana").act(&dev(), &registered).unwrap();
    let hold = receipt.opened[0].fact.as_str();
    let under = format!(r#""under":{{"hold":"{hold}"}}"#);
    let send = format!(
        r#"{{"id":"a1","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"status?",{under}}}"#
    );
    let among_its_own = send.replace(&under, &format!(r#"{under},"note":"mine""#));
    let in_its_under = send.replace(
        &under,
        &format!(r#""under":{{"hold":"{hold}","note":"mine"}}"#),
    );

    let first = answered(&post(&send));
    let refusals = [&among_its_own, &in_its_under].map(|body| refused(&post(body)));
    let again = answered(&post(&send));

    assert_eq!(first.0, 200, "{first:?}");
    let named = (400, true, "unknown field `note`".to_owned());
    assert_eq!(refusals, [named.clone(), named]);
    assert_eq!(again, first);
    assert_eq!(waiting(&live, "bo").as_array().map(Vec::len), Some(1));
}
