// SPDX-License-Identifier: Apache-2.0
//! The room of a door opened again on its registration (§8.4, rules 2 and 4): it is what the door
//! open now says, whatever the door said when a hand outstanding was made; so the door is due at
//! once for what its queue holds where it has room by that, and else once a hand runs out.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::doors::open::Open;
use munus_kernel::ledger::state::run_out;
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::door::Opening;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::hand::Carries;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::Match;

use super::waiting::numbered;
use crate::saying::acts::{AGENTS, send};
use crate::saying::world::World;
use crate::talk::{declaration, live_hold, name, seat};

/// Opens `registration`'s door at the world's time, with `at_once` hands at once and a wait of 30
/// seconds.
pub(super) fn opened(world: &mut World, registration: &Id, at_once: u32) {
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: Some(Time(30)),
        at_once: Some(at_once),
    };
    let heard = world.signal::<Open>(&opening).expect("a door that rings");
    assert!(matches!(heard.kept, Ok(Some(_))), "{heard:?}");
}

/// Sends a task of ana's to `desk/run/<key>`.
pub(super) fn sends(world: &mut World, key: u32) {
    let to = seat("desk", &format!("run/{key}"));
    let ana = Some(seat("agent", "ana"));
    world.must("ana", ana, Stated::Send(send(&to, Vec::new())));
}

/// A world in which bo has registered `desk/run`, which covers every key under it; and the
/// registration.
pub(super) fn desk() -> (World, Id) {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let desk = Rule::Role {
        name: name("desk"),
        declaration: Declaration {
            matching: Some(Match::Prefix),
            ..declaration()
        },
    };
    world.must("owner", None, Stated::Rule(desk));
    let take = Take {
        seat: seat("desk", "run"),
        incarnation: None,
    };
    let landed = world.must("bo", None, Stated::Take(Taking::Seat(take)));
    let registration = (landed.facts.iter().find_map(live_hold)).expect("a registration");
    (world, registration)
}

/// The world of [`desk`], in which the registration has a door of three hands at once, with two out
/// since 0, each for a task of its own; and the registration.
fn busy() -> (World, Id) {
    let (mut world, registration) = desk();
    opened(&mut world, &registration, 3);
    sends(&mut world, 1);
    sends(&mut world, 2);
    world.react().expect("a pass");
    (world, registration)
}

/// The tasks out at `registration`'s door.
pub(super) fn out(world: &World, registration: &Id) -> Vec<Id> {
    (world.state.hands.get(registration).into_iter())
        .flat_map(|hands| &hands.outstanding)
        .map(|hand| hand.task.clone())
        .collect()
}

/// A door is due at once for a task its queue holds as soon as it is opened again with room for it,
/// and not while it has none, whatever it had at once when the hands outstanding were made.
///
/// Scenario: bo's door of three hands at once has two out since 0, to run out at 30. At 5 it is
/// opened again with one at once, and ana sends a third task to another key; it is opened again with
/// three at once at 10, with two at 11, and with three at 12, when the courier passes.
///
/// Expected behavior:
/// - the door is due at 10, and not at 5 or at 11;
/// - the same two tasks are out until the pass, which hands the third beside them.
#[test]
fn a_door_opened_again_is_due_for_its_queue_by_the_room_it_has_now() {
    let (mut world, door) = busy();
    world.now = Time(5);
    opened(&mut world, &door, 1);
    sends(&mut world, 3);
    let mut due = vec![!run_out(&world.state, Time(5)).is_empty()];
    for (now, at_once) in [(10, 3), (11, 2)] {
        world.now = Time(now);
        opened(&mut world, &door, at_once);
        due.push(!run_out(&world.state, Time(now)).is_empty());
    }
    let before = out(&world, &door);
    world.now = Time(12);
    opened(&mut world, &door, 3);
    world.react().expect("a pass");

    assert_eq!(due, [false, true, false]);
    assert_eq!(before, [1, 2].map(numbered));
    assert_eq!(out(&world, &door), [1, 2, 3].map(numbered));
}
