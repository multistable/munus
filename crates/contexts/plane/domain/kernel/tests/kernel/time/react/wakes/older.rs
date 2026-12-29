// SPDX-License-Identifier: Apache-2.0
//! The wakes a store kept on their tasks before an address kept what is owed at it (§8.4, rule 7): each is
//! called for still, by its own next attempt or once a door opens, under the fold as any other is, and is
//! kept by its address from the first pass that looks at it and records anything.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::ledger::keys;
use munus_kernel::project::Seen;
use munus_kernel::rules::wakes::counted;
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::machine::Decision;
use munus_kernel::shape::seats::Waking;
use munus_kernel::shape::task::{Granted, Owed, Wake};

use super::kept::{DAY, asks, bo, doorless, opens, says_of_wakes};
use super::{answered, calls, read, to_the_call};
use crate::saying::world::World;
use crate::talk::{principal, seat};

/// Has the wake `task` was sent with kept as a store kept it on its task before an address kept what is
/// owed at it: granted at `at`, and counted then, called `calls` times, and called again at `next`.
pub(super) fn older(world: &mut World, task: &Id, (at, calls, next): (u64, u32, Option<u64>)) {
    (world.state.facts).retain(|_, fact| munus_kernel::rules::wakes::of(fact).is_none());
    world
        .state
        .dues
        .remove(&munus_kernel::rules::wakes::key(&bo()));
    let mut found = world.task(task).cloned().expect("the task");
    for arrival in &mut task::parts_mut(&mut found).1.wakes {
        arrival.wake = Wake::Granted(Granted {
            at: Time(at),
            ends: Time(at + 900),
            owed: Owed {
                to: bo(),
                calls,
                next: next.map(Time),
            },
        });
    }
    if let Some(due) = keys::due(&found) {
        world.state.dues.insert(task.clone(), due);
    }
    for counted in counted(&bo(), Some(&principal("ana"))) {
        let sum = (world.state.measures).entry((counted.measure, counted.group));
        sum.or_default().push((Time(at), counted.amount));
    }
    world.state.facts.insert(task.clone(), Fact::Task(found));
}

/// A wake a store kept on its task with a time to call it again, which came while no door served its
/// address, is called once a door opens there, whatever its task stands at.
///
/// Scenario: ana's task for bo, which bo has taken, keeps a wake granted at 0 and called once, to be
/// called again at 90; no door serves bo, and the courier passes at 90; bo's door opens at 200, and the
/// courier passes (§8.4, rule 7).
///
/// Expected behavior:
/// - nothing is called at 90, and call 2 is recorded at 200.
#[test]
fn a_wake_kept_on_its_task_whose_retry_met_no_door_is_called_once_one_opens() {
    let mut world = doorless();
    let (task, _) = asks(&mut world, 0, "one");
    let taking = Stated::Take(Taking::Task(task.clone()));
    world.must("bo", Some(bo()), taking);
    older(&mut world, &task, (0, 1, Some(90)));

    let before = calls(&mut world, &[90]);
    opens(&mut world, 200);
    let after = calls(&mut world, &[200]);

    assert_eq!((before, after), (vec![None], vec![Some(2)]));
}

/// The fold that a store counted from a wake's own grant holds no call for it back: nobody was woken by
/// that grant.
///
/// Scenario: ana's task for bo keeps a wake granted at 0, which counted then, under a fold of 900 seconds.
/// In one world no door served bo, and none was ever called; bo's door opens at 100. In the other bo's door
/// was called once, and is to be called again at 250. The courier passes at each time (§8.4, rule 7).
///
/// Expected behavior:
/// - call 1 is recorded at 100 in the first, and call 2 at 250 in the second.
#[test]
fn a_wake_kept_on_its_task_waits_for_no_fold_of_its_own_grant() {
    let mut never = doorless();
    let (task, _) = asks(&mut never, 0, "one");
    older(&mut never, &task, (0, 0, None));
    opens(&mut never, 100);
    let first = calls(&mut never, &[100]);
    let mut again = doorless();
    opens(&mut again, 0);
    let (task, _) = asks(&mut again, 0, "one");
    older(&mut again, &task, (0, 1, Some(250)));
    let second = calls(&mut again, &[249, 250]);

    assert_eq!((first, second), (vec![Some(1)], vec![None, Some(2)]));
}

/// A wake a store kept on its task is under the fold as any other is: it is not called inside one, and
/// the `ok` to a call made for it alone starts one.
///
/// Scenario: ana's task for bo, which bo has taken, keeps a wake granted at 0, and bo's door is open. In
/// one world the wake was never called, and bo's card says at 0 that it may not be woken, and at 1000
/// that it may; ana asks for another then, whose call is answered `ok` at once; and bo's door opens
/// again at 1100. In the other the wake was called once, to be called again at 500, and that call is
/// answered `ok` (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - in the first, nothing is called at 0; ana's is called for alone at 1000; and the other is called for
///   at 1900, the fold's end, not at 1100 nor at 1899;
/// - in the second, call 2 is recorded at 500, and what ana asks at 1000 is folded.
#[test]
fn a_wake_kept_on_its_task_is_called_after_a_fold_and_its_ok_starts_one() {
    let begun = |calls: u32, next: Option<u64>| {
        let mut world = doorless();
        opens(&mut world, 0);
        let (task, _) = asks(&mut world, 0, "one");
        let taking = Stated::Take(Taking::Task(task.clone()));
        world.must("bo", Some(bo()), taking);
        older(&mut world, &task, (0, calls, next));
        (world, task)
    };

    let (mut folded, _) = begun(0, None);
    says_of_wakes(&mut folded, 0, Waking::Not);
    let held = calls(&mut folded, &[0]);
    says_of_wakes(&mut folded, 1000, Waking::WhenAsked);
    let (second, _) = asks(&mut folded, 1000, "two");
    let asked = calls(&mut folded, &[1000]);
    let woke = to_the_call(&folded, "bo", &second);
    answered(&mut folded, &woke);
    opens(&mut folded, 1100);
    let made = calls(&mut folded, &[1100, 1899, 1900]);
    let (mut alone, task) = begun(1, Some(500));
    let retried = calls(&mut alone, &[500]);
    let woke = to_the_call(&alone, "bo", &task);
    answered(&mut alone, &woke);
    let (_, came) = asks(&mut alone, 1000, "two");

    assert_eq!((held, asked), (vec![None], vec![Some(1)]));
    assert_eq!(
        made.iter().map(Option::is_some).collect::<Vec<_>>(),
        [false, false, true],
        "{made:?}"
    );
    assert_eq!(retried, [Some(2)]);
    assert_eq!(came, Some(Decision::Folded));
}

/// A wake a store kept on its task is kept by its address from the first pass that looks at it and records
/// anything, so that whatever brings the address brings it.
///
/// Scenario: ana's task for bo, which waits, keeps a wake granted at 0 and never called; bo's door is open,
/// and bo's card says that it may not be woken; the courier passes at 0, and rings bo's bell for the task;
/// the card says at 1000 that it may be woken, and the courier passes (§8.4, rule 7).
///
/// Expected behavior:
/// - nothing is called at 0, and call 1 is recorded at 1000.
#[test]
fn a_wake_kept_on_its_task_is_kept_by_its_address_once_a_pass_records_anything() {
    let mut world = doorless();
    opens(&mut world, 0);
    let (task, _) = asks(&mut world, 0, "one");
    older(&mut world, &task, (0, 0, None));
    says_of_wakes(&mut world, 0, Waking::Not);

    let held = calls(&mut world, &[0]);
    says_of_wakes(&mut world, 1000, Waking::WhenAsked);
    let after = calls(&mut world, &[1000]);

    assert_eq!((held, after), (vec![None], vec![Some(1)]));
}

/// A read of the wakes owed at a seat lists one a store kept on its task only while it stands: not once
/// its task has ended, and not once a day has passed since it was granted.
///
/// Scenario: ana's task for bo keeps a wake granted at 0, and no door serves bo; bo reads the wakes at its
/// seat at 86399 and at 86400; in a second world, ana cancels the task at 10, and bo reads them (§8.4,
/// rule 7; §13, `{wakes}`).
///
/// Expected behavior:
/// - bo reads the task at 86399, and nothing at 86400, nor once the task is canceled.
#[test]
fn a_read_lists_a_wake_kept_on_its_task_while_it_stands_alone() {
    let begun = || {
        let mut world = doorless();
        let (task, _) = asks(&mut world, 0, "one");
        older(&mut world, &task, (0, 0, None));
        (world, task)
    };

    let (mut aged, task) = begun();
    let seen = [DAY - 1, DAY].map(|now| {
        aged.now = Time(now);
        read(&aged)
    });
    let (mut ended, canceled) = begun();
    ended.now = Time(10);
    let ends = Stated::Cancel(Canceling::Task(canceled));
    ended.must("ana", Some(seat("agent", "ana")), ends);

    assert_eq!(seen, [Seen::Wakes(vec![task]), Seen::Wakes(Vec::new())]);
    assert_eq!(read(&ended), Seen::Wakes(Vec::new()));
}
