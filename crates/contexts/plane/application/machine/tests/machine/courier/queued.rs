// SPDX-License-Identifier: Apache-2.0
//! Many tasks waiting at a door, one hand at once (§8.2, step 10; §8.4, rule 4): a key's tasks are
//! handed one at a time, in the order of its head, so a hand's end moves only the task first at its
//! key; and the door keeps what its capacity holds back in its own queue, so a bell costs the store
//! the same reads however many tasks wait behind it, at its key or at others, and reads no message
//! to hand the next.

use std::collections::BTreeSet;

use kernel::seats::door::Replying;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::Id;
use kernel::shape::seats::Seat;

use super::blocked::{opened, sent};
use super::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines};

/// How many bells the cost of one is read over, at one key.
const BELLS: usize = 4;

/// Where the tasks are sent, under the door, and when it opens.
#[derive(Clone, Copy, Debug)]
enum Keys {
    /// All to one key, the door open.
    One,
    /// Each to a key of its own, the door open.
    Each,
    /// To this many keys in turn, before the door opens over them.
    Backlog(usize),
}

/// The key the `n`th task is sent to, as `keys` says.
fn key(n: usize, keys: Keys) -> Seat {
    match keys {
        Keys::One => at("run/k0"),
        Keys::Each => at(&format!("run/k{n}")),
        Keys::Backlog(over) => at(&format!("run/k{}", n % over)),
    }
}

/// What ringing `bells` bells cost the store, after `waiting` tasks were sent, to one key of a
/// door that has one hand at once, each to a key of its own, or to keys in turn before the door
/// opens, as `keys` says, and the first was rung: for each bell, the door's `taken` to the hand
/// outstanding, then the courier's pass that
/// rings the next, at the time 0; the reads at a head they made, the ids of the facts they read by
/// id, and the tasks rung in order.
fn cost(waiting: usize, keys: Keys, bells: usize) -> (usize, Vec<Id>, Vec<Id>) {
    let mut world = World::new(&format!("queued-{waiting}-{keys:?}"), lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    let backlog = matches!(keys, Keys::Backlog(_));
    if !backlog {
        opened(&world, "runtime", &registration);
    }
    let tasks: Vec<Id> = (0..waiting)
        .map(|n| sent(&mut world, key(n, keys), &format!("work {n}")))
        .collect();
    if backlog {
        opened(&world, "runtime", &registration);
    }
    world.at(0);
    let mut rung_now = world.react().unwrap().bells();
    let store = world.machine.store();
    let (reads, _) = (store.reads(), store.facts_read());
    let mut rung = Vec::new();
    for _ in 0..bells {
        let bell = rung_now.remove(0);
        let replying = Replying {
            door: registration.clone(),
            hand: bell.id.clone(),
            task: bell.task.clone(),
            answer: Some(Reply::Taken),
        };
        answered(world.machine.reply(&replying)).unwrap();
        rung.push(bell.task);
        rung_now = world.react().unwrap().bells();
    }
    let read = store.reads() - reads;
    let by_id = store.facts_read();
    rung.extend(rung_now.into_iter().map(|bell| bell.task));
    assert_eq!(rung, tasks[..=bells]);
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
    let (few_reads, few_by_id, _) = cost(20, Keys::One, BELLS);
    let (many_reads, many_by_id, _) = cost(200, Keys::One, BELLS);

    assert_eq!((many_reads, many_by_id.len()), (few_reads, few_by_id.len()));
}

/// A bell costs the store the same reads with 1 key waiting behind it at its door, each with one
/// task, as with 10 and as with 200, and reads no message but the one the door's `taken` reads: the
/// door holds back what its capacity holds back in its own queue, and hands the next from it,
/// reading only the task it hands, whose keys need no message.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of 2 keys under it, and, in spaces of their own, to each of 11 and of 201; the courier rings the
/// first; then the door says `taken` to it and the courier passes and rings the next, at the time
/// 0 (§8.2, step 10; §8.4, rules 2 and 4).
///
/// Expected behavior:
/// - each rings the first two tasks, in the order sent;
/// - the bell costs as many reads at a head, and as many reads of a fact by its id, with 200 keys
///   behind it as with 10 and with 1;
/// - the facts it reads by id hold one message, the one the take reads the copies of (§4.7), and
///   not the message of the task it hands next.
#[test]
fn a_bell_costs_the_same_reads_whatever_keys_wait_behind_it_and_reads_no_message_to_hand_on() {
    let costs: Vec<(usize, Vec<Id>)> = [2, 11, 201]
        .map(|waiting| {
            let (read, by_id, _) = cost(waiting, Keys::Each, 1);
            (read, by_id)
        })
        .into();
    let counts: Vec<(usize, usize)> = (costs.iter())
        .map(|(read, by_id)| (*read, by_id.len()))
        .collect();
    let messages: Vec<BTreeSet<&Id>> = (costs.iter())
        .map(|(_, by_id)| {
            (by_id.iter())
                .filter(|id| id.0.starts_with("message"))
                .collect()
        })
        .collect();

    assert_eq!(counts, [counts[0]; 3]);
    for read in &messages {
        assert_eq!(read.len(), 1, "{read:?}");
    }
}

/// A door opened over a backlog builds its queue at its first pass, and then a bell costs the store
/// the same reads with 200 keys behind it, three tasks at each, as with 20 and as with 5.
///
/// Scenario: the runtime registered at `agent/run`, its door not yet open; ana sends three tasks to
/// each of 5 keys under it, in turn, and, in spaces of their own, to each of 20 and of 200; the
/// runtime opens its door, one hand at once; the courier passes at 0 and rings the first; then,
/// four times, the door says `taken` to it and the courier passes and rings the next (§8.4, rules
/// 2 and 4).
///
/// Expected behavior:
/// - each rings the first five tasks, in the order sent;
/// - the four bells cost as many reads at a head, and as many reads of a fact by its id, with 200
///   keys behind them as with 20 and with 5.
#[test]
fn a_door_opened_over_a_backlog_rings_each_bell_at_the_same_cost() {
    let counts: Vec<(usize, usize)> = [5, 20, 200]
        .map(|over| {
            let (read, by_id, _) = cost(3 * over, Keys::Backlog(over), BELLS);
            (read, by_id.len())
        })
        .into();

    assert_eq!(counts, [counts[0]; 3]);
}
