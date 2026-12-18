// SPDX-License-Identifier: Apache-2.0
//! What a later pull of a turn shows of a task the turn fetched that has moved since: nothing, once the task has ended or left the custody it was fetched under; the task
//! still, while its custodian holds it, whether or not its seat has taken it on. And what the receipt
//! of an answer says whose task had ended by then, in `moved/late.rs`.

mod late;

use munus_machine::Failed;
use store_suite::Point as Lost;

use super::reads::viewed;
use super::signals::{kept, pulling, showing, signalled, taken};
use super::spoken;
use crate::space::World;

/// Ana's send to `agent/bo` with the deadline 600, which opens `task-3`.
const BY_NOON: &str = r#"{"id":"a3","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo",["deadline","600"]],"content":"by noon?"}"#;

/// The act `act` of `task` by `who`, as its own seat, under the id `id`, as the wire writes it.
pub fn acting(who: &str, id: &str, act: &str, task: &str, content: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"{act}","as":{{"seat":"agent/{who}"}},"declared":[["task","{task}"]]{content}}}"#
    )
}

/// Makes the act `line` by `who` through the wire, which lands.
pub fn lands(world: &World, who: &str, line: &str) {
    let came = spoken(world, who, line);
    assert!(
        matches!(came, Ok(munus_machine::Acted::Receipt(_))),
        "{line}: {came:?}"
    );
}

/// The field `field` of `task` as ana, who sent it, reads it through the wire; none where it has
/// none.
pub fn field(world: &World, task: &str, field: &str) -> Option<String> {
    let read = format!(r#"{{"as":{{"seat":"agent/ana"}},"of":{{"task":"{task}"}}}}"#);
    let line = viewed(world, "ana", &read).unwrap().unwrap();
    let seen: serde_json::Value = serde_json::from_str(&line).unwrap();
    seen["task"][field].as_str().map(str::to_owned)
}

/// The position `task` reads at to ana, who sent it, through the wire.
pub fn position(world: &World, task: &str) -> String {
    field(world, task, "position").unwrap()
}

/// What a pull of a task its puller does not hold is answered: the refusal `not_held`, by no guard.
fn not_held() -> munus_machine::Heard {
    munus_machine::Heard::Refused {
        refusal: wire::Refusal::not_held(),
        rule: None,
    }
}

/// A task its turn fetched that has ended, or that its custodian gave up, is not shown again.
///
/// Scenario: a space where bo took `task-1` and `task-2`, for each way `task-1` moves. Bo pulls
/// `task-1` into `u` through the wire, and the store loses the answer, the turn kept; no cursor is
/// reported. Then bo answers `task-1`; or ana cancels it; or bo releases it, which returns it to
/// his own seat in the same step. Bo makes the same pull again, then pulls `task-2` into `u`.
///
/// Expected behavior:
/// - `task-1` reads closed once answered or canceled, and waiting at the seat once released;
/// - the same pull again is refused `not_held`, by no guard, since it names a task bo no longer
///   holds;
/// - the pull of `task-2` shows `task-2` alone, though the turn fetched `task-1` too and never had
///   it shown.
#[test]
fn a_task_that_ended_or_was_given_up_since_its_turn_fetched_it_is_not_shown_again() {
    for (place, who, act, content, reads_as) in [
        (
            "moved-answered",
            "bo",
            "answer",
            r#","content":"green""#,
            "closed",
        ),
        ("moved-canceled", "ana", "cancel", "", "closed"),
        ("moved-released", "bo", "release", "", "waiting"),
    ] {
        let world = taken(place);
        world.machine.store().inner().arm(Lost::BeforeTheAnswer);
        let lost = signalled(&world, "bo", &pulling("u", &["task-1"]));
        lands(&world, who, &acting(who, "m1", act, "task-1", content));

        let same = signalled(&world, "bo", &pulling("u", &["task-1"]));
        let next = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));

        assert!(matches!(lost, Err(Failed::Unsure(_))), "{place}: {lost:?}");
        assert_eq!(world.shown("task-1").len(), 1, "{place}");
        assert_eq!(position(&world, "task-1"), reads_as, "{place}");
        assert_eq!(same, Ok(not_held()), "{place}");
        assert_eq!(next, showing(&["task-2"]), "{place}");
    }
}

/// A task released and taken again in its turn is shown again.
///
/// Scenario: a space where bo took `task-1` and `task-2` and pulled `task-1` into `u` through the
/// wire, with no cursor reported. Bo releases `task-1`, which waits at his own seat, pulls `task-2`
/// into `u`, takes `task-1` again and pulls it into `u`.
///
/// Expected behavior:
/// - between the release and the take, the pull shows `task-2` alone;
/// - after the take, the pull shows both, `task-1` first, as the head served them;
/// - one turn has fetched `task-1`: the second fetch is no second showing.
#[test]
fn a_task_released_and_taken_again_in_its_turn_is_shown_again() {
    let world = taken("moved-retaken");
    kept(signalled(&world, "bo", &pulling("u", &["task-1"])));

    lands(&world, "bo", &acting("bo", "m1", "release", "task-1", ""));
    let between = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));
    lands(&world, "bo", &acting("bo", "m2", "take", "task-1", ""));
    let after = kept(signalled(&world, "bo", &pulling("u", &["task-1"])));

    assert_eq!(between, showing(&["task-2"]));
    assert_eq!(after, showing(&["task-1", "task-2"]));
    assert_eq!(world.shown("task-1").len(), 1);
}

/// A task whose deadline passed between two pulls is shown until the courier has ended it, and not
/// after.
///
/// Scenario: a space where bo took `task-1` and `task-2`, and `task-3`, whose deadline is 600. Bo
/// pulls `task-3` into `u` through the wire at 0, with no cursor reported. The clock moves to 600
/// and bo pulls `task-2` into `u`; then the courier passes, and bo pulls `task-2` again, then
/// `task-3`.
///
/// Expected behavior:
/// - at 600, before the courier passes, `task-3` reads taken, since a signal brings nothing up to
///   date, and the pull shows it with `task-2`;
/// - after the pass it reads closed, the pull shows `task-2` alone, and the pull of `task-3` is
///   refused `not_held`, by no guard.
#[test]
fn a_task_whose_deadline_passed_is_shown_until_the_courier_ends_it() {
    let world = taken("moved-expired");
    lands(&world, "ana", BY_NOON);
    lands(&world, "bo", &acting("bo", "m1", "take", "task-3", ""));
    let first = kept(signalled(&world, "bo", &pulling("u", &["task-3"])));

    world.at(600);
    let overdue = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));
    let before_the_pass = position(&world, "task-3");
    world.react().unwrap();
    let expired = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));
    let named = signalled(&world, "bo", &pulling("u", &["task-3"]));

    assert_eq!(first, showing(&["task-3"]));
    assert_eq!(before_the_pass, "taken");
    assert_eq!(overdue, showing(&["task-2", "task-3"]));
    assert_eq!(position(&world, "task-3"), "closed");
    assert_eq!(expired, showing(&["task-2"]));
    assert_eq!(named, Ok(not_held()));
}

/// A task its seat has taken on, and not ended, is still shown.
///
/// Scenario: a space where bo took `task-1` and `task-2` and pulled `task-1` into `u` through the
/// wire, with no cursor reported. Bo reports on `task-1`, not its completion, which takes it on;
/// then makes the same pull again, and pulls `task-2` into `u`.
///
/// Expected behavior:
/// - `task-1` reads working;
/// - the same pull shows `task-1`, and the pull of `task-2` shows both.
#[test]
fn a_task_taken_on_and_not_ended_is_still_shown() {
    let world = taken("moved-taken-on");
    kept(signalled(&world, "bo", &pulling("u", &["task-1"])));
    lands(&world, "bo", &acting("bo", "m1", "report", "task-1", ""));

    let same = kept(signalled(&world, "bo", &pulling("u", &["task-1"])));
    let next = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));

    assert_eq!(position(&world, "task-1"), "working");
    assert_eq!(same, showing(&["task-1"]));
    assert_eq!(next, showing(&["task-1", "task-2"]));
}
