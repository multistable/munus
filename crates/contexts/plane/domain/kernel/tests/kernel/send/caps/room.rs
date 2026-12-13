// SPDX-License-Identifier: Apache-2.0
//! When a task gated at a cap falls due (§6.7; §8.2, step 7): never at a pass while its address and
//! its principal's share have no room for it, so that the courier reads it only once a step brings
//! room where there was none, the step that frees a place waking it.

use munus_kernel::acts::rule::{Limited, Rule};
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::ledger::state;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::rules::{Bound, Line};

use super::{caps, half, positions, to, world};
use crate::saying::acts::{AGENTS, by};
use crate::saying::world::World;
use crate::talk::name;

/// How many tasks gated at a cap fall due at the world's time: those the courier's pass then reads.
fn gated_due(world: &World) -> usize {
    state::due(&world.state, world.now)
        .iter()
        .filter(
            |fact| matches!(fact, Fact::Task(found) if task::position(found) == Position::Gated),
        )
        .count()
}

/// bo takes `task-<n>` and completes it, freeing its place at `agent/bo`.
fn done(world: &mut World, n: usize) {
    let id = Id(format!("task-{n}"));
    by(world, "bo", Stated::Take(Taking::Task(id.clone())))
        .expect("a take that fits")
        .expect("bo's take");
    by(
        world,
        "bo",
        Stated::Report(Report {
            task: id,
            completion: true,
        }),
    )
    .expect("a report that fits")
    .expect("bo's completion");
}

/// How many of `task-1` to `task-<n>` stand at `position`.
fn at(world: &World, n: usize, position: Position) -> usize {
    (positions(world, n).into_iter())
        .filter(|was| *was == Some(position))
        .count()
}

/// Eighty tasks gated at a full seat are read once, by the pass after a step frees a place there,
/// and by no pass before or after it.
///
/// Scenario: the cap of unattended tasks at 20 and of gated tasks at 100, with no share; ana sends
/// bo 100 tasks, each its own message; the courier passes at 0, 10 and 20; bo takes `task-1` and
/// completes it; the courier passes at 20, and again at 30 (§6.7; §8.2, step 7).
///
/// Expected behavior:
/// - the first 20 wait and the other 80 are gated, none of them due at any of the first three
///   passes, which start nothing;
/// - once bo completes `task-1`, the 80 are due, each once;
/// - the pass after it starts `task-21` alone, the seat full again, and leaves the other 79 gated
///   and none of them due, at it or at the pass after it.
#[test]
fn eighty_gated_tasks_are_read_once_when_a_place_frees_and_at_no_other_pass() {
    let mut world = world(caps(20, Some(100), None));
    for n in 1..=100 {
        by(&mut world, "ana", to("bo", &format!("work {n}")))
            .expect("a send that fits")
            .expect("ana's send");
    }

    let mut before = Vec::new();
    for now in [0, 10, 20] {
        world.now = Time(now);
        before.push(gated_due(&world));
        world.react().expect("a pass");
    }
    let opened = (
        at(&world, 100, Position::Waiting),
        at(&world, 100, Position::Gated),
    );
    done(&mut world, 1);
    let woken = gated_due(&world);
    world.react().expect("the pass after the place freed");
    let after = gated_due(&world);
    world.now = Time(30);
    let later = gated_due(&world);

    assert_eq!(before, [0, 0, 0]);
    assert_eq!(opened, (20, 80));
    assert_eq!(woken, 80);
    assert_eq!(
        positions(&world, 21)[19..],
        [Some(Position::Waiting), Some(Position::Waiting)]
    );
    assert_eq!(at(&world, 100, Position::Gated), 79);
    assert_eq!((after, later), (0, 0));
}

/// A place freed where its seat had room, and its principal's share too, wakes nothing; one freed
/// at a share that had none wakes what is gated at the seat, and the pass after it starts the task
/// of that share's principal.
///
/// Scenario: the cap of unattended tasks at 4 and of gated tasks at 4, each principal's share one
/// half; ana sends bo `a`, `b` and `c`, and cy sends bo `d`; bo takes and completes cy's `d`, then
/// ana's `a`; the courier passes (§6.7: "share … of each cap"; §8.2, step 7).
///
/// Expected behavior:
/// - `a`, `b` and `d` wait and `c`, past ana's share, is gated, not due;
/// - `d`'s completion, at a seat with room and within cy's share, wakes nothing;
/// - `a`'s completion, at ana's full share, makes `c` due, and the pass starts it.
#[test]
fn a_place_freed_where_there_was_room_wakes_nothing_and_one_at_a_full_share_wakes_its_principal() {
    let mut world = world(caps(4, Some(4), half()));
    for (who, content) in [("ana", "a"), ("ana", "b"), ("ana", "c"), ("cy", "d")] {
        by(&mut world, who, to("bo", content))
            .expect("a send that fits")
            .expect("the send");
    }

    let opened = positions(&world, 4);
    let sent = gated_due(&world);
    done(&mut world, 4);
    let after_cy = gated_due(&world);
    done(&mut world, 1);
    let after_ana = gated_due(&world);
    world.react().expect("a pass");

    assert_eq!(
        opened,
        [
            Some(Position::Waiting),
            Some(Position::Waiting),
            Some(Position::Gated),
            Some(Position::Waiting)
        ]
    );
    assert_eq!((sent, after_cy, after_ana), (0, 0, 1));
    assert_eq!(positions(&world, 3)[2], Some(Position::Waiting));
}

/// The owner's limit that sets the cap of unattended tasks to `unattended` and of gated tasks to 4.
fn limit(world: &mut World, unattended: u32) {
    let lines = [("unattended", unattended), ("gated", 4)]
        .map(|(named, count)| Limited::Line {
            name: name(named),
            line: Line {
                bound: Bound::Count(count),
            },
        })
        .into();
    world
        .act("owner", None, Stated::Rule(Rule::Limit { lines }))
        .expect("a limit that fits")
        .expect("the owner's limit");
}

/// A limit that raises a cap wakes every task gated in the space, and the pass after it starts what
/// the raised cap has room for.
///
/// Scenario: the owner sets the cap of unattended tasks to 2 and of gated tasks to 4, as the kit
/// does; ana sends bo `a`, `b` and `c`; the courier passes; the owner sets the cap of unattended
/// tasks to 3; the courier passes (§6.7; §8.2, step 7).
///
/// Expected behavior:
/// - `c` is gated, and not due at the pass;
/// - the raised cap makes it due, and the pass after it starts it.
#[test]
fn a_limit_that_raises_a_cap_wakes_what_is_gated_and_the_pass_starts_it() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    limit(&mut world, 2);
    for content in ["a", "b", "c"] {
        by(&mut world, "ana", to("bo", content))
            .expect("a send that fits")
            .expect("ana's send");
    }
    world.react().expect("a pass");

    let gated = (positions(&world, 3)[2], gated_due(&world));
    limit(&mut world, 3);
    let raised = gated_due(&world);
    world.react().expect("the pass after the limit");

    assert_eq!(gated, (Some(Position::Gated), 0));
    assert_eq!(raised, 1);
    assert_eq!(positions(&world, 3)[2], Some(Position::Waiting));
}
