// SPDX-License-Identifier: Apache-2.0
//! A retry of a message that joined a task (§4.3; §8.1, step 2; §9, clause 3): its entry names the
//! task alone, so the message it answered with is found among those the task lists, by its source,
//! its author and its act's id, all of them asked in one round.

use munus_kernel::acts::{Canceling, Made, Stated, Taking};
use munus_kernel::saying::task;
use munus_kernel::shape::ask::Question;
use munus_kernel::shape::ledger::Id;
use munus_kernel::shape::machine::{Receipt, Referred};

use super::{conflict, landed, refused, sent, under};
use crate::saying::acts::{AGENTS, one};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::seat;

/// `who`'s message of what `digest` names about `task-1`, to `to`'s seat, under the id `id`.
fn says(who: &str, to: &str, id: &str, digest: &str) -> Made {
    under(
        who,
        Some(seat("agent", who)),
        id,
        digest,
        Stated::Send(about(&seat("agent", to), "task-1")),
    )
}

/// A space in which ana sent bo `task-1` and bo took it.
fn taken() -> World {
    let mut world = World::new(&AGENTS, &[]);
    landed(world.decided(&sent("s1", "x")));
    landed(world.decided(&under(
        "bo",
        Some(seat("agent", "bo")),
        "t1",
        "t1",
        Stated::Take(Taking::Task(one())),
    )));
    world
}

/// The receipt of a message that joined a task: the message, with no outcome and no wake.
fn joined(message: &Id) -> Option<Receipt> {
    Some(Receipt {
        refers: Referred::Message(message.clone()),
        outcome: None,
        wake: None,
    })
}

/// The messages that joined `task-1`, in order.
fn messages(world: &World) -> Vec<Id> {
    task::history(world.task(&one()).expect("the task"))
        .joined
        .clone()
}

/// A message that joined a task, sent again under its id, is answered with itself, whichever of the
/// task's parties said it and whatever joined the task since, and is said once.
///
/// Scenario: ana sends bo `task-1`, who takes it. bo says about it under `b1`, ana under `a1`, and
/// bo under `b2`; then ana cancels the task. Each of the three is sent again, with its digest, as a
/// client that lost its answer sends it (§4.3; §8.1, step 2).
///
/// Expected behavior:
/// - each retry is answered as a retry, with its own message, the first, the second and the third
///   that joined the task, and its own entry;
/// - the space's state is as the cancel left it.
#[test]
fn a_message_that_joined_a_task_is_answered_again_with_itself() {
    let mut world = taken();
    let said = [
        says("bo", "ana", "b1", "which base?"),
        says("ana", "bo", "a1", "ten"),
        says("bo", "ana", "b2", "thanks"),
    ];
    let first: Vec<_> = (said.iter())
        .map(|said| landed(world.decided(said)))
        .collect();
    landed(world.decided(&under(
        "ana",
        Some(seat("agent", "ana")),
        "c1",
        "c1",
        Stated::Cancel(Canceling::Task(one())),
    )));
    let before = world.state.clone();
    let messages = messages(&world);

    for ((said, first), message) in said.iter().zip(&first).zip(&messages) {
        let again = landed(world.decided(said));

        assert!(again.retried);
        assert_eq!(again.receipt, joined(message));
        assert_eq!((&again.act, &again.receipt), (&first.act, &first.receipt));
        assert_eq!(again.entries().count(), 0);
    }
    assert_eq!(messages.len(), 3);
    assert_eq!(world.state, before);
}

/// Two authors who made one id on one task are each answered with their own message.
///
/// Scenario: ana and bo each say about `task-1` under the id `m1`, and each sends it again (§9,
/// clause 3: the id is scoped to its author).
///
/// Expected behavior:
/// - ana's retry is answered with the message she said, and bo's with his.
#[test]
fn two_authors_under_one_id_on_one_task_are_each_answered_with_their_own_message() {
    let mut world = taken();
    let (ana, bo) = (
        says("ana", "bo", "m1", "hers"),
        says("bo", "ana", "m1", "his"),
    );
    landed(world.decided(&ana));
    landed(world.decided(&bo));
    let messages = messages(&world);

    let hers = landed(world.decided(&ana));
    let his = landed(world.decided(&bo));

    assert_eq!(hers.receipt, joined(&messages[0]));
    assert_eq!(his.receipt, joined(&messages[1]));
}

/// Another act under the id of a message that joined a task is refused `id_conflict`, naming that
/// message and not its task.
///
/// Scenario: bo says about `task-1` under `b1`, and then says other words under `b1` (§8.1, step 2).
///
/// Expected behavior:
/// - the second is refused `id_conflict`, naming the message bo said first; it joins nothing.
#[test]
fn another_act_under_the_id_of_a_joined_message_is_refused_naming_the_message() {
    let mut world = taken();
    landed(world.decided(&says("bo", "ana", "b1", "which base?")));
    let messages = messages(&world);

    let reworded = refused(world.decided(&says("bo", "ana", "b1", "which one?")));

    assert_eq!(reworded, conflict(&messages[0].0));
    assert_eq!(super::joined::messages(&world), messages);
}

/// A retry on a task that many messages joined asks for them all in one round, so that how many
/// rounds it takes does not grow with the task.
///
/// Scenario: bo says about `task-1` a hundred times, and sends the fortieth again.
///
/// Expected behavior:
/// - the retry is answered with the fortieth message;
/// - it takes five rounds, its principal, its entry, the entries under its id, the task, and last
///   the hundred messages and nothing else.
#[test]
fn a_retry_on_a_task_of_a_hundred_messages_asks_for_them_in_one_round() {
    let mut world = taken();
    let said: Vec<Made> = (1..=100)
        .map(|n| says("bo", "ana", &format!("b{n}"), &format!("words {n}")))
        .collect();
    for said in &said {
        landed(world.decided(said));
    }
    let messages = messages(&world);

    let rounds = world.rounds_of(&said[39]);
    let again = landed(world.decided(&said[39]));

    assert_eq!(again.receipt, joined(&messages[39]));
    let [.., last] = rounds.as_slice() else {
        panic!("no round");
    };
    assert_eq!(rounds.len(), 5);
    let asked: Vec<&Id> = (last.iter())
        .filter_map(|question| match question {
            Question::Message(id) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!((asked.len(), last.len()), (100, 100));
}
