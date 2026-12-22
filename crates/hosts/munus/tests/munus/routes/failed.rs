// SPDX-License-Identifier: Apache-2.0
//! What the store or the anchor failed is answered by what failed, as the client reads its status:
//! a store that did not answer, or whose answer to a commit was lost, 503 `unavailable`, the one
//! status of `transient`; a call the store has not built 501 `not_built`; any other failure 500
//! `internal_error`, a store that cannot be used among them, which the client never sends again
//! by itself; and the server tells its host each, with the store's own words, which no answer
//! carries.

use client::Class;
use machine::Failed;
use store::{Cause, Code, Error};
use store_suite::Point;
use wire::{Open, Problem, Reason};

use super::served::{World, act, dev};

/// Ana's send to `agent/bo` under the id `id`, saying `said`.
fn send(id: &str, said: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{said}"}}"#
    )
}

/// The status of the answer `raw` and the problem it carries, which says that same status.
fn refused(raw: &[u8]) -> (u16, Problem) {
    let answer = String::from_utf8_lossy(raw);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
    let problem: Problem = serde_json::from_str(body).unwrap();
    assert_eq!(problem.status(), status, "{answer}");
    assert!(head.contains("\r\nmunus-mode: development"), "{answer}");
    (status, problem)
}

/// What the store or the anchor failed is answered by its own status and reason, each read once,
/// byte for byte.
///
/// Scenario: a space served over HTTP where ana and bo registered. Ana sends bo five acts, each by
/// itself: the first three while the anchor is called for each, the first being the space's first
/// send, which reserves its block of tasks, and each failure of the anchor dropping what the server
/// held of it: as the anchor does not answer its next call; as the anchor answers its next call
/// that the call is not built; as the anchor answers its next call that what it holds does not
/// read back; then as the store fails its next commit before taking it, which the machine cannot
/// tell from a commit whose answer was lost; and as it loses the answer to its next commit.
///
/// Expected behavior:
/// - the first, the fourth and the fifth are answered 503 `unavailable`, of the code `transient`;
/// - the second 501 `not_built`, its `stop` the store's own words;
/// - the third 500 `internal_error`, with no detail;
/// - the server told its host of each of the five, in order, as the machine failed it: the first
///   three the store's error, the last two unsure.
#[test]
fn what_the_store_or_the_anchor_failed_is_answered_by_its_own_status() {
    let world = World::new("routes-failed", &["ana", "bo"]);
    let arm = |error| *world.anchor.lock().unwrap() = Some(error);

    arm(Error::Unavailable);
    let unanswering = world.sent(&world.post("ana", "acts", &send("a3", "three?")));
    arm(Error::NotBuilt);
    let not_built = world.sent(&world.post("ana", "acts", &send("a4", "four?")));
    arm(Error::Unreadable);
    let unreadable = world.sent(&world.post("ana", "acts", &send("a5", "five?")));
    world.machine.store().arm(Point::BeforeTheCommit);
    let unanswered = world.sent(&world.post("ana", "acts", &send("a1", "one?")));
    world.machine.store().arm(Point::BeforeTheAnswer);
    let lost = world.sent(&world.post("ana", "acts", &send("a2", "two?")));

    let reason = |(status, problem): (u16, Problem)| (status, problem.refusal().reason().clone());
    let known = |reason| Open::Known(reason);
    assert_eq!(
        reason(refused(&unanswered)),
        (503, known(Reason::Unavailable))
    );
    assert_eq!(reason(refused(&lost)), (503, known(Reason::Unavailable)));
    assert_eq!(
        reason(refused(&unanswering)),
        (503, known(Reason::Unavailable))
    );
    let (status, problem) = refused(&not_built);
    assert_eq!(
        (status, problem.refusal().details()["stop"].as_str()),
        (501, Some("the store has not built this call"))
    );
    let (status, problem) = refused(&unreadable);
    assert_eq!(
        (status, problem.refusal().reason()),
        (500, &known(Reason::InternalError))
    );
    assert!(problem.refusal().details().is_empty());
    assert_eq!(
        *world.told.lock().unwrap(),
        [
            Failed::Store(Error::Unavailable),
            Failed::Store(Error::NotBuilt),
            Failed::Store(Error::Unreadable),
            Failed::Unsure(Error::Unavailable),
            Failed::Unsure(Error::Unavailable),
        ]
    );
}

/// A commit the store cannot make is answered 500 `internal_error` after one attempt of the
/// client's, which hands back the act's retry, unsure; the answer carries no word of the cause.
///
/// Scenario: a space served over HTTP where ana and bo registered. The store refuses its next
/// commit as a store whose volume is full (`SQLITE_FULL`), as SQLite at its most pages does; ana
/// sends bo `status?` through the client, which sends again what the server answers `transient`.
///
/// Expected behavior:
/// - the act fails, refused 500 `internal_error` with no detail, and its problem holds neither the
///   cause nor the code;
/// - the client hands back the act's retry: a 500 may have landed, as its table says;
/// - the server told its host once, of the store's error, unusable, full, named `SQLITE_FULL`: the
///   client made one attempt.
#[test]
fn a_commit_the_store_cannot_make_is_answered_500_after_one_attempt() {
    let world = World::new("routes-unusable", &["ana", "bo"]);
    let full = Error::Unusable(Cause::Full(Code::Sqlite("SQLITE_FULL")));
    world.machine.store().arm(Point::Refusing(full));
    let sent = act(
        r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#,
    );

    let failure = world.client("ana").act(&dev(), &sent).unwrap_err();

    let Class::Refused(problem) = failure.class() else {
        panic!("a refusal was expected: {failure:?}");
    };
    assert_eq!(
        (problem.status(), problem.refusal().reason()),
        (500, &Open::Known(Reason::InternalError))
    );
    assert!(problem.refusal().details().is_empty());
    let carried = serde_json::to_string(&**problem).unwrap();
    assert!(
        !carried.contains("SQLITE") && !carried.contains("full"),
        "{carried}"
    );
    assert!(failure.retry().is_some(), "{failure:?}");
    assert_eq!(*world.told.lock().unwrap(), [Failed::Store(full)]);
}
