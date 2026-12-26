// SPDX-License-Identifier: Apache-2.0
//! What has fallen due, one thing apart from the next (`react::apart`), in the order of §8.2.

use munus_kernel::acts::Stated;
use munus_kernel::react::apart::{Apart, Part, Parts};
use munus_kernel::saying::task;
use munus_kernel::shape::ask::{Answers, Asked, decide, kind};
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest};
use munus_kernel::shape::task::{Task, Waiting};

use crate::saying::acts::sets::{id, set, under};
use crate::saying::acts::{one, send};
use crate::talk::{seat, space};

/// A set whose deadline has come is taken after a task whose deadline has, and before a task that
/// waits to be handed (§8.2, steps 4, 5 and 10).
///
/// Scenario: cy sent `review/space` two copies under a line, their set's deadline at 1,000, and then
/// bo one task that states no deadline. The first copy is taken as a task under no line,
/// whose deadline is then its own, and the task as one whose key a door tries again at 1,000; the
/// three are answered as due at 1,000 in the order opposite to their steps.
///
/// Expected behavior:
/// - the task past its deadline, the set, the task to be handed.
#[test]
fn a_set_past_its_deadline_is_taken_after_the_tasks_past_theirs_and_before_a_hand() {
    let mut world = under(ClosingRule::All, Rest::Cancel);
    let to = Some(seat("agent", "cy"));
    let task = send(&seat("agent", "bo"), Vec::new());
    world.must("cy", to, Stated::Send(task));
    let now = Time(1_000);
    let waiting = |id: &Id, change: fn(&mut Waiting)| match world.task(id).cloned() {
        Some(Task::Waiting(mut waiting)) => {
            change(&mut waiting);
            Task::Waiting(waiting)
        }
        found => panic!("{id:?} does not wait: {found:?}"),
    };
    let ended = waiting(&one(), |found| found.history.set = None);
    let handed = waiting(&id("task-3"), |found| {
        found.history.hands.next = Some(Time(1_000));
    });
    let lined = set(&world, &id("set-1")).expect("set-1");
    let mut known = Answers::default();
    known.put::<kind::RunOut>(now, Vec::new());
    for found in [&ended, &handed] {
        let act = task::envelope(found).source.act.clone();
        known.put::<kind::Entries>(act.clone(), world.under(&act));
    }
    let due = vec![Fact::Task(handed), Fact::Set(lined), Fact::Task(ended)];
    known.put::<kind::Due>(now, due);

    let parts = decide::<Apart>(&space(), now, &known);

    let Ok(Asked::Output(Parts(parts))) = parts else {
        panic!("{parts:?}");
    };
    assert_eq!(
        parts,
        [
            Part::Task(one()),
            Part::Set(id("set-1")),
            Part::Task(id("task-3")),
        ]
    );
}
