// SPDX-License-Identifier: Apache-2.0
//! A wait until a task changes, made with what its waiter saw of it: how many messages had joined
//! it and its position. Its holder makes it for a reply, and whoever else sees the task, as its
//! sender does, is served it the same. Answered at once where the task stands otherwise than that,
//! `changed`, a count of messages above or below what it holds among them; else held until it
//! changes, or `not_ended` once its length passes; and `nothing` alike, at once, for a task its
//! waiter is not shown and for one that does not exist.

use std::pin::pin;
use std::task::Poll;

use munus_machine::{Awaited, Failed, follow};
use wire::{Position, Read};

use super::super::reads::changes::{act, read, report, taken, told};
use super::super::who;
use crate::journey::wait::{follows, poll};
use crate::showing::landed;
use crate::space::agent;

/// What a wait came to, as a line: its answer as the wire writes it; none while it is held.
fn came(polled: Poll<Result<Awaited, Failed>>) -> Option<String> {
    match polled {
        Poll::Pending => None,
        Poll::Ready(Ok(Awaited::Answered(waited))) => Some(serde_json::to_string(&waited).unwrap()),
        Poll::Ready(other) => panic!("the wait came to {other:?}"),
    }
}

/// The answer's name, `waited`, and the position of the task it shows, of a line [`came`] wrote.
fn named(line: Option<&str>) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_str(line?).unwrap();
    let position = value["seen"][0]["task"]["position"].as_str().unwrap_or("");
    Some((value["waited"].as_str()?.to_owned(), position.to_owned()))
}

/// The answer named `waited`, showing the task in `position`.
fn answer(waited: &str, position: &str) -> (String, String) {
    (waited.to_owned(), position.to_owned())
}

/// How many messages have joined `task` as `bo` reads it.
fn joined(machine: &crate::journey::wait::Nudged, task: &str) -> usize {
    told(machine, "bo", task).task.joined_messages.len()
}

/// bo's read of `task-1`.
fn task_1() -> Read {
    read("bo", "task-1")
}

/// A wait that names what its waiter saw otherwise than the task stands is answered `changed` at
/// once, whatever its length: another position, or more messages than have joined it, so that a
/// caller that miscounted reads it again and is right, never held past a reply it would not hear.
///
/// Scenario: `ana` sent `status?` to `agent/bo`, opening `task-1`, which bo took and which no
/// message has joined; bo waits on it for 60 seconds twice: having seen it `waiting` with none
/// joined; having seen it `taken` with three joined.
///
/// Expected behavior:
/// - each is answered `changed` at its first poll, `task-1` seen `taken`.
#[test]
fn a_wait_that_names_otherwise_than_the_task_stands_is_answered_changed_at_once() {
    let (_world, machine, _bells, _hold) = taken("changed at once");
    let bo = who("bo");
    let has = joined(&machine, "task-1");
    let read = task_1();

    let mut answers = Vec::new();
    for past in [(has, Position::Waiting), (has + 3, Position::Taken)] {
        let (count, seen) = past;
        let wait = machine.changed_since(&bo, &read, (count, seen, Some(60)));
        answers.push(named(came(poll(pin!(wait).as_mut())).as_deref()));
    }

    assert_eq!(has, 0);
    assert_eq!(answers, vec![Some(answer("changed", "taken")); 2]);
}

/// A wait that names the task as it stands is held, and answered `changed` once it changes.
///
/// Scenario: as above; the follower runs; bo waits on `task-1` for 60 seconds, having seen it
/// `taken` with the messages it holds; then bo reports on it, which takes it on, and the follower
/// is polled.
///
/// Expected behavior:
/// - the wait is held after it begins;
/// - after the report it is answered `changed`, `task-1` seen `working`.
#[test]
fn a_wait_that_names_the_task_as_it_stands_is_held_until_it_changes() {
    let (_world, machine, bells, _hold) = taken("changed when it changes");
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = who("bo");
    let has = joined(&machine, "task-1");
    let read = task_1();
    let mut wait = pin!(machine.changed_since(&bo, &read, (has, Position::Taken, Some(60))));

    let begun = came(poll(wait.as_mut()));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "on",
        report("task-1"),
    ));
    follows(follower.as_mut());
    let after = came(poll(wait.as_mut()));

    assert_eq!(begun, None);
    assert_eq!(named(after.as_deref()), Some(answer("changed", "working")));
}

/// A wait until a task changes is its sender's to make as it is its holder's: whoever sees the
/// task may read its position and its messages, and is told by the wait no more than that.
///
/// Scenario: as above; the follower runs; `ana`, who sent `task-1` and does not hold it, waits on
/// it for 60 seconds, having seen it `taken` with the messages it holds; then bo, its holder,
/// reports on it, which takes it on, and the follower is polled.
///
/// Expected behavior:
/// - the wait is held after it begins;
/// - after the report it is answered `changed`, `task-1` seen `working`.
#[test]
fn a_sender_is_served_the_change_of_a_task_it_does_not_hold() {
    let (_world, machine, bells, _hold) = taken("changed for its sender");
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = who("ana");
    let has = joined(&machine, "task-1");
    let read = read("ana", "task-1");
    let mut wait = pin!(machine.changed_since(&ana, &read, (has, Position::Taken, Some(60))));

    let begun = came(poll(wait.as_mut()));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "on",
        report("task-1"),
    ));
    follows(follower.as_mut());
    let after = came(poll(wait.as_mut()));

    assert_eq!(begun, None);
    assert_eq!(named(after.as_deref()), Some(answer("changed", "working")));
}

/// A wait on a task that does not change is answered `not_ended` once its length passes, and not
/// before.
///
/// Scenario: as above; the follower runs; at 0 bo waits on `task-1` for 30 seconds, having seen it
/// `taken` with the messages it holds; the clock moves to 30, then to 31, the follower polled
/// after each.
///
/// Expected behavior:
/// - the wait is held at 0 and at 30;
/// - at 31 it is answered `not_ended`, `task-1` seen `taken`.
#[test]
fn a_wait_on_a_task_that_does_not_change_is_answered_not_ended_past_its_length() {
    let (world, machine, bells, _hold) = taken("changed never");
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = who("bo");
    let has = joined(&machine, "task-1");
    let read = task_1();
    let mut wait = pin!(machine.changed_since(&bo, &read, (has, Position::Taken, Some(30))));

    let begun = came(poll(wait.as_mut()));
    world.at(30);
    follows(follower.as_mut());
    let before = came(poll(wait.as_mut()));
    world.at(31);
    follows(follower.as_mut());
    let after = came(poll(wait.as_mut()));

    assert_eq!((begun, before), (None, None));
    assert_eq!(named(after.as_deref()), Some(answer("not_ended", "taken")));
}

/// A wait on a task its waiter is not shown is answered as one on a task that does not exist is,
/// byte for byte, and at once: `nothing`, so that a wait tells no one what it may not read.
///
/// Scenario: as above, where `cy` sent `price?` to bo, opening `task-2`, and is not shown
/// `task-1`; cy waits for 60 seconds on `task-1`, then on `task-99`, which names nothing, each
/// having seen it `taken` with none joined.
///
/// Expected behavior:
/// - each is answered at its first poll, `{"waited":"nothing","seen":[]}`, the two alike.
#[test]
fn a_wait_on_a_hidden_task_is_answered_as_one_on_a_missing_task() {
    let (_world, machine, _bells, _hold) = taken("changed hidden");
    let cy = who("cy");

    let hidden = came(poll(
        pin!(machine.changed_since(&cy, &read("cy", "task-1"), (0, Position::Taken, Some(60))))
            .as_mut(),
    ));
    let missing = came(poll(
        pin!(machine.changed_since(&cy, &read("cy", "task-99"), (0, Position::Taken, Some(60))))
            .as_mut(),
    ));

    let nothing = Some(r#"{"waited":"nothing","seen":[]}"#.to_owned());
    assert_eq!((hidden, missing), (nothing.clone(), nothing));
}
