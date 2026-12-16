// SPDX-License-Identifier: Apache-2.0
//! A fault in what the store keeps beside the ledger or of a task's past, met inside a decision: a
//! task offered again whose `set aside` the ledger does not hold, a turn kept that does not read
//! back, and a cursor kept that does not read back, where an `attend` reads it and where a cursor
//! moves it. Each is answered as that fault at the first conversation.

use kernel::acts::{Assigned, Stated};
use kernel::admit::pull::offered_again;
use kernel::project::{Seen, Thing};
use kernel::shape::ledger::Generation;
use munus_machine::{Admission, Failed};
use store::By;

use super::tried;
use crate::showing::{id, pulled, sent};
use crate::space::{World, agent, answered, attend, made, principal, register, take};

/// The words of a value the store keeps that no spelling reads back.
const UNREAD: &str = "a value the store holds does not read back: bytes that are no JSON: expected value at line 1 \
     column 1";

/// The space where ana sent `status?` to `agent/bo`, opening `task-1`, which bo took, then
/// pulled into the turn `work`.
fn working(space: &str) -> World {
    let (mut world, _) = sent(space);
    assert!(matches!(
        world.act("bo", Some(agent("bo")), take("task-1")),
        Ok(Admission::Landed { .. })
    ));
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    world
}

/// A task offered again whose `set aside` the ledger does not hold is a fault at the first
/// conversation, never decided again.
///
/// Scenario: the space where ana sent `status?` to `agent/bo`, opening `task-1`, which bo took.
/// Three of bo's sessions in a row pull it, each into a turn of its own, and he takes his seat
/// again after each; his fourth pull sets it aside. The owner redrives it, and bo takes it again.
/// The store then answers no entry under the id of that `set aside`; bo pulls `task-1` into the
/// turn `again`, which reads the turns that showed it since it was offered again.
///
/// Expected behavior:
/// - the pull fails as a fault that names the task and the `set aside` the ledger lacks;
/// - it read the store's time once: one conversation.
#[test]
fn a_task_offered_again_whose_set_aside_is_missing_is_a_fault_at_the_first_conversation() {
    let (mut world, _) = sent("offered again");
    assert!(world.act("bo", Some(agent("bo")), take("task-1")).is_ok());
    for session in 1..4 {
        let turn = format!("died-{session}");
        pulled(world.pull("bo", agent("bo"), &turn, &["task-1"]));
        assert!(world.act("bo", None, register("bo")).is_ok());
    }
    pulled(world.pull("bo", agent("bo"), "fourth", &["task-1"]));
    let redrive = Stated::Assign(Assigned::Task(id("task-1")));
    let redrive = made("owner", None, "redrive", redrive);
    assert!(answered(world.machine.admit(&principal("owner"), &redrive, b"")).is_ok());
    assert!(world.act("bo", Some(agent("bo")), take("task-1")).is_ok());
    let Ok(Seen::Task { task, .. }) = world.read("bo", agent("bo"), Thing::Task(id("task-1")))
    else {
        panic!("bo reads no task-1");
    };
    let aside = offered_again(&task, Generation(1)).unwrap();
    world
        .machine
        .store()
        .twist()
        .hide(By::Entries(vec![aside.clone()]), 0);

    let (pulled, tries) = tried(world.machine.store(), || {
        world.pull("bo", agent("bo"), "again", &["task-1"])
    });

    let lacked = format!(
        "the task `task-1` was offered again, and the ledger holds no `set aside` `{}`",
        aside.0
    );
    assert_eq!(pulled.map(|_| ()), Err(Failed::Fault(lacked)));
    assert_eq!(tries, 1);
}

/// A turn kept that does not read back is a fault at the first conversation, never decided again.
///
/// Scenario: the space where bo took `task-1` and pulled it into the turn `work`; the store then
/// answers each turn it keeps with bytes that no spelling reads back. Bo pulls `task-1` into `work`
/// again, which reads the turn he has open.
///
/// Expected behavior:
/// - the pull fails as a fault: a value the store holds does not read back;
/// - it read the store's time once: one conversation.
#[test]
fn a_turn_kept_that_does_not_read_back_is_a_fault_at_the_first_conversation() {
    let world = working("a turn unread");
    world.machine.store().twist().garble_turns();

    let (pulled, tries) = tried(world.machine.store(), || {
        world.pull("bo", agent("bo"), "work", &["task-1"])
    });

    assert_eq!(pulled.map(|_| ()), Err(Failed::Fault(UNREAD.to_owned())));
    assert_eq!(tries, 1);
}

/// A cursor kept that does not read back is a fault where an `attend` reads it, at the first
/// conversation, never decided again.
///
/// Scenario: the space where bo took `task-1` and pulled it into the turn `work`, then reported a
/// cursor shown through it; the store then answers each value of a signal it keeps with bytes that
/// no spelling reads back. Bo attends `work`, which reads his cursor.
///
/// Expected behavior:
/// - the attend fails as a fault: a value the store holds does not read back;
/// - it read the store's time once: one conversation.
#[test]
fn a_cursor_that_does_not_read_back_is_a_fault_where_an_attend_reads_it() {
    let world = working("a cursor attended");
    world.show("bo", "task-1").unwrap();
    world.machine.store().twist().garble_values();
    let attended = made("bo", Some(agent("bo")), "attend", attend("work"));

    let (came, tries) = tried(world.machine.store(), || {
        answered(world.machine.admit(&principal("bo"), &attended, b""))
    });

    assert_eq!(came, Err(Failed::Fault(UNREAD.to_owned())));
    assert_eq!(tries, 1);
}

/// A cursor kept that does not read back is a fault where a cursor moves it, at the first
/// conversation, never decided again.
///
/// Scenario: the space where bo took `task-1` and pulled it into the turn `work`, then reported a
/// cursor shown through it; the store then answers each value of a signal it keeps with bytes that
/// no spelling reads back. Bo reports the cursor again, which is kept over the one kept.
///
/// Expected behavior:
/// - the cursor fails as a fault: a value the store holds does not read back;
/// - it read the store's time once: one conversation.
#[test]
fn a_cursor_that_does_not_read_back_is_a_fault_where_a_cursor_moves_it() {
    let world = working("a cursor moved");
    world.show("bo", "task-1").unwrap();
    world.machine.store().twist().garble_values();

    let (shown, tries) = tried(world.machine.store(), || world.show("bo", "task-1"));

    assert_eq!(shown.map(|_| ()), Err(Failed::Fault(UNREAD.to_owned())));
    assert_eq!(tries, 1);
}
