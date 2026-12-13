// SPDX-License-Identifier: Apache-2.0
//! Queued tasks that leave their keys while their door is busy (§8.2, steps 4 and 10; §8.4, rules
//! 2 and 4): each step that takes a task first at its key out of the door's queue takes its entry
//! out with it, so the door never stalls on what left, hands every task still there, then one sent
//! later, in order, and the bell after costs what any bell does.

use kernel::acts::{Canceling, Stated};
use kernel::shape::hand::Reply;
use kernel::shape::ledger::Id;

use super::answered::{door_world, reply};
use super::blocked::sent;
use super::doors::at;

/// The tasks rung at a door of one hand at once over 16 keys, one task at each, after the first is
/// rung and ana cancels the next `canceled`, each first at its key and queued behind the busy door,
/// then sends one more to a key of its own: the door saying `taken` to each bell, pass after pass
/// at 0, until a pass rings nothing; the tasks sent, the last the one sent after the cancels.
fn canceled_at_the_head(canceled: usize) -> (Vec<Id>, Vec<Id>) {
    let (mut world, registration) = door_world(&format!("left-canceled-{canceled}"), 1);
    let mut tasks: Vec<Id> = (0..16)
        .map(|n| sent(&mut world, at(&format!("run/k{n}")), &format!("work {n}")))
        .collect();
    world.at(0);
    let mut bells = world.react().unwrap().bells();
    for id in &tasks[1..=canceled] {
        let cancel = Stated::Cancel(Canceling::Task(id.clone()));
        world.act("ana", Some(at("ana")), cancel).unwrap();
    }
    tasks.push(sent(&mut world, at("run/k16"), "later"));
    let mut rung = Vec::new();
    while let Some(bell) = bells.pop() {
        reply(&world, &registration, &bell, Reply::Taken);
        rung.push(bell.task);
        bells = world.react().unwrap().bells();
    }
    (tasks, rung)
}

/// Three queued tasks canceled at the head of a busy door's queue leave it with their entries: the
/// door hands every task left, then one sent after, in order.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of `run/k0` to `run/k15`; the courier rings the first; ana cancels the next three, each first at
/// its key and queued behind the busy door, then sends one more to `run/k16`; the door says `taken`
/// to each bell, and the courier passes, at 0, until a pass rings nothing (§8.4, rules 2 and 4).
///
/// Expected behavior:
/// - the first task, then the fifth to the sixteenth, then the one sent after, are rung, once
///   each, in that order.
#[test]
fn three_canceled_at_the_head_of_a_busy_door_s_queue_leave_it_draining() {
    let (tasks, rung) = canceled_at_the_head(3);

    assert_eq!(rung, [&tasks[..1], &tasks[4..]].concat());
}

/// The same with five canceled.
///
/// Scenario: as above, ana canceling the next five.
///
/// Expected behavior:
/// - the first task, then the seventh to the sixteenth, then the one sent after, are rung, once
///   each, in that order.
#[test]
fn five_canceled_at_the_head_of_a_busy_door_s_queue_leave_it_draining() {
    let (tasks, rung) = canceled_at_the_head(5);

    assert_eq!(rung, [&tasks[..1], &tasks[6..]].concat());
}

/// The same with every queued task canceled.
///
/// Scenario: as above, ana canceling all fifteen queued.
///
/// Expected behavior:
/// - the first task, then the one sent after, are rung, in that order.
#[test]
fn every_queued_task_canceled_at_a_busy_door_leaves_it_draining() {
    let (tasks, rung) = canceled_at_the_head(15);

    assert_eq!(rung, [&tasks[..1], &tasks[16..]].concat());
}

/// What the first bell after ana cancels the three tasks queued at the head of a busy door over
/// `keys` keys costs the store: the door's `taken` to the hand outstanding, then the courier's pass
/// that rings the next, at 0; the reads at a head it made, and the facts it read by id.
fn bell_after_three_canceled(keys: usize) -> (usize, usize) {
    let (mut world, registration) = door_world(&format!("left-bell-{keys}"), 1);
    let tasks: Vec<Id> = (0..keys)
        .map(|n| sent(&mut world, at(&format!("run/k{n}")), &format!("work {n}")))
        .collect();
    world.at(0);
    let bell = world.react().unwrap().bells().remove(0);
    for id in &tasks[1..=3] {
        let cancel = Stated::Cancel(Canceling::Task(id.clone()));
        world.act("ana", Some(at("ana")), cancel).unwrap();
    }
    let store = world.machine.store();
    let (reads, _) = (store.reads(), store.facts_read());
    reply(&world, &registration, &bell, Reply::Taken);
    let next = world.react().unwrap().bells();
    assert_eq!(
        (next.iter()).map(|bell| &bell.task).collect::<Vec<_>>(),
        [&tasks[4]]
    );
    (store.reads() - reads, store.facts_read().len())
}

/// The cancels at the head of a busy door's queue take their entries out in their own steps: the
/// bell after costs the store as much at 200 keys as at 16, reading none of the tasks behind.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of 16 keys under it, and, in a space of its own, to each of 200; the courier rings the first;
/// ana cancels the next three, each queued; then the door says `taken` to the first bell, and the
/// courier passes, at 0 (§8.4, rules 2 and 4).
///
/// Expected behavior:
/// - each pass rings the fifth task;
/// - the bell costs as many reads at a head, and as many reads of a fact by its id, at 200 keys as
///   at 16.
#[test]
fn the_bell_after_cancels_at_the_head_costs_the_same_whatever_the_keys() {
    let few = bell_after_three_canceled(16);
    let many = bell_after_three_canceled(200);

    assert_eq!(many, few);
}
