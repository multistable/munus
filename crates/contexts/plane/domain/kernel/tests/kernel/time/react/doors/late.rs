// SPDX-License-Identifier: Apache-2.0
//! A reply at the door of a registration that has since ended (§8.4, rules 2 and 9): the key its
//! task leaves is keyed again at the door that serves it now, by that door's own attempts.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::doors::open::Open;
use munus_kernel::doors::reply::Receive;
use munus_kernel::saying::task;
use munus_kernel::seats::door::{Opening, Replying};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::hand::{Carries, Reply};
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::Seat;

use super::waiting::{numbered, registered};
use crate::saying::acts::{AGENTS, send};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// `bo`'s own seat.
fn bo() -> Seat {
    seat("agent", "bo")
}

/// Opens a door on bo's registration of his seat, with one hand at once and a wait of `wait`
/// seconds; the registration.
fn opened(world: &mut World, wait: u64) -> Id {
    let registration = registered(world, "bo", &bo());
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: Some(Time(wait)),
        at_once: None,
    };
    let heard = world.signal::<Open>(&opening).expect("a door that rings");
    assert!(matches!(heard.kept, Ok(Some(_))), "{heard:?}");
    registration
}

/// A task behind the one a late reply ends falls due at the door that serves its key now, once that
/// door's next attempt there does.
///
/// Scenario: ana sends bo two tasks. His door, whose wait is 300, is rung the first at 0; he ends
/// his registration, takes his seat again and opens a door whose wait is 30, which is rung it too
/// and lets its wait run out at 30. At 40 the former door says `refused`.
///
/// Expected behavior:
/// - before the reply the second task holds no time of its own; after it, it holds 90, a minute
///   after the new door's bell ran out.
#[test]
fn a_late_reply_at_an_ended_registration_s_door_leaves_the_next_task_due_at_the_new_one() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let before = opened(&mut world, 300);
    for n in 1..=2 {
        let mut stated = send(&bo(), Vec::new());
        stated.content = Digest(format!("x {n}"));
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    world.react().expect("a pass");
    let hand = world.state.hands[&before].outstanding[0].id.clone();
    let release = Release {
        hold: before.clone(),
    };
    world.must("bo", Some(bo()), Stated::Release(Releasing::Hold(release)));
    let take = Take {
        seat: bo(),
        incarnation: None,
    };
    world.must("bo", None, Stated::Take(Taking::Seat(take)));
    opened(&mut world, 30);
    for now in [0, 30] {
        world.now = Time(now);
        world.react().expect("a pass");
    }
    let next = |world: &World| {
        let second = world.task(&numbered(2)).expect("a task");
        task::history(second).hands.next
    };
    world.now = Time(40);
    let behind = next(&world);
    let replied = world.replied::<Receive>(&Replying {
        door: before,
        hand,
        task: numbered(1),
        answer: Some(Reply::Refused),
    });

    assert_eq!(replied.entries.len(), 1);
    assert_eq!([behind, next(&world)], [None, Some(Time(90))]);
}
