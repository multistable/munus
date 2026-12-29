// SPDX-License-Identifier: Apache-2.0
//! What an address keeps of the wakes owed at it (§8.4, rule 7): what stands there alone, however many
//! came; the time it is looked at next, which nothing that leaves its requests as they are moves; what
//! a receipt says is already due; what an `ok` in the last second leaves; and the wakes a store kept on their tasks before an address kept them.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::doors::open::{Describe, Open};
use munus_kernel::ledger::keys::{self, With};
use munus_kernel::project::Seen;
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::door::{Carding, Opening};
use munus_kernel::shape::hand::Carries;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::machine::{Decision, Referred};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::rules::Bound;
use munus_kernel::shape::seats::wakes::Wakes;
use munus_kernel::shape::seats::{Seat, Waking};
use munus_kernel::shape::task::{Deferral, Granted, Owed, Wake};

use super::{answered, calls, read, to_the_call};
use crate::saying::acts::{one, send};
use crate::saying::world::World;
use crate::send::wakes::{card, registration, woken};
use crate::talk::{lined, seat};

/// The seconds of a day.
const DAY: u64 = 86_400;

/// bo's agent's seat, the address of every wake here.
fn bo() -> Seat {
    seat("agent", "bo")
}

/// The world of `woken`, bo's card saying it may be woken when asked, under a fold of 900 seconds,
/// where bo's registration has no door.
fn doorless() -> World {
    woken(Waking::WhenAsked, 1000, 900)
}

/// What ana's send of `content` to bo at `now`, on `about` where it says one, comes to: what it opened
/// or said, and its wake's decision, where it asks for `wake`.
fn says(
    world: &mut World,
    now: u64,
    (content, wake): (&str, bool),
    about: Option<&Id>,
) -> (Id, Option<Decision>) {
    world.now = Time(now);
    let stated = Send {
        content: Digest(content.to_owned()),
        wake,
        about: about.cloned().map(Topic::Task),
        ..send(&bo(), Vec::new())
    };
    let came = world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    let receipt = came.receipt.expect("a receipt");
    match receipt.refers {
        Referred::One(id) | Referred::Message(id) => (id, receipt.wake),
        Referred::Plan(_) => panic!("a send that made a plan"),
    }
}

/// Has ana ask bo at `now`, by a task that says `content`, for a wake: the task, and its decision.
fn asks(world: &mut World, now: u64, content: &str) -> (Id, Option<Decision>) {
    says(world, now, (content, true), None)
}

/// Has bo take `task`, and fetch it in a turn of its own.
fn fetched(world: &mut World, task: &Id) {
    let taking = Stated::Take(Taking::Task(task.clone()));
    world.must("bo", Some(bo()), taking);
    world.pull("bo", &bo(), &format!("turn on {}", task.0), &[task]);
}

/// Opens a door at `now` on bo's registration.
pub fn opens(world: &mut World, now: u64) {
    world.now = Time(now);
    let at = registration(world, "bo");
    if !world.doors.contains(&at) {
        world.doors.push(at.clone());
    }
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: at,
        address: crate::talk::name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };
    let opened = world.signal::<Open>(&opening);
    assert!(
        opened.as_ref().is_ok_and(|heard| heard.kept.is_ok()),
        "{opened:?}"
    );
}

/// Has bo's registration give a card at `now` that says what runs at its door is woken as `waking` says.
fn says_of_wakes(world: &mut World, now: u64, waking: Waking) {
    world.now = Time(now);
    let carding = Carding {
        credential: Credential("bo".to_owned()),
        registration: registration(world, "bo"),
        card: card(waking),
    };
    let heard = world.signal::<Describe>(&carding);
    assert!(
        heard.as_ref().is_ok_and(|heard| heard.kept.is_ok()),
        "{heard:?}"
    );
}

/// What is kept of wakes at bo.
fn kept(world: &World) -> Option<&Wakes> {
    (world.state.facts.values()).find_map(munus_kernel::rules::wakes::of)
}

/// What names each request kept at bo.
fn requests(world: &World) -> Vec<Id> {
    kept(world).map_or_else(Vec::new, |wakes| {
        (wakes.requests.iter())
            .map(|request| request.of.clone())
            .collect()
    })
}

/// Has the wake `task` was sent with kept as a store kept it on its task before an address kept what is
/// owed at it: granted at `at`, called `calls` times, and called again at `next`.
fn older(world: &mut World, task: &Id, (at, calls, next): (u64, u32, Option<u64>)) {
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
    world.state.facts.insert(task.clone(), Fact::Task(found));
}

/// An address keeps what stands there, however many came: one whose agent fetches by itself, and that
/// no door serves, so that nothing is ever called there, keeps no request that a turn has fetched.
///
/// Scenario: bo's registration has no door; every minute, forty times over, ana asks bo for a wake, bo
/// takes the task, and a turn of bo's fetches it (§8.4, rule 7).
///
/// Expected behavior:
/// - after each send, bo's address keeps the request of that send alone.
#[test]
fn an_address_with_no_door_keeps_no_request_that_a_turn_has_fetched() {
    let mut world = doorless();

    for n in 0..40 {
        let (task, _) = asks(&mut world, n * 60, &format!("task {n}"));
        assert_eq!(requests(&world), vec![task.clone()], "send {n}");
        fetched(&mut world, &task);
    }
}

/// A send drops what is a day old at its address, whether or not anything was fetched there.
///
/// Scenario: bo's registration has no door; ana asks bo for a wake at 0, at 1 and at 86400, and no turn
/// fetches a task (§8.4, rule 7).
///
/// Expected behavior:
/// - after the third, bo's address keeps the second and the third.
#[test]
fn a_send_drops_the_requests_a_day_old_at_its_address() {
    let mut world = doorless();
    asks(&mut world, 0, "first");
    let (second, _) = asks(&mut world, 1, "second");

    let (third, _) = asks(&mut world, DAY, "third");

    assert_eq!(requests(&world), [second, third]);
}

/// An address at which nothing stands is found within no seat, so that a door opened over it, a card and
/// a start read nothing of it.
///
/// Scenario: ana asked bo for a wake at 0, bo's door was called, and answered `ok` at 0 (§8.4, rule 7).
///
/// Expected behavior:
/// - before the `ok`, what is kept at bo is found within bo's seat; after it, within none.
#[test]
fn an_address_at_which_nothing_stands_is_found_within_no_seat() {
    let mut world = doorless();
    opens(&mut world, 0);
    asks(&mut world, 0, "one");
    calls(&mut world, &[0]);
    let within = |world: &World| {
        let wakes = kept(world).cloned().expect("what is kept at bo");
        keys::of(&Fact::Wakes(wakes), &With::default()).within
    };

    let before = within(&world);
    let woke = to_the_call(&world, "bo", &one());
    answered(&mut world, &woke);

    assert_eq!(before.len(), 1);
    assert_eq!(within(&world), []);
}

/// A task that starts after waiting at a cap leaves the time its address is looked at next as it was,
/// where none of what is owed there waited for its start: its own wake was deferred by a card, or is one
/// a store kept on the task before an address kept what is owed at it.
///
/// Scenario: under a cap of two unattended tasks at bo and a fold of 900 seconds, ana's task asks for a
/// wake at 0, and bo's door answers its call `ok` at 0. The door goes, and bo's card says it may not be
/// woken; ana sends a second task at 10, and at 20 a third that asks for a wake, which waits at the cap;
/// the card says it may be. At 120 ana's message on the first task asks for a wake. The card says no
/// again, bo's door opens at 130, and the courier passes; the card says yes at 140, and the courier
/// passes; at 500 ana cancels the second task, and the third starts (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - the third's wake is deferred by the card, and the message's is folded;
/// - no pass calls before 900, the fold's end, and the pass then does: so too where the third's wake is
///   an older store's, granted at 20 and never called.
#[test]
fn a_task_that_starts_leaves_its_address_looked_at_when_it_was() {
    for kept_on_its_task in [false, true] {
        let mut world = doorless();
        world.lines.push(lined("unattended", Bound::Count(2)));
        opens(&mut world, 0);
        let (first, _) = asks(&mut world, 0, "first");
        calls(&mut world, &[0]);
        let woke = to_the_call(&world, "bo", &first);
        answered(&mut world, &woke);
        world.doors.clear();
        says_of_wakes(&mut world, 10, Waking::Not);
        let (second, _) = says(&mut world, 10, ("second", false), None);
        let (third, deferred) = asks(&mut world, 20, "third");
        says_of_wakes(&mut world, 20, Waking::WhenAsked);
        if kept_on_its_task {
            older(&mut world, &third, (20, 0, None));
        }

        let (_, folded) = says(&mut world, 120, ("more", true), Some(&first));
        says_of_wakes(&mut world, 130, Waking::Not);
        opens(&mut world, 130);
        let before = calls(&mut world, &[130]);
        says_of_wakes(&mut world, 140, Waking::WhenAsked);
        let looked = calls(&mut world, &[140]);
        world.now = Time(500);
        let ends = Stated::Cancel(Canceling::Task(second));
        world.must("ana", Some(seat("agent", "ana")), ends);
        let after = calls(&mut world, &[500, 899, 900]);

        assert_eq!(deferred, Some(Decision::Deferred(Deferral::Card)));
        assert_eq!(folded, Some(Decision::Folded));
        assert_eq!((before, looked), (vec![None], vec![None]));
        assert_eq!(after, [None, None, Some(1)], "{kept_on_its_task}");
    }
}

/// An `ok` counts in the last second a reply to its call counts, though another request waits: no call
/// is made for the other until that second has passed, so none takes the first call's place before.
///
/// Scenario: under a fold of 900 seconds, bo's door is called at 0 for ana's first task, and a reply
/// counts for 30 seconds; ana asks for a second at 10; the courier passes at 29, at 30 or at 31, and the
/// door then answers the first call `ok` in that same second; the courier passes again then, and a second
/// before the fold's end and at it (§8.4, rules 2 and 7).
///
/// Expected behavior:
/// - at 29 and at 30 the pass calls nobody, the `ok` is recorded and leaves the second owed alone, and
///   its call is recorded once the fold ends;
/// - at 31 the pass calls for both, and the `ok` that comes after it records nothing.
#[test]
fn an_ok_in_the_last_second_a_reply_counts_is_one_though_another_request_waits() {
    for (at, counts) in [(29, true), (30, true), (31, false)] {
        let mut world = doorless();
        opens(&mut world, 0);
        let (first, _) = asks(&mut world, 0, "first");
        calls(&mut world, &[0]);
        let woke = to_the_call(&world, "bo", &first);
        let (second, folded) = asks(&mut world, 10, "second");

        let before = calls(&mut world, &[at]);
        let replied = answered(&mut world, &woke).entries.len();
        let owed = requests(&world);
        let after = calls(&mut world, &[at, at + 899, at + 900]);

        assert_eq!(folded, Some(Decision::Folded));
        if counts {
            assert_eq!(
                (before, replied, owed),
                (vec![None], 1, vec![second]),
                "{at}"
            );
            assert_eq!(after, [None, None, Some(1)], "{at}");
        } else {
            let both = vec![first, second];
            assert_eq!((before, replied, owed), (vec![Some(1)], 0, both), "{at}");
        }
    }
}

/// A send that asks while a retry waits is granted, though the door has opened again since: the retry
/// is not due before its time, and the send's own call is.
///
/// Scenario: bo's door is called at 0 for ana's first task and answers nothing for the 30 seconds a
/// reply counts, so another call is due at 90; bo's door opens again at 40, and the courier passes; ana
/// asks for a second at 50, and the courier passes (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - the pass at 40 calls nobody;
/// - the second is granted, and the pass at 50 calls.
#[test]
fn a_send_that_asks_while_a_retry_waits_is_granted_though_the_door_opened_again() {
    let mut world = doorless();
    opens(&mut world, 0);
    asks(&mut world, 0, "first");
    calls(&mut world, &[0]);
    opens(&mut world, 40);

    let waiting = calls(&mut world, &[40]);
    let (_, second) = asks(&mut world, 50, "second");
    let called = calls(&mut world, &[50]);

    assert_eq!(waiting, [None]);
    assert_eq!(second, Some(Decision::Granted));
    assert_eq!(called, [Some(1)]);
}

/// A receipt says a wake folded into a call already due only where one may be made: something asked
/// before still stands there, and the guard allows it.
///
/// Scenario: under a fold of 900 seconds, bo's door answers `ok` at 0 to the call of ana's first task.
/// In one world ana asks again at 10, a turn of bo's fetches that at 20, and no pass comes before ana asks
/// a third time at 900. In the other, two wakes are allowed at bo in a day, and one a principal: ana asks
/// again at 10, the courier passes at 900, bo's door opens again at 1000, and no pass comes before ana asks
/// a third time then (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - in each, the second is folded, into the fold;
/// - the third is granted in the first world, where nothing else stands, and deferred by the share in the
///   other, where the guard allows no call.
#[test]
fn a_receipt_says_folded_only_where_a_call_may_be_made() {
    let begun = |wakes: u32| {
        let mut world = woken(Waking::WhenAsked, wakes, 900);
        opens(&mut world, 0);
        let (first, _) = asks(&mut world, 0, "first");
        calls(&mut world, &[0]);
        let woke = to_the_call(&world, "bo", &first);
        answered(&mut world, &woke);
        let (second, folded) = asks(&mut world, 10, "second");
        assert_eq!(folded, Some(Decision::Folded));
        (world, second)
    };

    let (mut met, second) = begun(1000);
    met.now = Time(20);
    fetched(&mut met, &second);
    let (_, alone) = asks(&mut met, 900, "third");
    let (mut barred, _) = begun(2);
    let passed = calls(&mut barred, &[900]);
    opens(&mut barred, 1000);
    let (_, refused) = asks(&mut barred, 1000, "third");

    assert_eq!(alone, Some(Decision::Granted));
    assert_eq!(passed, [None]);
    assert_eq!(refused, Some(Decision::Deferred(Deferral::Share)));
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

/// A wake a store kept on its task is under the fold as any other is: it is not called inside one, and
/// the `ok` to a call made for it alone starts one.
///
/// Scenario: ana's task for bo keeps a wake granted at 0 and called once, to be called again at 500, and
/// bo's door is open. In one world ana asks for another at 100, which is called for and answered `ok`
/// then. In the other nothing more is asked, and the call at 500 is answered `ok` (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - in the first, nothing is called at 500 nor at 999, and a call is recorded at 1000, the fold's end;
/// - in the second, call 2 is recorded at 500, and what ana asks at 510 is folded.
#[test]
fn a_wake_kept_on_its_task_is_called_after_a_fold_and_its_ok_starts_one() {
    let begun = || {
        let mut world = doorless();
        opens(&mut world, 0);
        let (task, _) = asks(&mut world, 0, "one");
        older(&mut world, &task, (0, 1, Some(500)));
        (world, task)
    };

    let (mut folded, _) = begun();
    let (second, _) = asks(&mut folded, 100, "two");
    let asked = calls(&mut folded, &[100]);
    let woke = to_the_call(&folded, "bo", &second);
    answered(&mut folded, &woke);
    let made = calls(&mut folded, &[500, 999, 1000]);
    let (mut alone, task) = begun();
    let retried = calls(&mut alone, &[500]);
    let woke = to_the_call(&alone, "bo", &task);
    answered(&mut alone, &woke);
    let (_, came) = asks(&mut alone, 510, "two");

    assert_eq!(asked, [Some(1)]);
    assert_eq!(
        made.iter().map(Option::is_some).collect::<Vec<_>>(),
        [false, false, true],
        "{made:?}"
    );
    assert_eq!(retried, [Some(2)]);
    assert_eq!(came, Some(Decision::Folded));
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
