// SPDX-License-Identifier: Apache-2.0
//! A fault in what a read finds of the ledger, met inside a decision or a read: an entry that does
//! not read back, a message whose act left no entry or whose entry keeps no content, and a task or
//! its message, shown by a pull, that the store no longer holds when it is read. Each is answered as
//! that fault, from the call's first conversation.

use kernel::project::{Read, Reader, Thing};
use kernel::shape::ledger::Id;
use kernel::shape::parties::Credential;
use munus_machine::{Admission, Failed};
use store::By;
use wire::{Signal, Text};

use super::tried;
use crate::showing::{id, sent};
use crate::space::{World, agent, answered, made, principal, send, take};

/// The read of `message-1` as bo, at his seat.
fn message() -> Read {
    Read {
        reader: Reader {
            credential: Credential("bo".to_owned()),
            seat: agent("bo"),
            capacity: None,
        },
        of: Thing::Message(id("message-1")),
    }
}

/// What bo's read of what `message-1` says came to in `world`, and how many times it read the
/// store's time.
fn says(world: &World) -> (Result<Option<Vec<u8>>, Failed>, usize) {
    tried(world.machine.store(), || {
        answered(world.machine.content(&principal("bo"), &message()))
    })
}

/// What bo's pull of `task-1` into the turn `work`, as the wire carries it, came to in `world`,
/// and how many times it read the store's time.
fn pulls(world: &World) -> (Result<(), Failed>, usize) {
    let line = r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"work","tasks":["task-1"]}}"#;
    let signal: Signal = serde_json::from_str(line).unwrap();
    let bo = Text::new("bo").unwrap();
    tried(world.machine.store(), || {
        answered(world.machine.heard(&bo, &signal)).map(|_| ())
    })
}

/// The space where ana sent `status?` to `agent/bo`, under the act `act-4`, opening `task-1`,
/// which bo took.
fn taken(space: &str) -> World {
    let (mut world, _) = sent(space);
    assert!(matches!(
        world.act("bo", Some(agent("bo")), take("task-1")),
        Ok(Admission::Landed { .. })
    ));
    world
}

/// An entry that does not read back is a fault at the first conversation, never decided again.
///
/// Scenario: the space where ana sent `status?` to `agent/bo` under the act `act-4`; the store then
/// answers each row it finds by an index with bytes that no spelling reads back. Ana sends again
/// under `act-4`, whose entry admission reads first, to see whether the act was recorded.
///
/// Expected behavior:
/// - the send fails as a fault: a value the store holds does not read back;
/// - it read the store's time once: one conversation.
#[test]
fn an_entry_that_does_not_read_back_is_a_fault_at_the_first_conversation() {
    let (world, _) = sent("an entry unread");
    world.machine.store().twist().garble_rows();
    let again = made(
        "ana",
        Some(agent("ana")),
        "act-4",
        send(agent("bo"), "status?"),
    );

    let (came, tries) = tried(world.machine.store(), || {
        answered(world.machine.admit(&principal("ana"), &again, b"content"))
    });

    assert_eq!(
        came,
        Err(Failed::Fault(
            "a value the store holds does not read back: bytes that are no JSON: expected value \
             at line 1 column 1"
                .to_owned()
        ))
    );
    assert_eq!(tries, 1);
}

/// A message whose act left no entry is a fault where what it says is read, at the first
/// conversation, never read again.
///
/// Scenario: the space where ana sent `status?` to `agent/bo` under the act `act-4`; the store
/// then answers no entry under `act-4`. Bo reads what `message-1` says.
///
/// Expected behavior:
/// - the read fails as a fault that names the message;
/// - it read the store's time once: one conversation.
#[test]
fn a_message_whose_act_left_no_entry_is_a_fault_where_what_it_says_is_read() {
    let (world, _) = sent("no entry");
    world
        .machine
        .store()
        .twist()
        .hide(By::Entries(vec![Id("act-4".to_owned())]), 0);

    let (said, tries) = says(&world);

    assert_eq!(
        said,
        Err(Failed::Fault(
            "the message `message-1` names no entry of an act under its source".to_owned()
        ))
    );
    assert_eq!(tries, 1);
}

/// A message whose entry keeps no content is a fault where what it says is read, at the first
/// conversation, never read again.
///
/// Scenario: the space where ana sent `status?` to `agent/bo`; the store then keeps no content
/// with any entry. Bo reads what `message-1` says.
///
/// Expected behavior:
/// - the read fails as a fault that names the message;
/// - it read the store's time once: one conversation.
#[test]
fn a_message_whose_entry_keeps_no_content_is_a_fault_where_what_it_says_is_read() {
    let (world, _) = sent("no content");
    world.machine.store().twist().withhold_content();

    let (said, tries) = says(&world);

    assert_eq!(
        said,
        Err(Failed::Fault(
            "the store keeps no content with the entry of the act that made the message \
             `message-1`"
                .to_owned()
        ))
    );
    assert_eq!(tries, 1);
}

/// A task a pull shows that the store no longer holds when it is read is a fault, never pulled
/// again.
///
/// Scenario: the space where bo took `task-1`; the store answers the pull's own read of `task-1`
/// as it holds it, then no row of it. Bo pulls `task-1` into the turn `work` through the wire,
/// which reads each task it shows, as bo.
///
/// Expected behavior:
/// - the pull fails as a fault that names the task;
/// - it read the store's time twice: the pull's one conversation, then the read of the task.
#[test]
fn a_task_a_pull_shows_that_reads_as_nothing_is_a_fault() {
    let world = taken("a task lost");
    world
        .machine
        .store()
        .twist()
        .hide(By::Facts(vec![id("task-1")]), 1);

    let (pulled, tries) = pulls(&world);

    assert_eq!(
        pulled,
        Err(Failed::Fault(
            "the task `task-1` a pull shows reads as no task".to_owned()
        ))
    );
    assert_eq!(tries, 2);
}

/// The message of a task a pull shows that the store does not hold is a fault, never pulled again.
///
/// Scenario: the space where bo took `task-1`; the store then answers no row of `message-1`, which
/// the pull's own conversation does not read. Bo pulls `task-1` into the turn `work` through the
/// wire, which reads each task it shows, then its message, as bo.
///
/// Expected behavior:
/// - the pull fails as a fault that names the task;
/// - it read the store's time twice: the pull's one conversation, and the one that reads the
///   tasks it shows and then their messages.
#[test]
fn the_message_of_a_task_a_pull_shows_that_reads_as_nothing_is_a_fault() {
    let world = taken("a message lost");
    world
        .machine
        .store()
        .twist()
        .hide(By::Facts(vec![id("message-1")]), 0);

    let (pulled, tries) = pulls(&world);

    assert_eq!(
        pulled,
        Err(Failed::Fault(
            "the message of the task `task-1` a pull shows reads as no message".to_owned()
        ))
    );
    assert_eq!(tries, 2);
}
