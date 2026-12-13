// SPDX-License-Identifier: Apache-2.0
//! A runtime that reports a task complete as soon as its door says `taken` (§4.4; §8.4, rules 2
//! to 4): its report may land before the plane takes the door's reply. The report takes the task,
//! and that take ends the hand, as the reply `taken` would, so that the door hands the next task
//! at once and never waits out the hand's wait; the reply that comes after decides nothing.

use kernel::acts::Stated;
use kernel::project::{Seen, Thing};
use kernel::saying::on::Report;
use kernel::seats::door::Replying;
use kernel::shape::act::Act;
use kernel::shape::envelope::Said;
use kernel::shape::hand::{Hands, Reply};
use kernel::shape::ledger::{Id, Name};
use kernel::shape::machine::Reaction;
use kernel::shape::seats::Seat;

use super::blocked::{opened, sent};
use super::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines};

/// How many tasks ana sends at a time, each wave once the one before is rung, so that what waits
/// at the door stays few and the test quick.
const WAVE: usize = 10;

/// The seat every task is sent to: a key under the runtime's registration.
fn seat() -> Seat {
    at("run/k0")
}

/// A world with the role `agent` matched by prefix, ana at `agent/ana`, and the runtime registered
/// at `agent/run` with its door open, one hand at once; the registration.
fn door_world(name: &str) -> (World, Id) {
    let mut world = World::new(name, lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    opened(&world, "runtime", &registration);
    (world, registration)
}

/// The tasks the courier's passes at 0 ring, pass after pass, until one rings nothing: the
/// runtime reporting each task rung complete before the plane takes the door's `taken`, which
/// comes right after, as a runtime that reports at once races the reply. The clock never moves,
/// so each bell is rung within a second of its hand.
fn rung_with_reports(world: &mut World, registration: &Id, bound: usize) -> Vec<Id> {
    world.at(0);
    let mut rung = Vec::new();
    for _ in 0..bound {
        let bells = world.react().unwrap().bells();
        if bells.is_empty() {
            return rung;
        }
        for bell in bells {
            let done = Stated::Report(Report {
                task: bell.task.clone(),
                completion: true,
            });
            world.act("runtime", Some(bell.key.clone()), done).unwrap();
            let replying = Replying {
                door: registration.clone(),
                hand: bell.id.clone(),
                task: bell.task.clone(),
                answer: Some(Reply::Taken),
            };
            answered(world.machine.reply(&replying)).unwrap();
            rung.push(bell.task);
        }
    }
    rung
}

/// The runtime's door, as its registrant reads it: whether it reads unreached, and the hands
/// outstanding there.
fn door(world: &World, registration: &Id) -> Hands {
    match world.read("runtime", at("run"), Thing::Door(registration.clone())) {
        Ok(Seen::Door { hands, .. }) => hands,
        other => panic!("the door did not read: {other:?}"),
    }
}

/// A hundred tasks at one door, whose runtime reports each complete before the plane takes the
/// door's `taken`, are all rung, in the order sent, without the clock moving: the report's take
/// ends the hand, so the door is never held by a hand that was answered, and nothing is charged to
/// it.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends 100 tasks to
/// `agent/run/k0`, ten at a time, each ten once the ten before are rung; the courier passes at 0
/// until a pass rings nothing, and for each bell the runtime reports the task complete, then the
/// door says `taken` (§4.4; §8.4, rules 2, 3 and 4).
///
/// Expected behavior:
/// - every one of the 100 tasks is rung, once, in the order sent, at the time 0;
/// - at the end the door reads reached, with no hand outstanding, and the ledger holds no hand
///   that ran out `unknown`: nothing was charged to the door.
#[test]
fn a_hundred_tasks_reported_before_their_taken_are_each_rung_at_once() {
    let (mut world, registration) = door_world("reported-early");
    let mut tasks = Vec::new();
    let mut rung = Vec::new();

    for wave in 0..100 / WAVE {
        let sent_now: Vec<Id> = (0..WAVE)
            .map(|n| sent(&mut world, seat(), &format!("work {wave}.{n}")))
            .collect();
        tasks.extend(sent_now);
        rung.extend(rung_with_reports(&mut world, &registration, WAVE + 2));
    }
    let hands = door(&world, &registration);
    let unknown = (world.ledger().into_iter())
        .filter(|entry| {
            entry.act == Act::Reaction(Reaction::Hand)
                && entry.declared.said == [Said::Name(Name("unknown".to_owned()))]
        })
        .count();

    assert_eq!(rung, tasks);
    assert!(!hands.unreached, "{hands:?}");
    assert!(hands.outstanding.is_empty(), "{hands:?}");
    assert_eq!(unknown, 0);
}
