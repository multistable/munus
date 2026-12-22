// SPDX-License-Identifier: Apache-2.0
//! Each class of failure, on each route: a problem read as a refusal, never as an answer; a token
//! not taken; no whole answer, for each reason; and an answer that is not the call's shape.

use std::time::Duration;

use munus_client::{Class, Transport};
use serde_json::{Map, Value, json};
use wire::{Code, Open, Problem, Reason, Receipt, Refusal, Seen, Signalled, Waited};

use crate::given::{ID_CONFLICT, PAIR, act, classes, client, once, receipt, shape, space, written};
use crate::scripted::{Scripted, Step, nobody};

/// A problem is read on every route as a refusal with its code, reason, details and rule, and an act refused so hands back no retry.
///
/// Scenario: a scripted server that answers 409 to every request with the problem of the limit
/// for a pair, whose rule is `limit for a pair`; the client makes each of its four calls once.
///
/// Expected behavior:
/// - each call is refused with that problem whole: code `refused`, reason `pair`, no detail,
///   the rule `limit for a pair`;
/// - none hands back a retry, an act's included: the server decided it.
#[test]
fn a_problem_is_read_on_every_route_as_a_refusal_with_its_code_reason_details_and_rule() {
    let server = Scripted::start(vec![Step::Answer(409, PAIR.to_owned())]);
    let pair: Problem = shape(PAIR);

    let classes = classes(&once(server.address()));

    assert_eq!(
        classes,
        vec![(Class::Refused(Box::new(pair.clone())), false); 4]
    );
    assert_eq!(pair.refusal().code(), Code::Refused);
    assert_eq!(pair.refusal().reason(), &Open::Known(Reason::Pair));
    assert_eq!(pair.refusal().details(), &Map::new());
    assert_eq!(
        pair.rule().map(wire::Text::as_str),
        Some("limit for a pair")
    );
}

/// A refusal carries its details as the server gave them.
///
/// Scenario: a scripted server that answers 409 with the problem of an id under which another
/// act is recorded, its details naming the task `t1`; the client sends the act `a1`.
///
/// Expected behavior:
/// - the act is refused with that problem, reason `id_conflict`, whose details are
///   `{"recorded": "t1"}`;
/// - it hands back no retry: the same id with other content is the caller's to mend.
#[test]
fn a_refusal_carries_its_details_as_the_server_gave_them() {
    let server = Scripted::start(vec![Step::Answer(409, ID_CONFLICT.to_owned())]);

    let failure = client(server.address()).act(&space(), &act()).unwrap_err();

    let Class::Refused(problem) = failure.class() else {
        panic!("a refusal was expected: {failure:?}");
    };
    assert_eq!(**problem, shape::<Problem>(ID_CONFLICT));
    assert_eq!(problem.refusal().reason(), &Open::Known(Reason::IdConflict));
    assert_eq!(
        Value::Object(problem.refusal().details().clone()),
        json!({"recorded": "t1"})
    );
    assert_eq!(failure.retry(), None);
}

/// An act that a failing server refused is left unsure, and hands back its retry.
///
/// Scenario: a scripted server that answers 500 with the problem of an internal error, whose
/// code is not `transient`; the client sends the act `a1`.
///
/// Expected behavior:
/// - the act is refused with that problem, and tried once: the server heard one request;
/// - it hands back its retry, the id `a1` and the act as it was sent: a fault may come after
///   the act was recorded.
#[test]
fn an_act_that_a_failing_server_refused_is_left_unsure_and_hands_back_its_retry() {
    let fault = Problem::new(Refusal::internal_error(), 500, None).unwrap();
    let server = Scripted::start(vec![Step::Answer(500, written(&fault))]);

    let failure = client(server.address()).act(&space(), &act()).unwrap_err();

    assert_eq!(failure.class(), &Class::Refused(Box::new(fault)));
    assert_eq!(server.rest().len(), 1);
    let retry = failure.retry().unwrap();
    assert_eq!(
        (retry.id().as_str(), retry.body()),
        ("a1", written(&act()).as_str())
    );
}

/// An act stopped as not built is decided, and hands back no retry.
///
/// Scenario: a scripted server that answers 501, a stop as not built, with a problem whose code is
/// not `transient`, and would answer a second request with the act's receipt; the client sends
/// the act `a1`, tried again as by default.
///
/// Expected behavior:
/// - the act is refused with that problem;
/// - it hands back no retry: the stop kept nothing, and sent again it meets the same stop;
/// - the server heard one request.
#[test]
fn an_act_stopped_as_not_built_is_decided_and_hands_back_no_retry() {
    let stop = Problem::new(Refusal::internal_error(), 501, None).unwrap();
    let server = Scripted::start(vec![
        Step::Answer(501, written(&stop)),
        Step::Answer(200, written(&receipt())),
    ]);

    let failure = client(server.address()).act(&space(), &act()).unwrap_err();

    assert_eq!(failure.class(), &Class::Refused(Box::new(stop)));
    assert_eq!(failure.retry(), None);
    assert_eq!(server.rest().len(), 1);
}

/// An act answered 431, whatever its body, is decided and hands back no retry: a server answers a
/// head past its bound before any route reads the call, so nothing of it was kept.
///
/// Scenario: a scripted server that answers 431 with an empty body, as hyper's own answer is, and
/// would answer a second request with the act's receipt; the client sends the act `a1`, tried
/// again as by default.
///
/// Expected behavior:
/// - the act fails as an answer that is not the shape, of the status 431;
/// - it may not have landed, and hands back no retry;
/// - the server heard one request.
#[test]
fn an_act_answered_431_with_no_problem_is_decided_and_hands_back_no_retry() {
    let server = Scripted::start(vec![
        Step::Answer(431, String::new()),
        Step::Answer(200, written(&receipt())),
    ]);

    let failure = client(server.address()).act(&space(), &act()).unwrap_err();

    assert!(
        matches!(failure.class(), Class::NotTheShape { status: 431, .. }),
        "{failure:?}"
    );
    assert_eq!((failure.may_have_landed(), failure.retry()), (false, None));
    assert_eq!(server.rest().len(), 1);
}

/// A token the server did not take fails every route unauthenticated, and an act so is not unsure.
///
/// Scenario: a scripted server that answers 401, with no body, to every request; the client makes
/// each of its four calls once.
///
/// Expected behavior:
/// - each call fails unauthenticated, and none hands back a retry.
#[test]
fn a_token_the_server_did_not_take_fails_every_route_unauthenticated() {
    let server = Scripted::start(vec![Step::Answer(401, String::new())]);

    let classes = classes(&once(server.address()));

    assert_eq!(classes, vec![(Class::Unauthenticated, false); 4]);
}

/// No answer fails each route for its reason, and an act left so hands back its retry.
///
/// Scenario: for each reason, the four calls made once, with 50 ms for an answer: to an address
/// where nothing listens; to a server that closes each connection without answering; and to one
/// that never answers.
///
/// Expected behavior:
/// - where nothing listens, each call fails unreached;
/// - where the connection closes, each fails dropped;
/// - where no answer comes, each fails late;
/// - in each, the act alone hands back a retry.
#[test]
fn no_answer_fails_each_route_for_its_reason_and_an_act_hands_back_its_retry() {
    let nobody = nobody();
    let dropping = Scripted::start(vec![Step::Drop]);
    let silent = Scripted::start(vec![Step::Silent]);
    let failed = |transport| {
        let class = Class::Transport(transport);
        vec![
            (class.clone(), true),
            (class.clone(), false),
            (class.clone(), false),
            (class, false),
        ]
    };

    let reasons = [nobody.address(), dropping.address(), silent.address()]
        .map(|server| classes(&once(server).answer_within(Duration::from_millis(50))));

    assert_eq!(
        reasons,
        [
            failed(Transport::Refused),
            failed(Transport::Dropped),
            failed(Transport::Late),
        ]
    );
}

/// An answer that is not the call's shape fails every route as not the shape, with what the reader said.
///
/// Scenario: a scripted server that answers 200 with an empty object to every request; the client
/// makes each of its four calls once.
///
/// Expected behavior:
/// - each call fails as not the shape, of status 200, saying what the wire's reader of its shape
///   says of the empty object;
/// - the act alone hands back a retry: an answer it cannot read leaves it unsure.
#[test]
fn an_answer_that_is_not_the_call_s_shape_fails_every_route_as_not_the_shape() {
    let server = Scripted::start(vec![Step::Answer(200, "{}".to_owned())]);
    let said = |error: serde_json::Error| Class::NotTheShape {
        status: 200,
        said: error.to_string(),
    };

    let classes = classes(&once(server.address()));

    assert_eq!(
        classes,
        [
            (
                said(serde_json::from_str::<Receipt>("{}").unwrap_err()),
                true
            ),
            (
                said(serde_json::from_str::<Signalled>("{}").unwrap_err()),
                false
            ),
            (said(serde_json::from_str::<Seen>("{}").unwrap_err()), false),
            (
                said(serde_json::from_str::<Waited>("{}").unwrap_err()),
                false
            ),
        ]
    );
}

/// The status alone says which shape an answer is read as, so a problem is never read as an answer, nor an answer as a refusal.
///
/// Scenario: three scripted servers, each answering the act `a1` once: 200 carrying the problem
/// of the limit for a pair; 409 carrying the act's receipt; and 302, a status the API never
/// answers, carrying the receipt.
///
/// Expected behavior:
/// - the problem under 200 is not the shape: the reader of a receipt refuses it;
/// - the receipt under 409 is not the shape: a problem was expected;
/// - the receipt under 302 is not the shape, of a status the API does not answer.
#[test]
fn the_status_alone_says_which_shape_an_answer_is_read_as() {
    let problem_as_answer = Scripted::start(vec![Step::Answer(200, PAIR.to_owned())]);
    let answer_as_problem = Scripted::start(vec![Step::Answer(409, written(&receipt()))]);
    let elsewhere = Scripted::start(vec![Step::Answer(302, written(&receipt()))]);
    let acted = |server: &Scripted| {
        client(server.address())
            .act(&space(), &act())
            .unwrap_err()
            .class()
            .clone()
    };

    let classes = [
        acted(&problem_as_answer),
        acted(&answer_as_problem),
        acted(&elsewhere),
    ];

    assert_eq!(
        classes,
        [
            Class::NotTheShape {
                status: 200,
                said: serde_json::from_str::<Receipt>(PAIR)
                    .unwrap_err()
                    .to_string(),
            },
            Class::NotTheShape {
                status: 409,
                said: format!(
                    "a problem was expected: {}",
                    serde_json::from_str::<Problem>(&written(&receipt())).unwrap_err()
                ),
            },
            Class::NotTheShape {
                status: 302,
                said: "the API answers 200, or a problem from 400 to 599".to_owned(),
            },
        ]
    );
}
