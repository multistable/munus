// SPDX-License-Identifier: Apache-2.0
//! Many tasks waiting at one key of a door, one hand at once (§8.2, step 10; §8.4, rule 4): a key's
//! tasks are handed one at a time, in the order of its head, so a hand's end moves only the task
//! first at its key, and a bell costs the store the same reads however many tasks wait behind it.

use kernel::seats::door::Replying;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::Id;
use kernel::shape::seats::Seat;

use super::blocked::{opened, sent};
use super::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines};

/// The key every task is sent to.
fn key() -> Seat {
    at("run/k0")
}

/// How many bells the cost of one is read over.
const BELLS: usize = 4;

/// What ringing a bell cost the store, after `waiting` tasks were sent to one key of a door that
/// has one hand at once and the first was rung: for each of [`BELLS`] bells, the door's `taken` to
/// the hand outstanding, then the courier's pass that rings the next, at the time 0; the reads at
/// a head each made, and the facts each read by id, in all, and the tasks rung in order.
fn cost(waiting: usize) -> (usize, usize, Vec<Id>) {
    let mut world = World::new(&format!("queued-{waiting}"), lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    opened(&world, "runtime", &registration);
    let tasks: Vec<Id> = (0..waiting)
        .map(|n| sent(&mut world, key(), &format!("work {n}")))
        .collect();
    world.at(0);
    let mut bells = world.react().unwrap().bells();
    let store = world.machine.store();
    let (reads, _) = (store.reads(), store.facts_read());
    let mut rung = Vec::new();
    for _ in 0..BELLS {
        let bell = bells.remove(0);
        let replying = Replying {
            door: registration.clone(),
            hand: bell.id.clone(),
            task: bell.task.clone(),
            answer: Some(Reply::Taken),
        };
        answered(world.machine.reply(&replying)).unwrap();
        rung.push(bell.task);
        bells = world.react().unwrap().bells();
    }
    let read = store.reads() - reads;
    let by_id = store.facts_read().len();
    assert_eq!(rung, tasks[..BELLS]);
    (read, by_id, rung)
}

/// A bell costs the store the same reads with 20 tasks waiting at its key as with 200: the end of
/// a hand moves the task first at the key alone, and no task behind it is read by id again.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends 20 tasks to
/// `agent/run/k0`, and, in a space of its own, 200; the courier rings the first; then, four times,
/// the door says `taken` to the hand outstanding and the courier passes, at the time 0 (§8.2, step
/// 10; §8.4, rule 4).
///
/// Expected behavior:
/// - each rings the tasks in the order sent;
/// - the four bells cost as many reads at a head, and as many reads of a fact by its id, with 200
///   waiting as with 20.
#[test]
fn a_bell_costs_the_same_reads_whatever_waits_behind_it_at_its_key() {
    let (few_reads, few_by_id, _) = cost(20);
    let (many_reads, many_by_id, _) = cost(200);

    assert_eq!((many_reads, many_by_id), (few_reads, few_by_id));
}
