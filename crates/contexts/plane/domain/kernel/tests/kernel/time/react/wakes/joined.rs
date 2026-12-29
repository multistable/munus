// SPDX-License-Identifier: Apache-2.0
//! A task owes a wake for each arrival that owed one, its send's and each joined message's (§4.3;
//! §8.4, rule 7): each owed at the seat it came to and called at the door there, each named by what
//! arrived, each ended by an `ok` to a call at its own address, and none of them lost to another
//! written in the same pass.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::doors::open::Open;
use munus_kernel::project::{Seen, Thing};
use munus_kernel::rules::wakes;
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::door::Opening;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::hand::Carries;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::{Seat, Waking};
use munus_kernel::shape::task::Task;

use super::{answered, to_the_call};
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
pub(super) fn both(doors: &[&str]) -> World {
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

/// How many calls stand made at the address where each wake is owed that an arrival of `task-1` owed,
/// in the order they came; none where it is owed no more.
fn calls(world: &World) -> Vec<(Id, Option<u32>)> {
    (task::history(world.task(&one()).expect("task-1"))
        .wakes
        .iter())
    .map(|arrival| {
        let calls = (world.state.facts.values())
            .filter_map(wakes::of)
            .find(|kept| (kept.requests.iter()).any(|request| request.of == arrival.of))
            .map(|kept| kept.called.as_ref().map_or(0, |called| called.calls));
        (arrival.of.clone(), calls)
    })
    .collect()
}

/// The wakes `who`'s party reads at its seat.
fn seen(world: &World, who: &str) -> Seen {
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
/// - both wakes are owed still, each called once at its address.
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

/// An `ok` ends what is owed at the address of its call and at no other, under an id of its own; each
/// seat's party reads its own.
///
/// Scenario: as above, the courier calls both wakes at 0; ana's door answers `ok` to the message's
/// at 10, then bo's to `task-1`'s at 20 (§8.4, rule 7).
///
/// Expected behavior:
/// - before the first `ok`, ana reads the message's wake, and bo `task-1`'s;
/// - the first `ok` records the plane's `wake` stating `ok` on `task-1`, and ends the message's wake
///   alone: `task-1`'s is owed still, and ana reads none;
/// - the second ends `task-1`'s, under another id.
#[test]
fn an_ok_ends_what_is_owed_at_the_address_of_its_call_and_at_no_other() {
    let mut world = both(&["ana", "bo"]);
    world.now = Time(0);
    world.react().expect("a pass");
    let message = message(&world);
    let before = (seen(&world, "ana"), seen(&world, "bo"));
    let to_ana = to_the_call(&world, "ana", &message);
    let to_bo = to_the_call(&world, "bo", &one());

    world.now = Time(10);
    let first = answered(&mut world, &to_ana);
    let after = calls(&world);
    let left = (seen(&world, "ana"), seen(&world, "bo"));
    world.now = Time(20);
    let second = answered(&mut world, &to_bo);

    assert_eq!(
        before,
        (Seen::Wakes(vec![message.clone()]), Seen::Wakes(vec![one()]))
    );
    assert_eq!(first.entries.len(), 1);
    assert_eq!(after, [(one(), Some(1)), (message.clone(), None)]);
    assert_eq!(left, (Seen::Wakes(Vec::new()), Seen::Wakes(vec![one()])));
    assert_eq!(calls(&world), [(one(), None), (message, None)]);
    assert_ne!(first.entries[0].id, second.entries[0].id);
}

/// A wake that the holder's message owed its task's sender is called though the task has ended since,
/// where the one its send owed at the task's own seat is not.
///
/// Scenario: as above, but no door serves either seat; ana cancels `task-1` at 5; at 6 ana and bo each
/// open a door over their registrations, and the courier passes then (§4.5; §8.4, rule 7: "A request at
/// the task's own seat is met once the task has ended", "Any other request is never met").
///
/// Expected behavior:
/// - once canceled, ana still reads the message's wake, and bo reads none;
/// - the pass calls the message's wake at ana, on the closed task, and nothing at bo.
#[test]
fn a_wake_the_holder_s_message_owed_is_called_though_its_task_has_ended() {
    let mut world = both(&[]);
    world.now = Time(5);
    world.must(
        "ana",
        Some(at("ana")),
        Stated::Cancel(Canceling::Task(one())),
    );
    let message = message(&world);
    let found = world.task(&one()).cloned().expect("task-1");
    let owed = (seen(&world, "ana"), seen(&world, "bo"));

    world.now = Time(6);
    let opened = ["ana", "bo"].map(|who| {
        let registration = registration(&world, who);
        world.doors.push(registration.clone());
        world.signal::<Open>(&Opening {
            credential: Credential(who.to_owned()),
            registration,
            address: crate::talk::name("http://127.0.0.1/door"),
            carries: Carries::Bell,
            wait: None,
            at_once: None,
        })
    });
    let reacted = world.react().expect("a pass");

    assert!(matches!(found, Task::Closed(_)), "{found:?}");
    assert_eq!(
        owed,
        (Seen::Wakes(vec![message.clone()]), Seen::Wakes(Vec::new()))
    );
    assert!(opened.iter().all(Result::is_ok), "{opened:?}");
    let called: Vec<(Id, Seat)> = (reacted.calls.iter())
        .map(|call| (call.of.clone(), call.key.clone()))
        .collect();
    assert_eq!(called, [(message, at("ana"))]);
}

/// Each address falls due at its own time: a message's wake whose door is open is called at once,
/// though the one its task's send owed waits at another address for a door that is not.
///
/// Scenario: as above, but a door serves ana's seat alone. The courier passes at 0 (§8.2; §8.4, rule
/// 7).
///
/// Expected behavior:
/// - ana falls due at 0, as it was asked, and bo, where no door is open, a day after it was asked;
/// - the pass at 0 calls the message's wake at ana, and nothing at bo.
#[test]
fn each_address_a_task_owes_a_wake_at_falls_due_at_its_own_time() {
    let mut world = both(&["ana"]);
    let message = message(&world);
    let due: Vec<(Seat, Time)> = (world.state.facts.values())
        .filter_map(wakes::of)
        .map(|kept| (kept.to.clone(), kept.next))
        .collect();

    world.now = Time(0);
    let reacted = world.react().expect("a pass");

    assert_eq!(due, [(at("ana"), Time(0)), (at("bo"), Time(86_400))]);
    let called: Vec<(Id, Seat)> = (reacted.calls.iter())
        .map(|call| (call.of.clone(), call.key.clone()))
        .collect();
    assert_eq!(called, [(message, at("ana"))]);
}
