// SPDX-License-Identifier: Apache-2.0
//! A door of a prefix over many keys (§3.1; §8.4, rules 3 and 4): an act that moves a task waiting
//! there re-keys what waits under the door in as many rounds whatever the number of keys, and the
//! door keeps what its capacity holds back in its own queue, handing the next from it at each
//! bell, so that a report landing its take the instant the door says `taken`, and a sender's cancel
//! of a task first at its key while the door is busy, are each decided at 16 keys, at 40 and at
//! 200, and every task behind is rung, in the order sent.

use kernel::acts::{Canceling, Stated};
use kernel::saying::on::Report;
use kernel::saying::send::{Addressed, Send};
use kernel::saying::task;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::seats::Seat;
use kernel::shape::task::{Ending, Task};
use munus_machine::Admission;

use super::answered::{door_world, ending, reply};
use super::blocked::sent;
use super::doors::at;
use crate::space::{World, send};

mod ended;

/// One task sent by ana to each of `keys` keys under `agent/run`, in order.
fn one_at_each(world: &mut World, keys: usize) -> Vec<Id> {
    (0..keys)
        .map(|n| sent(world, at(&format!("run/k{n}")), &format!("work {n}")))
        .collect()
}

/// The tasks rung at a door of `at_once` hands at once over `keys` keys, one task at each, pass after
/// pass at the time 0, the runtime reporting each complete the instant its door says `taken`, so
/// that the report lands its take before the plane takes the reply, which comes right after, until
/// a pass rings nothing; and the tasks sent.
fn reported_at_once(keys: usize, at_once: u32) -> (Vec<Id>, Vec<Id>) {
    let (mut world, registration) = door_world(&format!("prefixed-reported-{keys}"), at_once);
    let tasks = one_at_each(&mut world, keys);
    world.at(0);
    let mut rung = Vec::new();
    loop {
        let bells = world.react().unwrap().bells();
        if bells.is_empty() {
            break;
        }
        for bell in bells {
            let done = Stated::Report(Report {
                task: bell.task.clone(),
                completion: true,
            });
            world
                .act("runtime", Some(bell.key.clone()), done)
                .expect("the report is decided");
            reply(&world, &registration, &bell, Reply::Taken);
            rung.push(bell.task);
        }
    }
    (tasks, rung)
}

/// The tasks rung at a door of one hand at once over `keys` keys, one task at each, after the
/// first is rung and ana cancels the second, first at its key and held back by the busy door: the
/// door saying `taken` to each bell, pass after pass at the time 0, until a pass rings nothing; and
/// the tasks sent.
fn canceled_while_busy(keys: usize) -> (Vec<Id>, Vec<Id>) {
    let (mut world, registration) = door_world(&format!("prefixed-canceled-{keys}"), 1);
    let tasks = one_at_each(&mut world, keys);
    world.at(0);
    let mut bells = world.react().unwrap().bells();
    let cancel = Stated::Cancel(Canceling::Task(tasks[1].clone()));
    world
        .act("ana", Some(at("ana")), cancel)
        .expect("the cancel is decided");
    let mut rung = Vec::new();
    while let Some(bell) = bells.pop() {
        reply(&world, &registration, &bell, Reply::Taken);
        rung.push(bell.task);
        bells = world.react().unwrap().bells();
    }
    (tasks, rung)
}

/// At a door over 16 keys, each report landing its take the instant the door says `taken` is
/// decided, and every task is rung, in the order sent.
///
/// Scenario: the runtime's door open at `agent/run`, sixteen hands at once; ana sends one task to
/// each of 16 keys under it; the courier passes at 0 until a pass rings nothing, and for each bell
/// the runtime reports the task complete, then the door says `taken` (§8.4, rules 3 and 4).
///
/// Expected behavior:
/// - every report is decided;
/// - every task is rung, once, in the order sent.
#[test]
fn reports_at_once_at_sixteen_keys_are_each_decided() {
    let (tasks, rung) = reported_at_once(16, 16);

    assert_eq!(rung, tasks);
}

/// The same at 40 keys.
///
/// Scenario: as above, over 40 keys.
///
/// Expected behavior:
/// - every report is decided, and every task rung, in the order sent.
#[test]
fn reports_at_once_at_forty_keys_are_each_decided() {
    let (tasks, rung) = reported_at_once(40, 16);

    assert_eq!(rung, tasks);
}

/// The same at 200 keys, at a door of two hands at once, drained whole: the door hands the next
/// from its own queue at each bell.
///
/// Scenario: as above, over 200 keys, at a door of two hands at once.
///
/// Expected behavior:
/// - every report is decided, and every task rung, in the order sent.
#[test]
fn reports_at_once_at_two_hundred_keys_are_each_decided() {
    let (tasks, rung) = reported_at_once(200, 2);

    assert_eq!(rung, tasks);
}

/// At a busy door over 16 keys, a sender's cancel of a task first at its key is decided, and every
/// task behind is rung, in the order sent.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends one task to each
/// of 16 keys under it; the courier passes at 0 and rings the first; ana cancels the second; then
/// the door says `taken` to each bell, and the courier passes, at 0, until a pass rings nothing
/// (§8.4, rule 4).
///
/// Expected behavior:
/// - the cancel is decided;
/// - every task but the second is rung, once, in the order sent.
#[test]
fn a_cancel_at_a_busy_door_over_sixteen_keys_is_decided() {
    let (tasks, rung) = canceled_while_busy(16);

    assert_eq!(rung, [&tasks[..1], &tasks[2..]].concat());
}

/// The same at 40 keys.
///
/// Scenario: as above, over 40 keys.
///
/// Expected behavior:
/// - the cancel is decided;
/// - every task but the second is rung, once, in the order sent.
#[test]
fn a_cancel_at_a_busy_door_over_forty_keys_is_decided() {
    let (tasks, rung) = canceled_while_busy(40);

    assert_eq!(rung, [&tasks[..1], &tasks[2..]].concat());
}

/// The same at 200 keys, drained whole: the door hands the next from its own queue at each bell.
///
/// Scenario: as above, over 200 keys.
///
/// Expected behavior:
/// - the cancel is decided;
/// - every task but the second is rung, once, in the order sent.
#[test]
fn a_cancel_at_a_busy_door_over_two_hundred_keys_is_decided() {
    let (tasks, rung) = canceled_while_busy(200);

    assert_eq!(rung, [&tasks[..1], &tasks[2..]].concat());
}

/// What a deadline that closes the first task at each of `keys` keys in one pass, while their door
/// is busy, leaves.
struct Expired {
    /// The world after.
    world: World,
    /// The task sent first to each key, which it closes.
    expiring: Vec<Id>,
    /// The task sent second to each key, which it leaves first there.
    behind: Vec<Id>,
    /// How many bells the pass at its time rang.
    at_deadline: usize,
    /// The tasks rung after, the door saying `taken` to each bell, pass after pass at 5, until a
    /// pass rings nothing, or as many passes as the drain was asked.
    rung: Vec<Id>,
    /// What each pass after cost the store, a reply to its last bell with it: the reads at a
    /// head, and the facts read by id.
    after: Vec<(usize, usize)>,
}

/// How far the bells after a deadline are drained.
#[derive(Clone, Copy)]
enum Drained {
    /// Until a pass rings nothing.
    Whole,
    /// For this many passes at most.
    First(usize),
}

/// How many keys one send of ana's names, where no bell of a test hands what it opens: few enough
/// that the first tasks are opened by more sends than the 16 rounds a decision is given, and the
/// second tasks too (24 each, at 200 keys), so that a pass that reads one act's entries a round is
/// found.
const TOGETHER: usize = 10;

/// The tasks that ana's sends of `content` open, with the deadline `deadline` where there is one: one
/// at each of `keys` keys from `agent/run/k1` on, in that order. Each of the first `alone` keys has
/// a send of its own, and those after are named [`TOGETHER`] to a send, the last send naming what
/// is left, a selection (§4.7).
fn opened_at_each(
    world: &mut World,
    (keys, alone): (usize, usize),
    content: &str,
    deadline: Option<Time>,
) -> Vec<Id> {
    let keys: Vec<Seat> = (1..=keys).map(|n| at(&format!("run/k{n}"))).collect();
    let (apart, beside) = keys.split_at(alone.min(keys.len()));
    let mut tasks = Vec::new();
    for (n, named) in (1..).zip(apart.chunks(1).chain(beside.chunks(TOGETHER))) {
        let to = match named {
            [key] => Addressed::Seat(key.clone()),
            many => Addressed::Selection(many.to_vec()),
        };
        let Stated::Send(stated) = send(at("run"), &format!("{content} {n}")) else {
            panic!("a send");
        };
        let sending = Stated::Send(Send {
            to,
            deadline,
            ..stated
        });
        let verdict = match world.act("ana", Some(at("ana")), sending) {
            Ok(Admission::Landed { verdict, .. }) => verdict,
            other => panic!("the send did not land: {other:?}"),
        };
        let opened: Vec<&Task> = verdict.facts.iter().filter_map(task::of).collect();
        let served: Vec<&Seat> = opened.iter().copied().map(task::to).collect();
        assert_eq!(served, named.iter().collect::<Vec<_>>());
        tasks.extend(opened.into_iter().map(task::id).cloned());
    }
    tasks
}

/// What a deadline that closes the first task at each of `keys` keys in one pass, while their door
/// is busy, leaves ([`Expired`]), its bells after drained as `drained` says. A key whose second task
/// the drain hands has a send of its own for each of its tasks, since a take reads every copy of
/// what its task's message said (§4.7), and a bell's cost would count the keys named beside it.
fn expired_at(keys: usize, drained: Drained) -> Expired {
    let (mut world, registration) = door_world(&format!("prefixed-expired-{keys}"), 1);
    let first = sent(&mut world, at("run/k0"), "first");
    let handed = match drained {
        Drained::Whole => keys,
        Drained::First(passes) => passes,
    };
    let expiring = opened_at_each(&mut world, (keys, handed), "work", Some(Time(5)));
    let behind = opened_at_each(&mut world, (keys, handed), "more", None);
    world.at(0);
    let mut bells = world.react().unwrap().bells();
    assert_eq!(
        (bells.iter()).map(|bell| &bell.task).collect::<Vec<_>>(),
        [&first]
    );
    world.at(5);
    let at_deadline = world
        .react()
        .expect("the pass at 5 is decided")
        .bells()
        .len();
    let store = world.machine.store();
    let mut after = Vec::new();
    let mut rung = Vec::new();
    while let Some(bell) = bells.pop() {
        if matches!(drained, Drained::First(passes) if after.len() == passes) {
            break;
        }
        let (reads, _) = (store.reads(), store.facts_read());
        reply(&world, &registration, &bell, Reply::Taken);
        if bell.task != first {
            rung.push(bell.task);
        }
        bells = world.react().unwrap().bells();
        after.push((store.reads() - reads, store.facts_read().len()));
    }
    Expired {
        world,
        expiring,
        behind,
        at_deadline,
        rung,
        after,
    }
}

/// How each task sent first to a key in `expired` ended, where it has.
fn endings(expired: &Expired) -> Vec<Option<Ending>> {
    (expired.expiring.iter())
        .map(|id| ending(&expired.world, id))
        .collect()
}

/// A deadline that closes the first task at each of 4 keys in one pass, while their door is busy,
/// takes each out of the door's queue in that pass: every task behind is rung, in the order sent.
///
/// Scenario: the runtime's door open at `agent/run`, one hand at once; ana sends a task to
/// `agent/run/k0`, then one to each of 4 more keys under it, each with a deadline of 5, then a
/// second to each of those, with none; the courier passes at 0 and rings the first, so that the
/// door is busy and each of the 4 waits first at its key, queued; it passes again at 5; then the
/// door says `taken` to each bell, and the courier passes, at 5, until a pass rings nothing (§8.2,
/// steps 4 and 10; §8.4, rule 4).
///
/// Expected behavior:
/// - the pass at 5 is decided, and rings nothing;
/// - each of the 4 ends as expired;
/// - each second task is rung, once, in the order sent.
#[test]
fn a_deadline_that_closes_the_first_task_at_four_keys_leaves_the_door_draining() {
    let expired = expired_at(4, Drained::Whole);

    assert_eq!(expired.at_deadline, 0);
    assert_eq!(endings(&expired), [Some(Ending::Expired); 4]);
    assert_eq!(expired.rung, expired.behind);
}

/// The same at 40 keys, in one pass: the doors that serve the seats it closed tasks at are found
/// together, so that the pass is decided whatever the number of keys.
///
/// Scenario: as above, over 40 keys.
///
/// Expected behavior:
/// - the pass at 5 is decided, and rings nothing;
/// - each of the 40 ends as expired;
/// - each second task is rung, once, in the order sent.
#[test]
fn a_deadline_that_closes_the_first_task_at_forty_keys_is_one_pass() {
    let expired = expired_at(40, Drained::Whole);

    assert_eq!(expired.at_deadline, 0);
    assert_eq!(endings(&expired), [Some(Ending::Expired); 40]);
    assert_eq!(expired.rung, expired.behind);
}

/// The same at 200 keys; and the pass at the deadline takes each task it closes out of the door's
/// queue, so that each of the first passes after costs the store as much as at 4 keys. The whole
/// drain, in order, is held at 40 keys, above.
///
/// Scenario: as above, over 200 keys, ana sending to the first four of them as above, and to the 196
/// after them ten to a send and six to the last, a selection (§4.7), so that each key has its two
/// tasks; the door saying `taken` to the bells of the first four passes after the deadline alone,
/// which hand the second tasks of those four keys; and over 4 keys, the same.
///
/// Expected behavior:
/// - the pass at 5 is decided, and rings nothing;
/// - each of the 200 ends as expired;
/// - the second tasks of the first three keys are rung, once, in the order sent;
/// - each of the four passes after costs as many reads at a head, and of a fact by its id, as at
///   4 keys.
#[test]
fn a_deadline_that_closes_the_first_task_at_two_hundred_keys_leaves_the_door_draining() {
    let expired = expired_at(200, Drained::First(4));
    let few = expired_at(4, Drained::First(4));

    assert_eq!(expired.at_deadline, 0);
    assert_eq!(endings(&expired), [Some(Ending::Expired); 200]);
    assert_eq!(expired.rung, expired.behind[..3]);
    assert_eq!(expired.after.len(), 4);
    assert_eq!(expired.after, few.after);
}
