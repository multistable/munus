// SPDX-License-Identifier: Apache-2.0
//! A task owes a wake for each arrival that owed one, its send's and each joined message's (§4.3;
//! §8.4, rule 7): each called at the door of the seat it came to, each named by what arrived, each
//! ended by an `ok` that names it, and none of them lost to another written in the same pass.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::doors::open::Open;
use munus_kernel::ledger::keys::{self, With};
use munus_kernel::project::{Seen, Thing};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::door::{self, Opening, Woke};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::hand::Carries;
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::{Region, Seat, Waking};
use munus_kernel::shape::task::{Task, Wake};

use super::answered;
use crate::saying::acts::{one, send};
use crate::saying::world::World;
use crate::send::wakes::{asking, card, registration, woken};
use crate::talk::seat;

/// `who`'s agent's seat.
fn at(who: &str) -> Seat {
    seat("agent", who)
}

/// A space in which ana's card and bo's each say they may be woken when asked, under a fold of 900
/// seconds, and a door serves the seat of each of `doors`; ana sent bo `task-1` at 0 asking for a
/// wake, bo took it, and said on it to ana, asking for one too.
fn both(doors: &[&str]) -> World {
    let mut world = woken(Waking::WhenAsked, 12, 900);
    let ana = registration(&world, "ana");
    world.state.cards.insert(ana, card(Waking::WhenAsked));
    world.doors = (doors.iter())
        .map(|who| registration(&world, who))
        .collect();
    world.must("ana", Some(at("ana")), Stated::Send(asking()));
    world.must("bo", Some(at("bo")), Stated::Take(Taking::Task(one())));
    let said = Send {
        about: Some(Topic::Task(one())),
        wake: true,
        ..send(&at("ana"), Vec::new())
    };
    world.must("bo", Some(at("bo")), Stated::Send(said));
    world
}

/// The message bo's said on `task-1`.
fn message(world: &World) -> Id {
    task::history(world.task(&one()).expect("task-1")).joined[0].clone()
}

/// How many calls of each wake `task-1` keeps, in the order they came; none where it is owed no
/// more.
fn calls(world: &World) -> Vec<(Id, Option<u32>)> {
    (task::history(world.task(&one()).expect("task-1"))
        .wakes
        .iter())
    .map(|arrival| {
        let calls = match &arrival.wake {
            Wake::Granted(granted) => Some(granted.owed.calls),
            Wake::Ended | Wake::Folded | Wake::Deferred(_) => None,
        };
        (arrival.of.clone(), calls)
    })
    .collect()
}

/// The wakes `who`'s party reads at its seat.
fn wakes(world: &World, who: &str) -> Seen {
    world.seen(who, &at(who), Thing::Wakes(at(who)))
}

/// Two wakes of one task, at two seats, are each called at their own door in one pass, each named
/// by what arrived, under ids of their own, and neither written over by the other.
///
/// Scenario: ana's card and bo's say they may be woken when asked, and a door serves each. ana
/// sends bo `task-1` at 0 asking for a wake; bo takes it and says on it to ana, asking for one
/// too. The courier passes at 0 (§4.3; §8.4, rule 7).
///
/// Expected behavior:
/// - the pass records two `wake` entries, each naming `task-1`: bo and call 1, then ana and call 1,
///   under two ids;
/// - it calls two doors: `task-1`'s wake at bo, and the message's at ana;
/// - `task-1` keeps both wakes owed, each called once.
#[test]
fn two_wakes_of_one_task_are_each_called_at_their_own_door() {
    let mut world = both(&["ana", "bo"]);
    world.now = Time(0);

    let reacted = world.react().expect("a pass");

    let woke: Vec<_> = (reacted.due.iter())
        .filter(|entry| entry.act == Act::Reaction(Reaction::Wake))
        .collect();
    let said: Vec<(Vec<Said>, Vec<Id>)> = (woke.iter())
        .map(|entry| {
            let named = entry.effects.iter().map(|effect| effect.fact.clone());
            (entry.declared.said.clone(), named.collect())
        })
        .collect();
    let number = |who: &str| vec![Said::Seat(at(who)), Said::Number(1)];
    assert_eq!(
        said,
        [(number("bo"), vec![one()]), (number("ana"), vec![one()])]
    );
    assert_ne!(woke[0].id, woke[1].id);
    let called: Vec<(Id, Seat)> = (reacted.calls.iter())
        .map(|call| (call.of.clone(), call.key.clone()))
        .collect();
    let message = message(&world);
    assert_eq!(called, [(one(), at("bo")), (message.clone(), at("ana"))]);
    assert_eq!(calls(&world), [(one(), Some(1)), (message, Some(1))]);
}

/// An `ok` ends the wake it names and no other, under an id of its own; while both are owed, the
/// task is found within both seats, and each seat's party reads its own.
///
/// Scenario: as above, the courier calls both wakes at 0; ana's door answers `ok` to the message's
/// at 10, then bo's to `task-1`'s at 20 (§8.4, rule 7).
///
/// Expected behavior:
/// - before the first `ok`, `task-1` is found within ana's seat and bo's, and is waiting at neither
///   to be handed; ana reads the message's wake, and bo `task-1`'s;
/// - the first `ok` records the plane's `wake` stating `ok` on `task-1`, and ends the message's wake
///   alone: `task-1`'s is owed still, and `task-1` is found within bo's seat alone;
/// - the second ends `task-1`'s, under another id.
#[test]
fn an_ok_ends_the_wake_it_names_and_no_other() {
    let mut world = both(&["ana", "bo"]);
    world.now = Time(0);
    world.react().expect("a pass");
    let message = message(&world);
    let found = world.task(&one()).cloned().expect("task-1");
    let within = |found: &Task| keys::of(&Fact::Task(found.clone()), &With::default()).within;
    let seen = (wakes(&world, "ana"), wakes(&world, "bo"));
    let door = |who: &str, of: &Id| Woke {
        door: registration(&world, who),
        of: of.clone(),
    };
    let (to_ana, to_bo) = (door("ana", &message), door("bo", &one()));

    world.now = Time(10);
    let first = answered(&mut world, &to_ana);
    let after = calls(&world);
    let left = world.task(&one()).map(within);
    world.now = Time(20);
    let second = answered(&mut world, &to_bo);

    assert_eq!(
        within(&found),
        [Region::Seat(at("bo")), Region::Seat(at("ana"))]
    );
    let under = |who: &str| door::under([Fact::Task(found.clone())].iter(), &Region::Seat(at(who)));
    assert_eq!((under("ana"), under("bo")), (Vec::new(), Vec::new()));
    assert_eq!(
        seen,
        (Seen::Wakes(vec![message.clone()]), Seen::Wakes(vec![one()]))
    );
    assert_eq!(first.entries.len(), 1);
    assert_eq!(after, [(one(), Some(1)), (message.clone(), None)]);
    assert_eq!(left, Some(vec![Region::Seat(at("bo"))]));
    assert_eq!(calls(&world), [(one(), None), (message, None)]);
    assert_ne!(first.entries[0].id, second.entries[0].id);
}

/// A wake a message owed is called though its task has ended since, as a send's is.
///
/// Scenario: as above, but no door serves either seat; ana cancels `task-1` at 5; at 6 ana opens a
/// door over her registration, and the courier passes then (§4.5; §8.4, rules 2 and 7).
///
/// Expected behavior:
/// - the closed task falls due at `door::AWAITED` before the door opens;
/// - the pass calls the message's wake at ana, on the closed task, and nothing at bo, where no door
///   serves `task-1`'s.
#[test]
fn a_wake_a_message_owed_is_called_though_its_task_has_ended() {
    let mut world = both(&[]);
    world.now = Time(5);
    world.must(
        "ana",
        Some(at("ana")),
        Stated::Cancel(Canceling::Task(one())),
    );
    let message = message(&world);
    let found = world.task(&one()).cloned().expect("task-1");
    let due = keys::due(&found);

    world.now = Time(6);
    let ana = registration(&world, "ana");
    world.doors.push(ana.clone());
    let opening = Opening {
        credential: Credential("ana".to_owned()),
        registration: ana,
        address: crate::talk::name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };
    let opened = world.signal::<Open>(&opening);
    let reacted = world.react().expect("a pass");

    assert!(matches!(found, Task::Closed(_)), "{found:?}");
    assert_eq!(due, Some(door::AWAITED));
    assert!(opened.is_ok(), "{opened:?}");
    let called: Vec<(Id, Seat)> = (reacted.calls.iter())
        .map(|call| (call.of.clone(), call.key.clone()))
        .collect();
    assert_eq!(called, [(message, at("ana"))]);
}

/// A task falls due at the soonest of its wakes: a message's wake whose door is open is called at
/// once, though the task's send's waits for a door that is not.
///
/// Scenario: as above, but a door serves ana's seat alone: the wake ana's send owed at bo waits for
/// a door, and the one bo's message owed at ana is first called at 0. The courier passes at 0
/// (§8.2; §8.4, rule 7).
///
/// Expected behavior:
/// - `task-1` falls due at 0, the first call of its message's wake;
/// - the pass at 0 calls the message's wake at ana, and nothing at bo.
#[test]
fn a_task_falls_due_at_the_soonest_of_its_wakes() {
    let mut world = both(&["ana"]);
    let message = message(&world);
    let found = world.task(&one()).cloned().expect("task-1");

    world.now = Time(0);
    let reacted = world.react().expect("a pass");

    assert_eq!(keys::due(&found), Some(Time(0)));
    let called: Vec<(Id, Seat)> = (reacted.calls.iter())
        .map(|call| (call.of.clone(), call.key.clone()))
        .collect();
    assert_eq!(called, [(message, at("ana"))]);
}
