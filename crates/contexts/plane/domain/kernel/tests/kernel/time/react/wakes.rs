// SPDX-License-Identifier: Apache-2.0
//! The wakes the courier calls (§8.2, step 11; §8.4, rules 7 and 9): a wake that is owed is recorded
//! before its call, called at the first pass that finds a door at its address, however late, and
//! called again on the door's schedule until a door answers `ok` or a day has passed since it was
//! asked, and one at its task's own seat no longer than until the task has ended or been fetched; a
//! door's `ok` ends it; the wakes a seat's party reads; and, over many sends, no call made within a
//! fold of a door's `ok`.

use munus_kernel::acts::{Canceling, Stated};
use munus_kernel::doors::woke::Woken;
use munus_kernel::project::{Seen, Thing};
use munus_kernel::seats::door::Woke;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::Replied;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Id, Name, Time};
use munus_kernel::shape::machine::{Decision, Reaction};
use munus_kernel::shape::seats::Waking;
use munus_kernel::shape::task::{Task, Wake};

use crate::saying::acts::one;
use crate::saying::world::World;
use crate::send::wakes::{asking, first_wake, registration, woken};
use crate::talk::{made, seat};

mod joined;
mod kept;
mod older;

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
pub fn calls(world: &mut World, times: &[u64]) -> Vec<Option<i64>> {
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

/// The wakes bo's party reads at bo's seat at the world's time.
fn read(world: &World) -> Seen {
    let bo = seat("agent", "bo");
    world.seen("bo", &bo, Thing::Wakes(bo.clone()))
}

/// What the decider of a door's `ok` decides of `woke` at the world's time, folded into it.
pub fn answered(world: &mut World, woke: &Woke) -> Replied {
    world.replied::<Woken>(woke)
}

/// The answer of the door of `registration` to the last call made in `world`; none where none was made
/// that no door answered.
pub fn answering(world: &World, registration: &Id) -> Option<Woke> {
    (world.state.facts.values())
        .filter_map(munus_kernel::rules::wakes::of)
        .find_map(|wakes| Some((&wakes.to, wakes.called.as_ref()?)))
        .map(|(to, called)| Woke {
            door: registration.clone(),
            to: to.clone(),
            call: called.id.clone(),
        })
}

/// The answer of `who`'s door to the last call made for the wake that `of` owed, or to one that was
/// never made, where that call names another.
fn to_the_call(world: &World, who: &str, of: &Id) -> Woke {
    let last = (world.state.facts.values())
        .filter_map(munus_kernel::rules::wakes::of)
        .filter_map(|wakes| Some((&wakes.to, wakes.called.as_ref()?)))
        .find(|(_, called)| called.of == *of);
    Woke {
        door: registration(world, who),
        to: last.map_or_else(|| seat("agent", who), |(to, _)| to.clone()),
        call: last.map_or_else(|| Id(String::new()), |(_, called)| called.id.clone()),
    }
}

/// A wake that is owed is recorded, then called, at the first pass; with no answer another call is
/// made once the door's wait has run out and the schedule's wait after it, a minute doubling to an
/// hour, until a day has passed since it was asked; then it is owed no more, and nothing is recorded.
///
/// Scenario: ana asked bo for a wake at 0, and bo's door waits 30 seconds; the courier passes at 0, 89,
/// 90, 240, 510, 1020, 2010, 3960, 7589, 7590, 11220, 86399 and 86400, and no door answers (§8.4, rules
/// 7 and 9).
///
/// Expected behavior:
/// - the plane's `wake` is recorded at 0, stating bo and call 1, then calls 2 to 9 at 90, 240, 510,
///   1020, 2010, 3960, 7590 and 11220, none at 89 nor at 7589, and call 10 at 86399;
/// - bo reads the wake as owed until then; at 86400 nothing is recorded, and bo reads none.
#[test]
fn an_unanswered_wake_is_called_again_on_the_door_s_schedule_until_a_day_after_it_was_asked() {
    let mut world = called(900);

    let made = calls(
        &mut world,
        &[
            0, 89, 90, 240, 510, 1020, 2010, 3960, 7589, 7590, 11_220, 86_399,
        ],
    );
    let owed = read(&world);
    let ended = calls(&mut world, &[86_400]);

    let numbers = [
        Some(1),
        None,
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        Some(7),
        None,
        Some(8),
        Some(9),
        Some(10),
    ];
    assert_eq!(made, numbers);
    assert_eq!(owed, Seen::Wakes(vec![one()]));
    assert_eq!(ended, [None]);
    assert_eq!(read(&world), Seen::Wakes(Vec::new()));
}

/// A wake that is owed is called however late the courier comes within its day, on the door's schedule
/// from that first call on, and never once a day has passed since it was asked.
///
/// Scenario: ana asked bo for a wake at 0; in one space the courier first passes at 5000, then at 5090;
/// in another it first passes at 86400 (§8.4, rule 7: "until 24 hours have passed since it was asked").
///
/// Expected behavior:
/// - in the first, call 1 is recorded at 5000 and call 2 at 5090;
/// - in the second nothing is recorded, and bo reads no wake owed.
#[test]
fn a_wake_is_called_however_late_the_courier_and_not_once_it_is_a_day_old() {
    let (mut late, mut past) = (called(900), called(900));

    let made = calls(&mut late, &[5000, 5090]);
    let none = calls(&mut past, &[86_400]);

    assert_eq!(made, [Some(1), Some(2)]);
    assert_eq!(none, [None]);
    assert_eq!(read(&past), Seen::Wakes(Vec::new()));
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
    let woke = to_the_call(&world, "bo", &one());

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

/// An `ok` counts by the time by which a reply counts, and after it decides nothing: what the call
/// was for is owed still, no fold starts, and it is called for again on the door's schedule.
///
/// Scenario: ana asked bo for a wake at 0, under a fold of 900 seconds, and bo's door waits 30
/// seconds; the courier calls it at 0; bo's door answers `ok` at 30, or at 31, or at 40; the courier
/// passes at 89 and at 90 (§8.4, rules 2, 7 and 9).
///
/// Expected behavior:
/// - at 30 one entry is recorded, two sums are counted, and no pass calls again;
/// - at 31 and at 40 nothing is recorded or counted, bo reads the wake as owed, and call 2 is
///   recorded at 90, not at 89.
#[test]
fn an_ok_after_the_time_by_which_a_reply_counts_decides_nothing() {
    for (at, counts) in [(30, true), (31, false), (40, false)] {
        let mut world = called(900);
        calls(&mut world, &[0]);
        let woke = to_the_call(&world, "bo", &one());

        world.now = Time(at);
        let replied = answered(&mut world, &woke);
        let owed = read(&world);
        let after = calls(&mut world, &[89, 90]);

        let came = (replied.entries.len(), replied.measures.len());
        if counts {
            assert_eq!((came, owed), ((1, 2), Seen::Wakes(Vec::new())), "{at}");
            assert_eq!(after, [None, None], "{at}");
        } else {
            assert_eq!((came, owed), ((0, 0), Seen::Wakes(vec![one()])), "{at}");
            assert_eq!(after, [None, Some(2)], "{at}");
        }
    }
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
    world.doors.push(door);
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
    let woke = to_the_call(&world, "bo", &one());
    answered(&mut world, &woke);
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

/// A wake owed at an address no door serves waits for one: no pass calls it, it is owed until a day has
/// passed since it was asked, and a door opened there brings it, so that the next pass calls it.
///
/// Scenario: ana asked bo for a wake at 0, and bo's registration has no door; the courier passes at 0
/// and at 2000. In one space bo opens a door at 2010, and the courier passes then; in another it passes
/// at 86400 (§8.4, rules 2 and 7).
///
/// Expected behavior:
/// - neither of the first two passes records a wake, and bo reads the wake as owed;
/// - the pass at 2010 makes the first call;
/// - at 86400 nothing is recorded, and bo reads none.
#[test]
fn a_wake_at_an_address_no_door_serves_waits_for_one() {
    let mut worlds = [called(900), called(900)];
    for world in &mut worlds {
        world.doors.clear();
        assert_eq!(calls(world, &[0, 2000]), [None, None]);
        assert_eq!(read(world), Seen::Wakes(vec![one()]));
    }
    let [mut opened, mut never] = worlds;

    kept::opens(&mut opened, 2010);
    let made = calls(&mut opened, &[2010]);
    let none = calls(&mut never, &[86_400]);

    assert_eq!(made, [Some(1)]);
    assert_eq!(none, [None]);
    assert_eq!(read(&never), Seen::Wakes(Vec::new()));
}

/// A wake owed at its task's own seat is called for no more once the task has ended, whether a call was
/// made for it or not.
///
/// Scenario: ana asked bo for a wake at 0, and bo's door waits 30 seconds. In one space ana cancels the
/// task at 0, before any pass; in another the courier passes at 0 and she cancels it at 10. In each the
/// courier passes then at 90 and at 240 (§8.4, rule 7: "A request at the task's own seat is met once the
/// task has ended").
///
/// Expected behavior:
/// - in neither does the pass at 90 nor at 240 record a wake, and bo reads none owed.
#[test]
fn a_wake_whose_task_has_ended_is_called_for_no_more() {
    for before in [&[][..], &[0]] {
        let mut world = called(900);
        let made = calls(&mut world, before);
        world.now = Time(10);
        world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Cancel(Canceling::Task(one())),
        );
        let owed = read(&world);
        let after = calls(&mut world, &[90, 240]);

        assert_eq!(made.len(), before.len());
        assert!(matches!(world.task(&one()), Some(Task::Closed(_))));
        assert_eq!(owed, Seen::Wakes(Vec::new()), "{before:?}");
        assert_eq!(after, [None, None], "{before:?}");
    }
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
    let woke = to_the_call(&world, "bo", &one());
    answered(&mut world, &woke);
    let after = world.seen("bo", &bo, Thing::Wakes(bo.clone()));

    assert_eq!(before, Seen::Wakes(vec![one()]));
    assert_eq!(after, Seen::Wakes(Vec::new()));
}

/// Whatever the senders and the times, no call is made at an address within a fold of a door's `ok`
/// there, and a wake asked inside a fold is folded.
///
/// Scenario: 60 sends to bo, each asking for a wake, by ana, cy and di in turn, at times a fixed
/// generator spreads from 0 by steps of up to 400 seconds, under a fold of 900 seconds and lines
/// that defer none; after each the courier passes, and bo's door answers each call `ok` at once (§6.7;
/// §8.4, rule 7).
///
/// Expected behavior:
/// - each two calls are at least 900 seconds apart;
/// - each wake folded was asked less than 900 seconds after the last call, or as a call for one that
///   waited for the fold's end was due, and each wake granted neither.
#[test]
fn within_a_fold_no_call_is_made_at_an_address() {
    let mut world = woken(Waking::WhenAsked, 10_000, 900);
    let bo = registration(&world, "bo");
    world.doors.push(bo.clone());
    world.lines.pop();
    let mut seed: u64 = 7;
    let mut now = 0;
    let mut answers: Vec<u64> = Vec::new();
    for n in 0..60 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        now += (seed >> 33) % 401;
        world.now = Time(now);
        let who = ["ana", "cy", "di"][n % 3];
        let mut stated = asking();
        stated.content = Digest(format!("x {n}"));
        let waits = read(&world) != Seen::Wakes(Vec::new());
        let came = world.must(who, Some(seat("agent", who)), Stated::Send(stated));
        let inside = answers.last().is_some_and(|last| now - last < 900);
        let decision = came.receipt.and_then(|receipt| receipt.wake);
        let expected = if inside || waits {
            Decision::Folded
        } else {
            Decision::Granted
        };
        assert_eq!(decision, Some(expected), "at {now} after {answers:?}");
        if calls(&mut world, &[now]) != [None] {
            let woke = answering(&world, &bo).expect("a call");
            answered(&mut world, &woke);
            answers.push(now);
        }
    }

    assert!(answers.len() > 3, "{answers:?}");
    assert!(
        answers.windows(2).all(|pair| pair[1] - pair[0] >= 900),
        "{answers:?}"
    );
}
