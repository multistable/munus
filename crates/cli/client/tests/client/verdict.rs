// SPDX-License-Identifier: Apache-2.0
//! Whether an act was recorded, by every answer its attempts had: what decides it and what leaves
//! it unsure, where an attempt before may have landed and where none may; and the two answers a
//! server gives against its own word, a problem of another status and a receipt of another act.

use std::time::Duration;

use munus_client::Class;
use wire::{Act, ActName, Problem, Receipt, Refusal, Text};

use crate::given::{
    ID_CONFLICT, PAIR, act, classes, client, once, read, receipt, shape, space, transient, written,
};
use crate::scripted::{Scripted, Step};

/// The problem that `refusal` is, answered with `status`.
fn refused(refusal: Refusal, status: u16) -> (u16, String) {
    let problem = Problem::new(refusal, status, None).unwrap();
    (status, written(&problem))
}

/// The answers that decide an act where none of its attempts may have landed, and that say nothing
/// about its id: a token not taken, a space not served, a malformed act, the plane's refusal by a
/// rule, and a stop as not built.
fn decided() -> [(u16, String); 6] {
    let (option, value) = (Text::new("as").unwrap(), Text::new("nobody").unwrap());
    let malformed = || Refusal::invalid_value(&option, &value, &Text::new("a seat").unwrap());
    [
        (401, String::new()),
        refused(Refusal::unknown_name(&space()), 404),
        refused(malformed(), 400),
        refused(malformed(), 422),
        (409, PAIR.to_owned()),
        refused(Refusal::internal_error(), 501),
    ]
}

/// The class of an answer of `status` carrying `body`, which its sender decided.
fn class((status, body): &(u16, String)) -> Class {
    if *status == 401 {
        Class::Unauthenticated
    } else {
        Class::Refused(Box::new(shape(body)))
    }
}

/// A refusal of an act's first attempt decides it, whatever its status from 400 to 499, and hands back no retry.
///
/// Scenario: for each answer that says nothing about the act's id, 401, 404 for a space not
/// served, 400 and 422 for a malformed act, 409 for the limit for a pair and 501 for a stop as not
/// built, a scripted server that gives it first and would answer a second request with the act's
/// receipt; the client sends the act `a1`, tried again as by default.
///
/// Expected behavior:
/// - each act fails with that answer's class, and hands back no retry;
/// - the server heard one request.
#[test]
fn a_refusal_of_an_act_s_first_attempt_decides_it_and_hands_back_no_retry() {
    for answer in decided() {
        let (status, body) = answer.clone();
        let server = Scripted::start(vec![
            Step::Answer(status, body),
            Step::Answer(200, written(&receipt())),
        ]);

        let failure = client(server.address()).act(&space(), &act()).unwrap_err();

        assert_eq!(
            (failure.class(), failure.retry()),
            (&class(&answer), None),
            "{status}"
        );
        assert_eq!(server.rest().len(), 1, "{status}");
    }
}

/// Once an attempt may have landed, an answer that says nothing about the act's id leaves the act unsure, with its retry.
///
/// Scenario: a scripted server that closes the first connection without answering, and then gives
/// each of the answers that decide an act's first attempt; the client sends the act `a1` once,
/// tried again as by default.
///
/// Expected behavior:
/// - each act fails with that answer's class, and hands back its retry, the id `a1` and the act as
///   it was sent;
/// - the server heard two requests.
#[test]
fn once_an_attempt_may_have_landed_an_answer_not_about_the_act_s_id_leaves_it_unsure() {
    for answer in decided() {
        let (status, body) = answer.clone();
        let server = Scripted::start(vec![Step::Drop, Step::Answer(status, body)]);

        let failure = client(server.address()).act(&space(), &act()).unwrap_err();

        assert_eq!(failure.class(), &class(&answer), "{status}");
        assert_eq!(
            failure
                .retry()
                .map(|retry| (retry.id().as_str(), retry.body())),
            Some(("a1", written(&act()).as_str())),
            "{status}"
        );
        assert_eq!(server.rest().len(), 2, "{status}");
    }
}

/// Each attempt that may have landed counts, however it ended.
///
/// Scenario: a first attempt that ends in each way that a call tries again and that may have
/// landed: the connection closed with no answer; no answer in time; and 503 with a problem whose
/// code is `transient`, a commit the server is unsure of. The second is answered 404, a space not
/// served. The act `a1` is sent so, and the task `t1` read so.
///
/// Expected behavior:
/// - each act fails refused with that 404, and hands back its retry;
/// - the act and the read each say that an attempt of theirs may have landed.
#[test]
fn each_attempt_that_may_have_landed_counts_however_it_ended() {
    let unserved = refused(Refusal::unknown_name(&space()), 404);
    for first in [Step::Drop, Step::Silent, Step::Answer(503, transient())] {
        let script = vec![first.clone(), Step::Answer(404, unserved.1.clone())];
        let (server, reader) = (Scripted::start(script.clone()), Scripted::start(script));
        let brief = |at| client(at).answer_within(Duration::from_millis(50));

        let failure = brief(server.address()).act(&space(), &act()).unwrap_err();
        let unread = brief(reader.address()).read(&space(), &read()).unwrap_err();

        assert_eq!(failure.class(), &class(&unserved), "{first:?}");
        assert!(failure.retry().is_some(), "{first:?}");
        let landed = (failure.may_have_landed(), unread.may_have_landed());
        assert_eq!(landed, (true, true), "{first:?}");
    }
}

/// Once an attempt may have landed, an answer about the act's id makes it sure.
///
/// Scenario: two scripted servers that close the first connection without answering; then one
/// answers with the act's receipt, as it was recorded, and the other 409, another act recorded
/// under the act's id (§9, clause 3). The client sends the act `a1` to each.
///
/// Expected behavior:
/// - the first call answers the receipt;
/// - the second is refused with that conflict, and hands back no retry.
#[test]
fn once_an_attempt_may_have_landed_an_answer_about_the_act_s_id_makes_it_sure() {
    let recorded = Scripted::start(vec![Step::Drop, Step::Answer(200, written(&receipt()))]);
    let conflict = (409, ID_CONFLICT.to_owned());
    let taken = Scripted::start(vec![Step::Drop, Step::Answer(409, ID_CONFLICT.to_owned())]);

    let landed = client(recorded.address()).act(&space(), &act());
    let refused = client(taken.address()).act(&space(), &act()).unwrap_err();

    assert_eq!(landed, Ok(receipt()));
    assert_eq!(
        (refused.class(), refused.retry()),
        (&class(&conflict), None)
    );
}

/// A retry is sent as that of an act that may have landed, so only an answer about its id makes it sure.
///
/// Scenario: a scripted server that closes the first connection without answering, whose retry is
/// then sent again: answered, in turn, with each of the answers that decide an act's first
/// attempt, and at last with 409, another act recorded under the act's id.
///
/// Expected behavior:
/// - after each of the first, the act fails with that answer's class, and hands back the same
///   retry;
/// - after the conflict, it hands back none.
#[test]
fn a_retry_is_sent_as_that_of_an_act_that_may_have_landed() {
    let answers = decided().map(|(status, body)| Step::Answer(status, body));
    let script = [Step::Drop]
        .into_iter()
        .chain(answers)
        .chain([Step::Answer(409, ID_CONFLICT.to_owned())])
        .collect();
    let server = Scripted::start(script);
    let client = once(server.address());
    let dropped = client.act(&space(), &act()).unwrap_err();
    let retry = dropped.retry().unwrap();

    for answer in decided() {
        let failure = client.again(retry).unwrap_err();
        assert_eq!(
            (failure.class(), failure.retry()),
            (&class(&answer), Some(retry)),
            "{}",
            answer.0
        );
    }
    let conflict = client.again(retry).unwrap_err();

    assert_eq!(conflict.class(), &class(&(409, ID_CONFLICT.to_owned())));
    assert_eq!(conflict.retry(), None);
}

/// A problem that says another status than the answer's line is not the shape on any route, and leaves an act unsure.
///
/// Scenario: two scripted servers that contradict themselves in every answer: one answers 500 with
/// the problem of the limit for a pair, which says 409; the other answers 409 with a problem that
/// says 503, whose code is `transient`. The client makes each of its four calls once to each.
///
/// Expected behavior:
/// - each call fails as not the shape, of the status of the answer's line, saying the problem's;
/// - the act alone hands back a retry: the line says that the server may have failed after the
///   act was recorded, or the problem does.
#[test]
fn a_problem_that_says_another_status_than_its_answer_is_not_the_shape() {
    let failed = Scripted::start(vec![Step::Answer(500, PAIR.to_owned())]);
    let refused = Scripted::start(vec![Step::Answer(409, transient())]);
    let contradicted = |status, said: &str| {
        let class = Class::NotTheShape {
            status,
            said: said.to_owned(),
        };
        [true, false, false, false].map(|unsure| (class.clone(), unsure))
    };

    let classes = [&failed, &refused].map(|server| classes(&once(server.address())));

    assert_eq!(
        classes,
        [
            contradicted(500, "its problem says the status 409"),
            contradicted(409, "its problem says the status 503"),
        ]
    );
}

/// A conflict of the id under a server error is the failing server's, and leaves the act unsure.
///
/// Scenario: a scripted server that answers 500 with the problem of an id under which another act
/// is recorded, which says 500 too; the client sends the act `a1`.
///
/// Expected behavior:
/// - the act is refused with that problem, and hands back its retry, the id `a1`.
#[test]
fn a_conflict_of_the_id_under_a_server_error_leaves_the_act_unsure() {
    let answer = (500, ID_CONFLICT.replace("409", "500"));
    let server = Scripted::start(vec![Step::Answer(500, answer.1.clone())]);

    let failure = client(server.address()).act(&space(), &act()).unwrap_err();

    assert_eq!(failure.class(), &class(&answer));
    assert_eq!(failure.retry().map(|retry| retry.id().as_str()), Some("a1"));
}

/// A receipt of another act is not the shape, and leaves the act unsure.
///
/// Scenario: two scripted servers that answer the act `a1`, an attend, with 200 and the receipt of
/// another act: one of the act `a2`, the same attend under another id, whose digest is the same,
/// since a digest covers every field but the id; the other of a release under the id `a1`, whose
/// digest is another (§9, clause 3).
///
/// Expected behavior:
/// - the first fails as not the shape, of status 200, saying the receipt is of another id;
/// - the second fails as not the shape, saying it is of another act by its digest;
/// - each hands back the act's retry, the id `a1`, and the server heard one request.
#[test]
fn a_receipt_of_another_act_is_not_the_shape_and_leaves_the_act_unsure() {
    let mut other = act();
    other.id = Text::new("a2").unwrap();
    let release = Act::new(act().id, ActName::Release, act().made_as);
    let cases = [
        (other, "the receipt is of another act's id"),
        (
            release,
            "the receipt is of another act, by its digest, under the act's id",
        ),
    ];
    for (recorded, said) in cases {
        let receipt = Receipt::new(&recorded).unwrap();
        let server = Scripted::start(vec![Step::Answer(200, written(&receipt))]);

        let failure = client(server.address()).act(&space(), &act()).unwrap_err();

        assert_eq!(
            failure.class(),
            &Class::NotTheShape {
                status: 200,
                said: said.to_owned()
            }
        );
        assert_eq!(failure.retry().map(|retry| retry.id().as_str()), Some("a1"));
        assert_eq!(server.rest().len(), 1);
    }
}
