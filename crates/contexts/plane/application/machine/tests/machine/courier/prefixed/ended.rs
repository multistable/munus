// SPDX-License-Identifier: Apache-2.0
//! A registration of a prefix that ends with much at its keys (§3.3, rule 5; §8.4): the release
//! lands whatever the number of keys it covers, each task in hand under it waits again at its own,
//! and what waits there is handed at the door that serves the keys next, or beside it already.

use kernel::acts::rule::Rule;
use kernel::acts::{Releasing, Stated};
use kernel::project::{Seen, Thing};
use kernel::saying::task::{self, Position};
use kernel::seats::end::Release;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::seats::Places;
use munus_machine::{Admission, Pass};

use super::super::answered::{door_world, reply};
use super::super::blocked::{opened, sent};
use super::super::doors::{at, declared, register, registered};
use crate::space::{World, lines};

/// How many keys the registration covers with a task at each: more than the rounds a decision is
/// given.
const KEYS: usize = 40;

/// How many hands the runtime's door takes at once, and so how many tasks it has in hand.
const IN_HAND: usize = 20;

/// Ana's task to each of [`KEYS`] keys under `agent/run`, in the order sent.
fn one_at_each_key(world: &mut World) -> Vec<Id> {
    (0..KEYS)
        .map(|n| sent(world, at(&format!("run/k{n}")), &format!("work {n}")))
        .collect()
}

/// Releases `registration`, the runtime's, which lands.
fn released(world: &mut World, registration: &Id) {
    let release = Stated::Release(Releasing::Hold(Release {
        hold: registration.clone(),
    }));
    let came = world.act("runtime", Some(at("run")), release);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
}

/// The tasks rung at `who`'s door on `registration`, which says `taken` to each bell, pass after
/// pass at 0, until a pass rings nothing.
fn rung_and_taken(world: &World, registration: &Id) -> Vec<Id> {
    let mut rung = Vec::new();
    loop {
        let bells = world.react().unwrap().bells();
        if bells.is_empty() {
            return rung;
        }
        for bell in bells {
            reply(world, registration, &bell, Reply::Taken);
            rung.push(bell.task);
        }
    }
}

/// The position of each of `tasks`, as ana, who sent them, reads it.
fn positions(world: &World, tasks: &[Id]) -> Vec<Position> {
    (tasks.iter())
        .map(
            |id| match world.read("ana", at("ana"), Thing::Task(id.clone())) {
                Ok(Seen::Task { task, .. }) => task::position(&task),
                other => panic!("the task did not read: {other:?}"),
            },
        )
        .collect()
}

/// How many of `positions` are in hand.
fn in_hand(positions: &[Position]) -> usize {
    (positions.iter())
        .filter(|position| **position == Position::Taken)
        .count()
}

/// A registration of a prefix ends at its release however many keys it covers: each task in hand
/// under it waits again beside those that waited, and the next registration's door is rung them all.
///
/// Scenario: the runtime's door open at `agent/run`, 20 hands at once; ana sends one task to each of
/// 40 keys under it; the courier passes once, and the door says `taken` to each of its 20 bells; the
/// runtime releases its registration; then `relief` registers `agent/run` and opens a door there,
/// which says `taken` to each bell (§3.3, rule 5; §4.4; §8.4).
///
/// Expected behavior:
/// - before the release, 20 tasks are in hand and 20 wait;
/// - the release lands, and all 40 wait;
/// - `relief`'s door is rung each of the 40 once.
#[test]
fn a_release_of_a_prefix_lands_however_many_keys_it_covers() {
    let (mut world, registration) = door_world("ended-many", u32::try_from(IN_HAND).unwrap());
    let tasks = one_at_each_key(&mut world);
    for bell in world.react().unwrap().bells() {
        reply(&world, &registration, &bell, Reply::Taken);
    }

    let before = positions(&world, &tasks);
    released(&mut world, &registration);
    let after = positions(&world, &tasks);
    let relief = registered(world.act("relief", None, register("run")));
    opened(&world, "relief", &relief);
    let mut rung = rung_and_taken(&world, &relief);

    assert_eq!((before.len(), in_hand(&before)), (KEYS, IN_HAND));
    assert_eq!(after, [Position::Waiting; KEYS]);
    rung.sort();
    let mut sent = tasks;
    sent.sort();
    assert_eq!(rung, sent);
}

/// What waits at a pool is handed at the one door left there, once the other's registration of the
/// prefix is released, however many keys it covers.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime and `relief` each
/// register `agent/run` and open a door, a pool; ana sends one task to each of 40 keys under it, and
/// the courier passes, ringing none; the runtime releases its registration, and the courier passes,
/// `relief`'s door saying `taken` to each bell (§3.4; §8.4, rule 2).
///
/// Expected behavior:
/// - no door is rung while the two serve the keys;
/// - the release lands, and `relief`'s door is rung each of the 40 once.
#[test]
fn what_waits_at_a_pool_is_handed_at_the_door_left_once_the_other_is_released() {
    let mut pooled = declared();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut pooled {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    let mut world = World::new("ended-pool", lines());
    world.act("owner", None, pooled).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let [runtime, relief] = ["runtime", "relief"].map(|who| {
        let registration = registered(world.act(who, None, register("run")));
        opened(&world, who, &registration);
        registration
    });
    let mut tasks = one_at_each_key(&mut world);

    let at_the_pool = world.react().unwrap().bells();
    released(&mut world, &runtime);
    let mut rung = rung_and_taken(&world, &relief);

    assert_eq!(at_the_pool, []);
    rung.sort();
    tasks.sort();
    assert_eq!(rung, tasks);
}

/// A registration of a prefix whose term runs out ends at the courier's pass, however many keys it
/// covers, and each task in hand under it waits again beside those that waited.
///
/// Scenario: the role `agent` matched by prefix, with a term of 100; the runtime registers
/// `agent/run` at 0 and opens its door, one hand at once; ana, who registered at 50, sends one task
/// to each of 40 keys under it then; the courier passes, and the door says `taken` to its bell;
/// the courier passes at 100 (§3.3, rule 5; §8.2, step 1).
///
/// Expected behavior:
/// - one task is in hand before the pass at 100;
/// - that pass lands and holds nothing, and all 40 tasks wait after it.
#[test]
fn a_prefix_whose_term_runs_out_ends_however_many_keys_it_covers() {
    let mut termed = declared();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut termed {
        declaration.term = Some(Time(100));
    }
    let mut world = World::new("ended-term", lines());
    world.act("owner", None, termed).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    opened(&world, "runtime", &registration);
    world.at(50);
    world.act("ana", None, register("ana")).unwrap();
    let tasks = one_at_each_key(&mut world);
    for bell in world.react().unwrap().bells() {
        reply(&world, &registration, &bell, Reply::Taken);
    }

    let before = positions(&world, &tasks);
    world.at(100);
    let came = world.react();

    assert_eq!(in_hand(&before), 1);
    assert!(
        matches!(&came, Ok(pass @ Pass::Landed { .. }) if pass.held().is_empty()),
        "{came:?}"
    );
    assert_eq!(positions(&world, &tasks), [Position::Waiting; KEYS]);
}
