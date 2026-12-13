// SPDX-License-Identifier: Apache-2.0
//! Many tasks at one seat under its cap of unattended tasks (§6.7; §8.2, steps 7 and 10; §8.4):
//! past the cap a task waits gated, and starts at the courier's pass once the seat has room, so
//! that every task sent there is rung over the passes, in the order of the sends; and a task the
//! pass holds at what is not built, a pool's, holds back none of it.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::project::{Seen, Thing};
use kernel::saying::on::Report;
use kernel::saying::task::Position;
use kernel::seats::door::Replying;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::Id;
use kernel::shape::seats::{Places, Seat};
use munus_machine::{Pass, Standing};

use super::blocked::{opened, sent};
use super::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines};

/// The seat the many tasks are sent to: a key under the runtime's registration.
fn seat() -> Seat {
    at("run/k0")
}

/// The lines of a world whose seats each have a cap of 20 unattended tasks and 100 gated, the
/// machine's defaults, with no share, so that one sender meets the cap itself; and `repeats`.
fn capped() -> Vec<Standing> {
    let caps = (Standing::defaults().into_iter())
        .filter(|standing| ["unattended", "gated"].contains(&standing.guard.0.as_str()));
    lines().into_iter().chain(caps).collect()
}

/// A world under [`capped`] with the role `agent` matched by prefix, ana at `agent/ana`, and the
/// runtime registered at `agent/run` with its door open, one hand at once; the registration.
fn door_world(name: &str) -> (World, Id) {
    declared_world(name, declared())
}

/// The world of [`door_world`], its role `agent` as `declared` declares it.
fn declared_world(name: &str, declared: Stated) -> (World, Id) {
    let mut world = World::new(name, capped());
    world.act("owner", None, declared).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    opened(&world, "runtime", &registration);
    (world, registration)
}

/// `count` tasks ana sends `agent/run/k0`, each its own message, in the order sent.
fn many(world: &mut World, count: usize) -> Vec<Id> {
    (0..count)
        .map(|n| sent(world, seat(), &format!("work {n}")))
        .collect()
}

/// Where the task `id` stands, as ana, its sender, reads it.
fn position(world: &World, id: &Id) -> Position {
    match world.read("ana", at("ana"), Thing::Task(id.clone())) {
        Ok(Seen::Task { position, .. }) => position,
        other => panic!("the task did not read: {other:?}"),
    }
}

/// How many of `tasks` are gated.
fn gated(world: &World, tasks: &[Id]) -> usize {
    (tasks.iter())
        .filter(|id| position(world, id) == Position::Gated)
        .count()
}

/// What the courier's passes over the world came to.
#[derive(Debug, Default)]
struct Passes {
    /// Each task rung, in order.
    rung: Vec<Id>,
    /// How many passes were made.
    made: usize,
    /// How many passes held a fact.
    held: usize,
    /// The last pass, which rang nothing.
    last: Option<Pass>,
    /// The failure, where a pass failed or none rang nothing within the bound.
    failed: Option<String>,
}

/// How many tasks the runtime takes before it completes them, together: a runtime that works in
/// batches, so that most passes find the seat full and read no gated task's place.
const BATCH: usize = 20;

/// What the courier's passes at 0 came to, pass after pass, until one rings nothing with nothing
/// left to complete, or fails, at most `bound`: each bell a pass leaves taken by the door of
/// `registration` at once, and the tasks taken completed by the runtime [`BATCH`] at a time, or
/// whenever a pass rings nothing, each completion freeing its place.
fn rung_and_done(world: &mut World, registration: &Id, bound: usize) -> Passes {
    world.at(0);
    let mut came = Passes::default();
    let mut taken: Vec<(Id, Seat)> = Vec::new();
    for _ in 0..bound {
        let pass = match world.react() {
            Ok(pass) => pass,
            Err(failed) => {
                came.failed = Some(format!("{failed:?}"));
                return came;
            }
        };
        came.made += 1;
        came.held += usize::from(!pass.held().is_empty());
        let bells = pass.bells();
        if bells.is_empty() && taken.is_empty() {
            came.last = Some(pass);
            return came;
        }
        for bell in bells {
            let replying = Replying {
                door: registration.clone(),
                hand: bell.id.clone(),
                task: bell.task.clone(),
                answer: Some(Reply::Taken),
            };
            answered(world.machine.reply(&replying)).unwrap();
            came.rung.push(bell.task.clone());
            taken.push((bell.task, bell.key));
        }
        if taken.len() >= BATCH || pass.bells().is_empty() {
            for (task, key) in taken.drain(..) {
                let done = Stated::Report(Report {
                    task,
                    completion: true,
                });
                world.act("runtime", Some(key), done).unwrap();
            }
        }
    }
    came.failed = Some(format!("no pass rang nothing in {bound} passes"));
    came
}

/// Thirty tasks at one seat under a cap of 20: the 21st and after wait gated, and every one is
/// rung over the passes, in the order sent, each started as a place is freed.
///
/// Scenario: a cap of 20 unattended tasks and 100 gated, no share; the runtime's door open at
/// `agent/run`, one hand at once; ana sends 30 tasks to `agent/run/k0`, each its own message; the
/// courier passes at 0 until a pass rings nothing, the door taking each bell, and the runtime
/// completing the tasks it took twenty at a time (§6.7; §8.2, steps 7 and 10; §8.4, rules 2 and
/// 4).
///
/// Expected behavior:
/// - after the sends, the last 10 of the 30 are gated;
/// - every one of the 30 is rung, once, in the order sent; no pass fails or holds anything, and
///   the last finds nothing due;
/// - none is gated at the end.
#[test]
fn thirty_tasks_at_one_seat_are_all_rung_over_the_passes() {
    let (mut world, registration) = door_world("thirty");
    let tasks = many(&mut world, 30);
    let before: Vec<usize> = [&tasks[..20], &tasks[20..]]
        .map(|some| gated(&world, some))
        .into();

    let came = rung_and_done(&mut world, &registration, 64);

    assert_eq!(before, [0, 10]);
    assert_eq!(came.failed, None);
    assert_eq!(came.rung, tasks);
    assert_eq!((came.held, came.last), (0, Some(Pass::Quiet)));
    assert_eq!(gated(&world, &tasks), 0);
}

/// A hundred tasks at one seat under a cap of 20 and a cap of 100 gated: 80 wait gated, none is
/// refused, and every one is rung over the passes, in the order sent.
///
/// Scenario: as above, with 100 tasks.
///
/// Expected behavior:
/// - after the sends, the last 80 of the 100 are gated;
/// - every one of the 100 is rung, once, in the order sent, no pass failing, and the last finds
///   nothing due;
/// - none is gated at the end.
#[test]
fn a_hundred_tasks_at_one_seat_are_all_rung_over_the_passes() {
    let (mut world, registration) = door_world("hundred");
    let tasks = many(&mut world, 100);
    let before: Vec<usize> = [&tasks[..20], &tasks[20..]]
        .map(|some| gated(&world, some))
        .into();

    let came = rung_and_done(&mut world, &registration, 160);

    assert_eq!(before, [0, 80]);
    assert_eq!(came.failed, None);
    assert_eq!(came.rung, tasks);
    assert_eq!(came.last, Some(Pass::Quiet));
    assert_eq!(gated(&world, &tasks), 0);
}

/// A task the pass holds at what is not built holds back nothing beside it: a task at a seat two
/// live doors serve, a pool, is held at every pass, and the thirty tasks at the other seat are all
/// rung over the same passes.
///
/// Scenario: as in the first test, but each seat of `agent` takes two places, and `relief` also
/// registers `agent/run/k1` and opens its door, so that it and the runtime's door both serve
/// `agent/run/k1`; ana sends a task there first, then the 30 to `agent/run/k0` (§3.2; §8.2, step
/// 10; §8.4, rule 2).
///
/// Expected behavior:
/// - no pass fails, and every pass holds the pool's task, in words that name a pool;
/// - every one of the 30 is rung, once, in the order sent;
/// - the last pass rings nothing, holds the pool's task alone and records nothing; the pool's task
///   still waits at its seat, never rung.
#[test]
fn a_task_held_at_a_pool_holds_back_none_of_the_tasks_rung_beside_it() {
    let mut two = declared();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut two {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    let (mut world, registration) = declared_world("pooled", two);
    let relief = registered(world.act("relief", None, register("run/k1")));
    opened(&world, "relief", &relief);
    let pooled = sent(&mut world, at("run/k1"), "pooled");
    let tasks = many(&mut world, 30);

    let came = rung_and_done(&mut world, &registration, 64);

    assert_eq!(came.failed, None);
    assert_eq!(came.rung, tasks);
    assert_eq!(came.held, came.made);
    let Some(Pass::Held(held)) = came.last else {
        panic!("the last pass: {:?}", came.last);
    };
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].fact, pooled);
    assert!(held[0].words.contains("a pool"), "{held:?}");
    assert_eq!(position(&world, &pooled), Position::Waiting);
}
