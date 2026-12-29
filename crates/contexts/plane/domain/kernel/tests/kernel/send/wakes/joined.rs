// SPDX-License-Identifier: Apache-2.0
//! A message that joins a task owes a wake as a send does (§4.3; §8.4, rule 7): where it asks for
//! one, or where the card at the seat it is sent to says arrivals wake it; decided as it is
//! admitted, by the guard on wakes at that seat; owed at that seat beside its send's, named by the
//! message; and said again by a retry of it.

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::machine::Decision;
use munus_kernel::shape::rules::Bound;
use munus_kernel::shape::seats::{Seat, Waking};
use munus_kernel::shape::task::{Deferral, Wake};

use super::{card, owing, passed, registration, woken};
use crate::saying::acts::{one, send};
use crate::saying::world::World;
use crate::talk::{lined, made, seat};

/// `who`'s act under the id `id`, as its agent's seat, saying `id`.
fn act(who: &str, id: &str, stated: Stated) -> Made {
    made(who, Some(seat("agent", who)), id, stated)
}

/// `who`'s message under the id `id` to `to`'s agent's seat about `task-1`, named as a task,
/// asking for no wake.
fn says(who: &str, to: &str, id: &str) -> Made {
    let stated = Send {
        about: Some(Topic::Task(one())),
        content: Digest(id.to_owned()),
        ..send(&seat("agent", to), Vec::new())
    };
    act(who, id, Stated::Send(stated))
}

/// `made`, a send, asking for a wake.
fn asking(mut made: Made) -> Made {
    if let Stated::Send(send) = &mut made.stated {
        send.wake = true;
    }
    made
}

/// What `made`, decided at `now`, says on its receipt of its wake; none where it owes none.
fn decided(world: &mut World, made: &Made, now: u64) -> Option<Decision> {
    world.now = Time(now);
    match world.decided(made) {
        Ok(Ok(verdict)) => verdict.receipt.and_then(|receipt| receipt.wake),
        other => panic!("{:?} came to {other:?}", made.id),
    }
}

/// What a receipt says of `wake`.
const fn told(wake: &Wake) -> Decision {
    match wake {
        Wake::Granted(_) | Wake::Ended => Decision::Granted,
        Wake::Folded => Decision::Folded,
        Wake::Deferred(why) => Decision::Deferred(*why),
    }
}

/// The wakes `task-1` keeps, in the order they came: what names each, what was decided of it, and
/// the seat it is owed at while it is owed, which that address keeps.
fn kept(world: &World) -> Vec<(Id, Decision, Option<Seat>)> {
    let owing = owing(world);
    let found = world.task(&one()).expect("task-1");
    (task::history(found).wakes.iter())
        .map(|arrival| {
            let owed = (owing.iter())
                .find(|(of, _)| *of == arrival.of)
                .map(|(_, to)| to.clone());
            (arrival.of.clone(), told(&arrival.wake), owed)
        })
        .collect()
}

/// The messages that joined `task-1`, in order.
fn joined(world: &World) -> Vec<Id> {
    task::history(world.task(&one()).expect("task-1"))
        .joined
        .clone()
}

/// Each message that joins a task owes a wake of its own, decided as a send's is, owed at the seat it
/// is sent to and named by the message; a retry of each says what was decided for it.
///
/// Scenario: bo's card says arrivals wake bo, a door serves bo, under 12 wakes a day and a fold of 900
/// seconds. ana sends bo `task-1` at 0 under `s1`, which bo's door answers `ok` at 10; at 100, inside
/// the fold, she says on it under `a1`, whose call is answered at 910, the fold's end; at 1810, a whole
/// fold after that, under `a2`. Then each of the three is sent again, the last first (§4.3; §8.1, step
/// 2; §8.4, rule 7).
///
/// Expected behavior:
/// - the receipts say granted, folded and granted;
/// - `task-1` keeps three decisions, named by `task-1` and by each message that joined it, and `a2`'s
///   wake alone is owed still, at bo;
/// - each retry says again what was decided for its own, and changes nothing.
#[test]
fn each_message_that_joins_a_task_owes_a_wake_of_its_own_which_a_retry_says_again() {
    let mut world = woken(Waking::OnArrival, 12, 900);
    let door = registration(&world, "bo");
    world.doors.push(door);
    let sent = act(
        "ana",
        "s1",
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    let said = [says("ana", "bo", "a1"), says("ana", "bo", "a2")];

    let opened = decided(&mut world, &sent, 0);
    world.now = Time(10);
    let first = passed(&mut world);
    let inside = decided(&mut world, &said[0], 100);
    world.now = Time(910);
    let second = passed(&mut world);
    let after = decided(&mut world, &said[1], 1810);
    let before = world.state.clone();
    let again = [
        decided(&mut world, &said[1], 1820),
        decided(&mut world, &said[0], 1820),
        decided(&mut world, &sent, 1820),
    ];

    let (granted, folded) = (Some(Decision::Granted), Some(Decision::Folded));
    assert_eq!((first, second), (true, true));
    assert_eq!([opened, inside, after], [granted, folded, granted]);
    let messages = joined(&world);
    assert_eq!(
        kept(&world),
        [
            (one(), Decision::Granted, None),
            (messages[0].clone(), Decision::Folded, None),
            (
                messages[1].clone(),
                Decision::Granted,
                Some(seat("agent", "bo"))
            ),
        ]
    );
    assert_eq!(again, [granted, folded, granted]);
    assert_eq!(world.state, before);
}

/// A message from the task's holder to its sender owes a wake at the sender's seat, under the
/// sender's card, not the holder's.
///
/// Scenario: ana's card and bo's say different things. In the first world, ana's says arrivals
/// wake ana, and bo's that bo may not be woken; in the second, the reverse. In each, ana sends bo
/// `task-1` asking no wake, bo takes it, and says on it to ana, asking none (§4.3; §8.4, rule 7).
///
/// Expected behavior:
/// - in the first world, ana's send owes no wake, and bo's message is granted one, owed at ana's
///   seat and named by the message;
/// - in the second, ana's send is granted one, owed at bo's seat, and bo's message owes none.
#[test]
fn a_holder_s_message_owes_its_sender_a_wake_under_the_sender_s_card() {
    let ways = [
        (Waking::OnArrival, Waking::Not),
        (Waking::Not, Waking::OnArrival),
    ];
    let mut came = Vec::new();
    for (ana, bo) in ways {
        let mut world = woken(bo, 12, 900);
        let registration = registration(&world, "ana");
        world.state.cards.insert(registration, card(ana));
        let sent = act(
            "ana",
            "s1",
            Stated::Send(send(&seat("agent", "bo"), Vec::new())),
        );
        let opened = decided(&mut world, &sent, 0);
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(one())),
        );
        let answered = decided(&mut world, &says("bo", "ana", "b1"), 10);
        came.push((opened, answered, kept(&world), joined(&world)));
    }

    let [(none, granted, first, messages), (sent, nothing, second, _)] = came.as_slice() else {
        panic!("{came:?}");
    };
    assert_eq!((*none, *granted), (None, Some(Decision::Granted)));
    assert_eq!(
        first,
        &[(
            messages[0].clone(),
            Decision::Granted,
            Some(seat("agent", "ana"))
        )]
    );
    assert_eq!((*sent, *nothing), (Some(Decision::Granted), None));
    assert_eq!(
        second,
        &[(one(), Decision::Granted, Some(seat("agent", "bo")))]
    );
}

/// A message that joins a task and asks for a wake where the card at its address says what runs
/// there may not be woken is deferred by the card, as a send's would be, and is admitted.
///
/// Scenario: bo's card says bo may not be woken; ana sends bo `task-1` asking no wake, then says
/// on it asking for one (§8.4, rule 7).
///
/// Expected behavior:
/// - the message is admitted, its receipt says deferred by the card, and `task-1` keeps that,
///   named by the message.
#[test]
fn a_message_that_joins_and_asks_where_the_card_forbids_is_deferred_by_the_card() {
    let mut world = woken(Waking::Not, 12, 900);
    let sent = act(
        "ana",
        "s1",
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    decided(&mut world, &sent, 0);

    let asked = decided(&mut world, &asking(says("ana", "bo", "a1")), 10);

    let card = Decision::Deferred(Deferral::Card);
    assert_eq!(asked, Some(card));
    assert_eq!(kept(&world), [(joined(&world)[0].clone(), card, None)]);
}

/// A message's wake counts against the guard on wakes as a send's does, once a door answers its call:
/// against the line on an address's wakes of a day, and against its author's share of that line.
///
/// Scenario: bo's card says bo may be woken when asked, under no fold, and bo's door answers each call
/// `ok` at once. In the first world, under a
/// line of 2 wakes a day and no share, ana sends bo `task-1` asking for a wake, says on it asking
/// for one too, and then cy sends bo a task asking for one. In the second, under a line of 4 and a
/// share of one half, ana sends bo `task-1` asking for a wake, says on it asking for one, and sends
/// bo another task asking for one (§6.7, the rows `wakes` and `wakes share`; §8.4, rule 7).
///
/// Expected behavior:
/// - in the first, ana's two wakes are granted, and cy's is deferred by the guard;
/// - in the second, ana's two are granted, and her third is deferred by her share.
#[test]
fn a_message_s_wake_counts_against_the_line_on_wakes_and_its_author_s_share() {
    let to = seat("agent", "bo");
    let sent = |who: &str, id: &str| {
        let stated = Send {
            content: Digest(id.to_owned()),
            ..send(&to, Vec::new())
        };
        asking(act(who, id, Stated::Send(stated)))
    };
    let mut lined_alone = woken(Waking::WhenAsked, 2, 0);
    lined_alone.lines = vec![
        lined("wakes", Bound::Count(2)),
        lined("fold", Bound::Length(Time(0))),
    ];
    let mut shared = woken(Waking::WhenAsked, 4, 0);
    let answered = |world: &mut World, last: Made| {
        let door = registration(world, "bo");
        world.doors.push(door);
        let acts = [sent("ana", "s1"), asking(says("ana", "bo", "a1")), last];
        [0, 1, 2].map(|n| {
            let came = decided(world, &acts[n], 10 * n as u64);
            passed(world);
            came
        })
    };

    let line = answered(&mut lined_alone, sent("cy", "c1"));
    let share = answered(&mut shared, sent("ana", "s2"));

    let granted = Some(Decision::Granted);
    let by = |why| Some(Decision::Deferred(why));
    assert_eq!(line, [granted, granted, by(Deferral::Guard)]);
    assert_eq!(share, [granted, granted, by(Deferral::Share)]);
}
