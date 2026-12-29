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
use munus_kernel::shape::seats::{Seat, Waking};
use munus_kernel::shape::task::{Granted, Owed, Wake};

use super::joined::both;
use super::kept::{DAY, asks, bo, doorless, opens, says_of_wakes};
use super::{answered, calls, read, to_the_call};
use crate::saying::acts::one;
use crate::saying::world::World;
use crate::talk::{principal, seat};

/// Has the wake `task` was sent with kept as a store kept it on its task before an address kept what is
/// owed at it: granted at `at`, and counted then, called `calls` times, and called again at `next`.
pub(super) fn older(world: &mut World, task: &Id, wake: (u64, u32, Option<u64>)) {
    each_older(world, task, &[(bo(), "ana", wake)]);
}

/// A wake kept on its task: the seat it is owed at, who asked for it, and when it was granted, how often
/// called and when it is called again.
type Owing<'a> = (Seat, &'a str, (u64, u32, Option<u64>));

/// Has the wakes that each arrival of `task` owed, in the order they came, kept as [`older`] has one: each at
/// the seat it says, asked by the principal it says.
fn each_older(world: &mut World, task: &Id, wakes: &[Owing<'_>]) {
    (world.state.facts).retain(|_, fact| munus_kernel::rules::wakes::of(fact).is_none());
    let mut found = world.task(task).cloned().expect("the task");
    let arrivals = &mut task::parts_mut(&mut found).1.wakes;
    assert_eq!(arrivals.len(), wakes.len());
    for (arrival, (to, by, (at, calls, next))) in arrivals.iter_mut().zip(wakes) {
        (world.state.dues).remove(&munus_kernel::rules::wakes::key(to));
        arrival.wake = Wake::Granted(Granted {
            at: Time(*at),
            ends: Time(at + 900),
            owed: Owed {
                to: to.clone(),
                calls: *calls,
                next: next.map(Time),
            },
        });
        for counted in counted(to, Some(&principal(by))) {
            let sum = (world.state.measures).entry((counted.measure, counted.group));
            sum.or_default().push((Time(*at), counted.amount));
        }
    }
    if let Some(due) = keys::due(&found) {
        world.state.dues.insert(task.clone(), due);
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

/// A task on which a store kept two wakes, at two seats, is looked at again for each at its own time: a pass
/// that puts one off leaves the other its retry.
///
/// Scenario: bo took and fetched ana's task, and said on it to ana, each asking for a wake, and a door serves
/// each seat. The task keeps both: its send's at bo, granted at 0 and called once, to be called again at 90;
/// and the message's at ana, granted at 0 and called three times, to be called again at 510. bo's card says
/// at 80 that it may not be woken; the courier passes at 300, at 509 and at 510 (§8.4, rule 7).
///
/// Expected behavior:
/// - nothing is called at 300 nor at 509, and call 4 is recorded at 510.
#[test]
fn a_wake_put_off_on_its_task_leaves_the_task_s_other_wake_its_retry() {
    let mut world = both(&["ana", "bo"]);
    world.pull("bo", &bo(), "a turn", &[&one()]);
    let ana = seat("agent", "ana");
    let wakes = [
        (bo(), "ana", (0, 1, Some(90))),
        (ana, "bo", (0, 3, Some(510))),
    ];
    each_older(&mut world, &one(), &wakes);
    says_of_wakes(&mut world, 80, Waking::Not);

    let made = calls(&mut world, &[300, 509, 510]);

    assert_eq!(made, [None, None, Some(4)]);
}

/// A task on which a store kept two wakes, both put off in one pass, is looked at again at the sooner of
/// their times.
///
/// Scenario: as above, but the message's wake was never called; a wake counted at ana at 1000, so a fold of
/// 900 seconds runs there; and the courier passes at 1100, at 1899 and at 1900 (§8.4, rule 7).
///
/// Expected behavior:
/// - nothing is called before the fold's end, and call 1 is recorded at 1900.
#[test]
fn two_wakes_of_one_task_put_off_in_one_pass_are_looked_at_at_the_sooner_time() {
    let mut world = both(&["ana", "bo"]);
    world.pull("bo", &bo(), "a turn", &[&one()]);
    let ana = seat("agent", "ana");
    let wakes = [
        (bo(), "ana", (0, 1, Some(90))),
        (ana.clone(), "bo", (0, 0, None)),
    ];
    each_older(&mut world, &one(), &wakes);
    for counted in counted(&ana, Some(&principal("bo"))) {
        let sum = (world.state.measures).entry((counted.measure, counted.group));
        sum.or_default().push((Time(1000), counted.amount));
    }
    says_of_wakes(&mut world, 80, Waking::Not);

    let made = calls(&mut world, &[1100, 1899, 1900]);

    assert_eq!(made, [None, None, Some(1)]);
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
