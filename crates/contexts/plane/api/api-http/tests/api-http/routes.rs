// SPDX-License-Identifier: Apache-2.0
//! Each route and its answer: an act, a signal and a read answered as the machine answers each,
//! written as the wire writes it, with the mode on every answer; nothing there as an answer;
//! health without a token; and the principal and the space as a call states them.

use std::collections::BTreeMap;

use machine::{Acted, Heard};
use wire::{Act, Natural, NothingSeen, PullKept, Receipt, SeatSeen, Seen, Signalled, Text};

use crate::scripted::{Asked, Scripted};
use crate::served::{QUICK, Served};

/// Ana's send to `agent/bo`, as the wire carries it.
pub const ACT: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;
/// Bo's pull of `t1` in the turn `u1`.
pub const PULL: &str = r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["t1"]}}"#;
/// Bo's read of his seat.
pub const READ: &str = r#"{"as":{"seat":"agent/bo"},"of":{"seat":"agent/bo"}}"#;

/// A machine that answers the act its receipt, the pull its turn with nothing shown, and the read
/// `seen`.
pub fn answering(seen: Seen) -> Scripted {
    let act: Act = serde_json::from_str(ACT).unwrap();
    let kept = Signalled::Pull(PullKept::new(Text::new("u1").unwrap(), Vec::new()));
    Scripted::answering(
        Ok(Acted::Receipt(Receipt::new(&act).unwrap())),
        Ok(Heard::Kept(kept)),
        Ok(seen),
    )
}

/// A seat seen with one task unattended and none gated.
pub fn a_seat() -> Seen {
    Seen::Seat(SeatSeen::new(Natural::from(1), Natural::from(0)))
}

/// An act, a signal and a read are each answered 200 with what the machine answers, as the wire
/// writes it, and the machine is asked each as the call states it.
///
/// Scenario: a server over a machine that answers an act its receipt, a pull its turn, and a read
/// a seat with one task unattended. Ana posts the act to `acts`, a pull to `signals` and a read to
/// `reads` of the space `dev`.
///
/// Expected behavior:
/// - each is answered 200, as `application/json`, with `munus-mode: development` and no `date`;
/// - the act's answer is its receipt, the pull's its turn with nothing shown, and the read's
///   `{"seat":{"unattended":"1","gated":"0","waiting":[],"held":[]}}`;
/// - the machine was asked, in order, the act, the pull and the read, each by ana and each as
///   its call wrote it.
#[test]
fn an_act_a_signal_and_a_read_answer_what_the_machine_answers_as_the_wire_writes_it() {
    let served = Served::start(answering(a_seat()), QUICK);

    let answers = [("acts", ACT), ("signals", PULL), ("reads", READ)]
        .map(|(route, body)| served.post(route, body).send());

    let act: Act = serde_json::from_str(ACT).unwrap();
    let bodies = answers.clone().map(|answer| answer.body);
    assert_eq!(
        bodies,
        [
            serde_json::to_string(&Receipt::new(&act).unwrap()).unwrap(),
            r#"{"pull":{"turn":"u1","shown":[]}}"#.to_owned(),
            r#"{"seat":{"unattended":"1","gated":"0","waiting":[],"held":[]}}"#.to_owned(),
        ]
    );
    for answer in &answers {
        assert_eq!(answer.status, 200, "{answer:?}");
        assert_eq!(answer.header("content-type"), Some("application/json"));
        assert_eq!(answer.header("munus-mode"), Some("development"));
        assert_eq!(answer.header("date"), None);
    }
    let asked = |call, value: &str| Asked {
        call,
        principal: "ana".to_owned(),
        asserted: BTreeMap::new(),
        value: value.to_owned(),
    };
    assert_eq!(
        served.machine.asked(),
        [
            asked("act", ACT),
            asked("heard", PULL),
            asked("viewed", READ)
        ]
    );
}

/// Nothing there is an answer: a read that sees nothing is answered 200, `{"nothing":{}}`.
///
/// Scenario: a server over a machine that sees nothing of what a read names. Ana posts a read.
///
/// Expected behavior:
/// - it is answered 200, as `application/json`, `{"nothing":{}}`.
#[test]
fn nothing_there_is_answered_200_as_nothing_seen() {
    let served = Served::start(answering(Seen::Nothing(NothingSeen::new())), QUICK);

    let answer = served.post("reads", READ).send();

    assert_eq!(
        (
            answer.status,
            answer.header("content-type"),
            answer.body.as_str()
        ),
        (200, Some("application/json"), r#"{"nothing":{}}"#)
    );
}

/// Health answers an empty 200 with the mode, without a token or a principal.
///
/// Scenario: `GET /livez` and `GET /readyz`, each with no `authorization` and no
/// `munus-principal`, then each with them.
///
/// Expected behavior:
/// - all four are answered 200, with an empty body and `munus-mode: development`;
/// - the machine is asked nothing.
#[test]
fn health_answers_an_empty_200_with_the_mode_without_a_token() {
    let served = Served::start(answering(a_seat()), QUICK);

    let answers = ["/livez", "/readyz"].into_iter().flat_map(|path| {
        let call = served.call("GET", path, "");
        let bare = call
            .clone()
            .without("authorization")
            .without("munus-principal");
        [bare.send(), call.send()]
    });

    for answer in answers {
        assert_eq!(
            (
                answer.status,
                answer.body.as_str(),
                answer.header("munus-mode")
            ),
            (200, "", Some("development")),
            "{answer:?}"
        );
    }
    assert_eq!(served.machine.asked(), []);
}

/// The principal a call states is given to the machine as UTF-8 text, and a space written with
/// escapes is the space it writes.
///
/// Scenario: a read by `anaïs`, her name's `ï` sent as its two UTF-8 bytes, to the space `dev`
/// written `d%65v`.
///
/// Expected behavior:
/// - it is answered 200;
/// - the machine was asked it by `anaïs`.
#[test]
fn the_principal_is_given_as_utf8_text_and_a_space_as_the_text_its_path_writes() {
    let served = Served::start(answering(a_seat()), QUICK);

    let answer = (served.call("POST", "/v1/spaces/d%65v/reads", READ))
        .with("munus-principal", "anaïs")
        .send();

    assert_eq!(answer.status, 200, "{answer:?}");
    let asked = served.machine.asked();
    assert_eq!(
        asked
            .iter()
            .map(|asked| asked.principal.as_str())
            .collect::<Vec<_>>(),
        ["anaïs"]
    );
}
