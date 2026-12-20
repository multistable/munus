// SPDX-License-Identifier: Apache-2.0
//! A retry of a message that joined a task (§4.3; §8.1, step 2; §9, clause 3): its entry names the
//! task alone, so the message it answered with is found among those the task lists, by its source,
//! its author and its act's id, all of them asked in one round.

use munus_kernel::acts::{Canceling, Made, Stated, Taking};
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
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
fn joined(message: &Id) -> Receipt {
    Receipt {
        refers: Referred::Message(message.clone()),
        outcome: None,
        wake: None,
        incarnation: None,
    }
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
        assert_eq!(again.receipt, Some(joined(message)));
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

    assert_eq!(hers.receipt, Some(joined(&messages[0])));
    assert_eq!(his.receipt, Some(joined(&messages[1])));
}

/// One principal that holds both seats of a task, and speaks on it from each under one id, is
/// answered, from each seat, with the message it said as that seat: an act's author is its
/// principal and the seat it is made as.
///
/// Scenario: ana holds `agent/ana`, and registers `agent/desk` too. As `agent/ana` she sends `agent/desk`
/// `task-1`, and takes it as `agent/desk`. As `agent/desk` she says about it to `agent/ana`
/// under the id `m1`; then as `agent/ana` to `agent/desk` under `m1` too. Each is sent again
/// (§4.3; §9, clause 3: the id is scoped to its author, the principal and the seat it named).
///
/// Expected behavior:
/// - both are admitted, two messages joining `task-1`;
/// - the retry as `agent/desk` is answered with the first, and the one as `agent/ana` with the
///   second.
#[test]
fn one_principal_speaking_from_both_seats_under_one_id_is_answered_from_each_with_its_own() {
    let mut world = World::new(&AGENTS, &[]);
    let (ana, desk) = (seat("agent", "ana"), seat("agent", "desk"));
    let take = Take {
        seat: desk.clone(),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    landed(world.decided(&under(
        "ana",
        Some(ana.clone()),
        "s1",
        "s1",
        Stated::Send(crate::saying::acts::send(&desk, Vec::new())),
    )));
    landed(world.decided(&under(
        "ana",
        Some(desk.clone()),
        "t1",
        "t1",
        Stated::Take(Taking::Task(one())),
    )));
    let said = [
        under(
            "ana",
            Some(desk.clone()),
            "m1",
            "from the holder",
            Stated::Send(about(&ana, "task-1")),
        ),
        under(
            "ana",
            Some(ana.clone()),
            "m1",
            "from the sender",
            Stated::Send(about(&desk, "task-1")),
        ),
    ];
    for said in &said {
        landed(world.decided(said));
    }
    let messages = messages(&world);

    let again: Vec<_> = (said.iter())
        .map(|said| landed(world.decided(said)).receipt)
        .collect();

    assert_eq!(messages.len(), 2);
    assert_eq!(
        again,
        [Some(joined(&messages[0])), Some(joined(&messages[1]))]
    );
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

    assert_eq!(again.receipt, Some(joined(&messages[39])));
    let [.., last] = rounds.as_slice() else {
        panic!("no round");
    };
    assert_eq!(rounds.len(), 5);
    let every = (messages.iter()).all(|id| last.contains(&Question::Message(id.clone())));
    assert!(every && last.len() == 100, "{last:?}");
}
