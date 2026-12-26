// SPDX-License-Identifier: Apache-2.0
//! Many doors with something due in one pass beyond a first bell (§8.2, steps 1 to 10; §8.4): bells
//! that run out together, retries due together, tasks taken and never fetched, and tasks a hold's
//! end returns. What is due is all done, whatever its number, and no door waits on another's.

use std::collections::BTreeSet;

use kernel::acts::Stated;
use kernel::seats::door::Replying;
use kernel::shape::hand::{Outstanding, Reply};
use kernel::shape::ledger::{Fact, Id, Time};
use munus_machine::{Pass, Standing};

use super::super::blocked::{opened, sent};
use super::super::doors::{at, declared, register, registered};
use crate::space::{World, answered, declare_for, lines, send, take};

/// A world with ana at `agent/ana` and `doors` registrations by prefix, each its own principal's at
/// `agent/r<i>` with its door open, and `each` tasks ana sent to the one key `agent/r<i>/k` of each.
fn world(name: &str, doors: usize, each: usize) -> World {
    let mut world = World::new(name, lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    for door in 0..doors {
        let who = format!("run{door}");
        let registration = registered(world.act(&who, None, register(&format!("r{door}"))));
        opened(&world, &who, &registration);
        for n in 0..each {
            sent(&mut world, at(&format!("r{door}/k")), &format!("work {n}"));
        }
    }
    world
}

/// Each bell the courier's passes at `now` leave, until one leaves none and records nothing.
fn bells(world: &World, now: u64) -> Vec<Outstanding> {
    world.at(now);
    let mut bells = Vec::new();
    for _ in 0..512 {
        match world.react() {
            Ok(Pass::Quiet) => return bells,
            Ok(pass) => bells.extend(pass.bells()),
            Err(failed) => panic!("a pass at {now} failed: {failed:?}"),
        }
    }
    panic!("no end in 512 passes at {now}");
}

/// The doors `bells` were rung at.
fn doors(bells: &[Outstanding]) -> BTreeSet<Id> {
    (bells.iter())
        .map(|bell| bell.door.registration.clone())
        .collect()
}

/// Each door answers each of `bells` with `taken`.
fn taken(world: &World, bells: &[Outstanding]) {
    for bell in bells {
        let replying = Replying {
            door: bell.door.registration.clone(),
            hand: bell.id.clone(),
            task: bell.task.clone(),
            answer: Some(Reply::Taken),
        };
        answered(world.machine.reply(&replying)).unwrap();
    }
}

/// Bells that run out together at a hundred doors are recorded, and each door is rung again a minute
/// on.
///
/// Scenario: a hundred doors, one task waiting at each, and no reply to any bell; the courier passes
/// at 0, at 31, once each bell's wait of 30 seconds ran out, and at 90, once each key is due again.
///
/// Expected behavior:
/// - a hundred bells, then none, then a hundred, one at each door;
/// - no pass fails.
#[test]
fn bells_that_run_out_together_at_a_hundred_doors_are_all_tried_again() {
    let world = world("ran-out", 100, 1);

    let first = bells(&world, 0);
    let between = bells(&world, 31);
    let again = bells(&world, 90);

    assert_eq!((first.len(), between.len(), again.len()), (100, 0, 100));
    assert_eq!(doors(&again).len(), 100);
}

/// A pass that comes late, after each hand ran out and its key's next attempt fell due, does both at
/// every door.
///
/// Scenario: forty doors, two tasks waiting at the one key of each, and no reply to any bell; the
/// courier passes at 0, and next at 200.
///
/// Expected behavior:
/// - forty bells each time;
/// - no pass fails.
#[test]
fn a_late_pass_over_forty_doors_with_two_tasks_each_rings_every_one_again() {
    let world = world("late", 40, 2);

    let first = bells(&world, 0);
    let again = bells(&world, 200);

    assert_eq!((first.len(), again.len()), (40, 40));
}

/// Tasks taken at forty doors and never fetched are all taken back a day on, and handed again.
///
/// Scenario: forty doors, one task waiting at each, and each bell answered `taken`; no task is
/// pulled; the courier passes a day and a second on.
///
/// Expected behavior:
/// - forty bells at first, and forty again;
/// - no pass fails.
#[test]
fn tasks_taken_and_never_fetched_at_forty_doors_are_all_handed_again() {
    let world = world("unfetched", 40, 1);

    let first = bells(&world, 0);
    taken(&world, &first);
    let again = bells(&world, 86_401);

    assert_eq!((first.len(), again.len()), (40, 40));
}

/// Tasks taken at forty keys of one door and never fetched are all taken back a day on, and handed
/// again.
///
/// Scenario: one door by prefix, a task waiting at each of forty keys under it, and each bell
/// answered `taken` as it comes; no task is pulled; the courier passes a day and a second on.
///
/// Expected behavior:
/// - forty bells at first, and forty again;
/// - no pass fails.
#[test]
fn tasks_taken_and_never_fetched_at_forty_keys_of_one_door_are_all_handed_again() {
    let mut world = world("unfetched-keys", 1, 0);
    for key in 0..40 {
        sent(&mut world, at(&format!("r0/k{key}")), "work");
    }

    let mut first = 0;
    loop {
        let bells = bells(&world, 0);
        if bells.is_empty() {
            break;
        }
        first += bells.len();
        taken(&world, &bells);
    }
    world.at(86_401);
    let mut again = 0;
    loop {
        let bells = bells(&world, 86_401);
        if bells.is_empty() {
            break;
        }
        again += bells.len();
        taken(&world, &bells);
    }

    assert_eq!((first, again), (40, 40));
}

/// Holds that end together each return what they had in hand, and one that had many tasks in hand
/// returns them all.
///
/// Scenario: a role whose holds end 1000 seconds after their take. In one world forty principals
/// each register and take one task ana sent them; in another one principal takes forty. The courier
/// passes at 1001 until nothing is left.
///
/// Expected behavior:
/// - forty tasks are returned in each world;
/// - no pass fails.
#[test]
fn holds_that_end_together_return_every_task_they_had() {
    for (sessions, each) in [(40_usize, 1_usize), (1, 40)] {
        let mut world = World::new("ended", lines());
        world.act("owner", None, declare_for(Some(1_000))).unwrap();
        world.act("ana", None, register("ana")).unwrap();
        for session in 0..sessions {
            let (who, key) = (format!("run{session}"), format!("r{session}"));
            world.act(&who, None, register(&key)).unwrap();
            for n in 0..each {
                let task = sent(&mut world, at(&key), &format!("work {n}"));
                world.act(&who, Some(at(&key)), take(&task.0)).unwrap();
            }
        }

        world.at(1_001);
        let mut returned = 0;
        loop {
            match world.react() {
                Ok(Pass::Quiet) => break,
                Ok(Pass::Landed { reacted, .. }) => {
                    returned += (reacted.facts.iter())
                        .filter(|fact| matches!(fact, Fact::Task(_)))
                        .count();
                }
                other => panic!("{sessions} sessions of {each}: {other:?}"),
            }
        }
        assert_eq!(returned, sessions * each);
    }
}

/// A pass over two doors alone may need more rounds than a conversation has: what is due is done all
/// the same, one due thing at a time.
///
/// Scenario: a cap of 20 unattended tasks at a seat; a task taken at the first door at 0 and never
/// fetched; from 86,300, 21 tasks at the second door's key, the first with a deadline before its
/// key's next attempt and the last gated; the first bell runs out; the courier passes at 86,401,
/// where the day is over, the deadline has passed, the gated task has room and the key is due.
///
/// Expected behavior:
/// - the old task and the second of the second door are rung;
/// - no pass fails.
#[test]
fn a_pass_over_two_doors_that_needs_more_rounds_than_it_has_lands_row_by_row() {
    let caps = (Standing::defaults().into_iter())
        .filter(|standing| ["unattended", "gated"].contains(&standing.guard.0.as_str()));
    let mut world = World::new("deep", lines().into_iter().chain(caps).collect());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    for door in ["r0", "r1"] {
        let registration = registered(world.act(door, None, register(door)));
        opened(&world, door, &registration);
    }
    let old = sent(&mut world, at("r0/k"), "old");
    let first = bells(&world, 0);
    taken(&world, &first);
    world.at(86_300);
    let mut ending = send(at("r1/k"), "first");
    if let Stated::Send(sending) = &mut ending {
        sending.deadline = Some(Time(86_385));
    }
    world.act("ana", Some(at("ana")), ending).unwrap();
    let next = sent(&mut world, at("r1/k"), "work 0");
    for n in 1..20 {
        sent(&mut world, at("r1/k"), &format!("work {n}"));
    }
    assert_eq!(bells(&world, 86_300).len(), 1);
    assert_eq!(bells(&world, 86_331).len(), 0);

    let rung: BTreeSet<Id> = (bells(&world, 86_401).into_iter())
        .map(|bell| bell.task)
        .collect();

    assert_eq!(rung, BTreeSet::from([old, next]));
}
