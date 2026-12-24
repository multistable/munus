// SPDX-License-Identifier: Apache-2.0
//! The wakes the courier calls (§8.2, step 11; §8.4, rules 7 and 9): a wake granted is recorded
//! before its call, called at the first pass that finds a door at its address, however late, and
//! called again on the door's schedule until a door answers `ok` or its fold, counted from the
//! grant, ends, whatever becomes of its task; a door's `ok` ends it; the wakes a seat's party
//! reads; and, over many sends, no two wakes granted within one fold at one address.

use std::collections::BTreeMap;

use munus_kernel::acts::{Canceling, Stated};
use munus_kernel::doors::open::Open;
use munus_kernel::doors::woke::Woken;
use munus_kernel::ledger::keys::{self, With};
use munus_kernel::project::{Seen, Thing};
use munus_kernel::seats::door::{self, Opening, Woke};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, Asked, Replied, decide};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::hand::Carries;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Name, Time};
use munus_kernel::shape::machine::{Decision, Reaction};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::{Region, Waking};
use munus_kernel::shape::task::{Owed, Task, Wake};

use crate::saying::acts::one;
use crate::saying::world::World;
use crate::send::wakes::{asking, first_wake, registration, woken};
use crate::talk::{made, seat};

mod joined;

/// The world of `woken` where bo's registration has a door that waits 30 seconds, in which ana
/// asked bo for a wake at 0, under a fold of `fold` seconds.
fn called(fold: u64) -> World {
    let mut world = woken(Waking::WhenAsked, 12, fold);
    let door = registration(&world, "bo");
    world.doors.push(door);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        munus_kernel::acts::Stated::Send(asking()),
    );
    world
}

/// The wake each pass at `times` records, as the call's number it states; none for a pass that
/// records none.
fn calls(world: &mut World, times: &[u64]) -> Vec<Option<i64>> {
    times
        .iter()
        .map(|now| {
            world.now = Time(*now);
            let reacted = world.react().expect("a pass");
            let woke: Vec<i64> = (reacted.due.iter())
                .filter(|entry| entry.act == Act::Reaction(Reaction::Wake))
                .filter_map(|entry| match entry.declared.said.as_slice() {
                    [Said::Seat(_), Said::Number(n)] => Some(*n),
                    _ => None,
                })
                .collect();
            assert!(woke.len() <= 1, "{woke:?}");
            woke.first().copied()
        })
        .collect()
}

/// What the wake owed to `task-1` stands at.
fn owed(world: &World) -> Option<Owed> {
    match first_wake(world) {
        Some(Wake::Granted(granted)) => Some(granted.owed),
        Some(Wake::Ended) => None,
        other => panic!("no wake granted: {other:?}"),
    }
}

/// The wakes bo's party reads at bo's seat at the world's time.
fn read(world: &World) -> Seen {
    let bo = seat("agent", "bo");
    world.seen("bo", &bo, Thing::Wakes(bo.clone()))
}

/// What the decider of a door's `ok` decides of `woke` at the world's time, folded into it.
fn answered(world: &mut World, woke: &Woke) -> Replied {
    let mut known = Answers::default();
    let mut handed = BTreeMap::new();
    for _ in 0..8 {
        match decide::<Woken>(woke, world.now, &known).expect("answers that fit") {
            Asked::Output(replied) => {
                let state = std::mem::take(&mut world.state);
                world.state = munus_kernel::ledger::replied(state, &replied);
                return replied;
            }
            Asked::NotBuilt(what) => panic!("not built: {what:?}"),
            Asked::Missed(missed) => panic!("missed: {missed:?}"),
            Asked::Questions(questions) => {
                for question in &questions {
                    world.answer(question, &mut handed, &mut known);
                }
            }
        }
    }
    panic!("no output in 8 rounds")
}

/// A wake granted is recorded, then called, at the first pass; one with no answer is called again
/// once the door's wait has run out and the schedule's wait after it, a minute doubling, until the
/// fold counted from the grant ends; then it is owed no more, and nothing is recorded.
///
/// Scenario: ana asked bo for a wake at 0, under a fold of 900 seconds, and bo's door waits 30
/// seconds; the courier passes at 0, 89, 90, 240, 510 and 1020, and no door answers (§8.4, rules 7
/// and 9).
///
/// Expected behavior:
/// - the plane's `wake` is recorded at 0, stating bo and call 1, then calls 2 at 90 and 3 at 240,
///   none at 89; at 510 call 4, its next past the fold's end at 900;
/// - at 1020 nothing is recorded, and the wake is owed no more.
#[test]
fn an_unanswered_wake_is_called_again_on_the_door_s_schedule_until_its_fold_ends() {
    let mut world = called(900);

    let made = calls(&mut world, &[0, 89, 90, 240, 510]);
    let next = owed(&world).and_then(|owed| owed.next);
    let ended = calls(&mut world, &[1020]);

    assert_eq!(made, [Some(1), None, Some(2), Some(3), Some(4)]);
    assert_eq!(next, Some(Time(1020)));
    assert_eq!(ended, [None]);
    assert_eq!(owed(&world), None);
}

/// A wake granted is called at least once, however late the courier comes, and then, its fold
/// over, no more.
///
/// Scenario: ana asked bo for a wake at 0, under a fold of 900 seconds; the courier first passes at
/// 5000, then at 5090 (§8.4, rule 7: "called at least once, however late the courier is").
///
/// Expected behavior:
/// - at 5000 call 1 is recorded; at 5090, when it would be called again, nothing, and it is owed
///   no more.
#[test]
fn a_granted_wake_is_called_once_though_the_courier_comes_after_its_fold() {
    let mut world = called(900);

    let made = calls(&mut world, &[5000, 5090]);

    assert_eq!(made, [Some(1), None]);
    assert_eq!(owed(&world), None);
}

/// A door's `ok` ends the wake: the plane records its `wake` stating `ok` on the task, and the wake
/// is called no more; an `ok` to a task owed no wake decides nothing.
///
/// Scenario: ana asked bo for a wake at 0; the courier calls it at 0; bo's door answers `ok` at 10;
/// the courier passes at 90; the door answers `ok` again at 100 (§8.4, rule 7).
///
/// Expected behavior:
/// - the first `ok` records one entry, the plane's `wake` stating `ok`, naming `task-1`, and the
///   wake is ended: granted, and owed no more;
/// - the pass at 90 calls nothing; the second `ok` decides nothing.
#[test]
fn a_wake_answered_ok_is_not_called_again() {
    let mut world = called(900);
    calls(&mut world, &[0]);
    let woke = Woke {
        door: registration(&world, "bo"),
        of: one(),
    };

    world.now = Time(10);
    let first = answered(&mut world, &woke);
    let after = calls(&mut world, &[90]);
    world.now = Time(100);
    let again = answered(&mut world, &woke);

    let said: Vec<(Vec<Said>, Vec<Id>)> = (first.entries.iter())
        .map(|entry| {
            let named = entry.effects.iter().map(|effect| effect.fact.clone());
            (entry.declared.said.clone(), named.collect())
        })
        .collect();
    assert_eq!(
        said,
        [(vec![Said::Name(Name("ok".to_owned()))], vec![one()])]
    );
    assert_eq!(first_wake(&world), Some(Wake::Ended));
    assert_eq!(after, [None]);
    assert_eq!(again, Replied::default());
}

/// A send retried after its wake has ended is answered as it was the first time: its receipt
/// whole, its wake granted, and nothing changes.
///
/// Scenario: ana asks bo for a wake at 0 under `s1`, under a fold of 900 seconds, and bo's door
/// waits 30 seconds; the courier calls it at 0, and bo's door answers `ok` at 10, which ends it; at
/// 20 ana sends `s1` again (§8.1, step 2; §8.4, rule 7).
///
/// Expected behavior:
/// - the first receipt says the wake granted, and the wake `task-1` keeps is ended after the `ok`;
/// - the retry's receipt is the first's, whole, its wake granted, and the state is as it was.
#[test]
fn a_send_retried_after_its_wake_ended_is_answered_as_the_first_time() {
    let mut world = woken(Waking::WhenAsked, 12, 900);
    let door = registration(&world, "bo");
    world.doors.push(door.clone());
    let sent = made(
        "ana",
        Some(seat("agent", "ana")),
        "s1",
        Stated::Send(asking()),
    );
    let receipt = |world: &mut World| match world.decided(&sent) {
        Ok(Ok(verdict)) => verdict.receipt,
        other => panic!("s1 came to {other:?}"),
    };

    let first = receipt(&mut world);
    calls(&mut world, &[0]);
    world.now = Time(10);
    answered(&mut world, &Woke { door, of: one() });
    let ended = first_wake(&world);
    let before = world.state.clone();
    world.now = Time(20);
    let again = receipt(&mut world);

    assert_eq!(
        first.as_ref().and_then(|receipt| receipt.wake),
        Some(Decision::Granted)
    );
    assert_eq!(ended, Some(Wake::Ended));
    assert_eq!(again, first);
    assert_eq!(
        again.and_then(|receipt| receipt.wake),
        Some(Decision::Granted)
    );
    assert_eq!(world.state, before);
}

/// A wake owed at an address no door serves waits for one: the pass calls nothing, and keeps it
/// owed with no call made.
///
/// Scenario: ana asked bo for a wake at 0, and bo's registration has no door; the courier passes
/// at 0 and at 2000 (§8.4, rules 2 and 7).
///
/// Expected behavior:
/// - neither pass records a wake, and the wake is still owed, never called and with no next call.
#[test]
fn a_wake_at_an_address_no_door_serves_waits_for_one() {
    let mut world = called(900);
    world.doors.clear();

    let made = calls(&mut world, &[0, 2000]);

    assert_eq!(made, [None, None]);
    let waits = Owed {
        to: seat("agent", "bo"),
        calls: 0,
        next: None,
    };
    assert_eq!(owed(&world), Some(waits));
}

/// A wake owed to a task canceled before the courier's first pass falls due on its own time: it is
/// called all the same, again on the door's schedule within its fold, and read as owed until then.
///
/// Scenario: ana asked bo for a wake at 0, under a fold of 900 seconds, and bo's door waits 30
/// seconds; ana cancels the task at 0; the courier passes at 0, 89, 90, 240 and 510, bo reads the
/// wakes at its seat, and the courier passes at 1020 (§8.4, rule 7: "called at least once, however
/// late the courier is").
///
/// Expected behavior:
/// - calls 1 at 0, 2 at 90, 3 at 240 and 4 at 510 are recorded on the closed task, none at 89;
/// - bo reads `task-1` as owed; at 1020 nothing is recorded, it is owed no more, and bo reads no
///   wake owed.
#[test]
fn a_wake_owed_to_a_task_closed_before_its_first_call_is_called_in_its_fold() {
    let mut world = called(900);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        munus_kernel::acts::Stated::Cancel(Canceling::Task(one())),
    );

    let made = calls(&mut world, &[0, 89, 90, 240, 510]);
    let owed_then = read(&world);
    let ended = calls(&mut world, &[1020]);

    assert!(matches!(world.task(&one()), Some(Task::Closed(_))));
    assert_eq!(made, [Some(1), None, Some(2), Some(3), Some(4)]);
    assert_eq!(owed_then, Seen::Wakes(vec![one()]));
    assert_eq!(ended, [None]);
    assert_eq!(owed(&world), None);
    assert_eq!(read(&world), Seen::Wakes(Vec::new()));
}

/// A wake that waits for a door, never called, falls due at the last time a store keeps, which a
/// door opened over its address brings forward; a closed task owed one is due then and found within
/// its seat, so that it is read as owed, and a door's opening brings it due at once, so that the
/// next pass calls it.
///
/// Scenario: ana asked bo for a wake at 0, and bo's registration has no door; the courier passes at
/// 0; ana cancels the task; bo reads the wakes at its seat; the courier passes at 5; bo opens a door
/// over its registration at 10, and the courier passes then (§8.4, rules 2 and 7).
///
/// Expected behavior:
/// - the closed task falls due at `door::AWAITED`, 2^63 − 1, and is found within bo's seat;
/// - bo reads `task-1` as owed;
/// - the pass at 5, with no door, calls nothing;
/// - the pass at 10, after the door opened, makes the wake's first call.
#[test]
fn a_closed_task_s_wake_that_waits_for_a_door_falls_due_when_a_door_brings_it() {
    let mut world = called(900);
    world.doors.clear();
    calls(&mut world, &[0]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        munus_kernel::acts::Stated::Cancel(Canceling::Task(one())),
    );
    let bo = seat("agent", "bo");

    let closed = world.task(&one()).cloned().expect("task-1");
    let owed_then = read(&world);
    let doorless = calls(&mut world, &[5]);
    world.now = Time(10);
    let at = registration(&world, "bo");
    world.doors.push(at.clone());
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: at,
        address: crate::talk::name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };
    let opened = world.signal::<Open>(&opening);
    let made = calls(&mut world, &[10]);

    assert!(matches!(closed, Task::Closed(_)), "{closed:?}");
    assert_eq!(keys::due(&closed), Some(door::AWAITED));
    assert_eq!(door::AWAITED, Time(u64::MAX >> 1));
    let found = keys::of(&Fact::Task(closed), &With::default()).within;
    assert_eq!(found, [Region::Seat(bo)]);
    assert_eq!(owed_then, Seen::Wakes(vec![one()]));
    assert_eq!(doorless, [None]);
    assert!(opened.is_ok(), "{opened:?}");
    assert_eq!(made, [Some(1)]);
}

/// bo's party reads the wakes owed at bo, in the order owed, until they are answered.
///
/// Scenario: ana asked bo for a wake at 0, and the courier called it; bo reads the wakes at its
/// seat; then its door answers `ok`, and bo reads them again (§8.4, rule 7; §13, `{wakes}`).
///
/// Expected behavior:
/// - bo first reads `task-1`, then nothing.
#[test]
fn a_seat_s_party_reads_the_wakes_owed_at_it_until_they_are_answered() {
    let mut world = called(900);
    calls(&mut world, &[0]);
    let bo = seat("agent", "bo");

    let before = world.seen("bo", &bo, Thing::Wakes(bo.clone()));
    let woke = Woke {
        door: registration(&world, "bo"),
        of: one(),
    };
    answered(&mut world, &woke);
    let after = world.seen("bo", &bo, Thing::Wakes(bo.clone()));

    assert_eq!(before, Seen::Wakes(vec![one()]));
    assert_eq!(after, Seen::Wakes(Vec::new()));
}

/// Whatever the senders and the times, no two wakes are granted within one fold at one address,
/// and each wake asked inside the fold of one granted is folded into it.
///
/// Scenario: 60 sends to bo, each asking for a wake, by ana, cy and di in turn, at times a fixed
/// generator spreads from 0 by steps of up to 400 seconds, under a fold of 900 seconds and lines
/// that defer none (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - each two wakes granted are at least 900 seconds apart;
/// - each wake folded was asked less than 900 seconds after the last one granted.
#[test]
fn within_a_fold_an_address_is_granted_one_wake() {
    let mut world = woken(Waking::WhenAsked, 10_000, 900);
    world.lines.pop();
    let mut seed: u64 = 7;
    let mut now = 0;
    let mut granted: Vec<u64> = Vec::new();
    for n in 0..60 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        now += (seed >> 33) % 401;
        world.now = Time(now);
        let who = ["ana", "cy", "di"][n % 3];
        let mut stated = asking();
        stated.content = Digest(format!("x {n}"));
        let came = world.must(
            who,
            Some(seat("agent", who)),
            munus_kernel::acts::Stated::Send(stated),
        );
        match came.receipt.and_then(|receipt| receipt.wake) {
            Some(Decision::Granted) => granted.push(now),
            Some(Decision::Folded) => {
                let last = granted.last().copied().unwrap_or(u64::MAX);
                assert!(now - last < 900, "folded at {now} after {last}");
            }
            other => panic!("the wake at {now} came to {other:?}"),
        }
    }

    assert!(granted.len() > 3, "{granted:?}");
    assert!(
        granted.windows(2).all(|pair| pair[1] - pair[0] >= 900),
        "{granted:?}"
    );
}
