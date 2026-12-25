// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a registration's door and of its turns when it is not that registration
//! (§8.3, §8.4): nothing, as of an id that names nothing, whether or not the door or the turn is
//! there, so that its read tells it nothing.

use munus_kernel::project::{Project, Thing, unseen};
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::hand::{Carries, Hands};
use munus_kernel::shape::ledger::{Generation, Id, Time};
use munus_kernel::shape::seats::Door;

use super::{read, reading};
use crate::talk::{converse, name};

/// The stop of a reader of a door by another registration than its own.
const ANOTHER_DOOR: &str = "a reader of a door by another registration than its own";

/// The stop of a reader of a turn its registration did not pull.
const ANOTHER_TURN: &str = "a reader of a turn its registration did not pull";

/// A reader of another registration's door or turn stops before it is read, alike whether or not
/// a door is there, by a stop the projection answers as nothing.
///
/// Scenario: in a world where ana's registration, `ana's hold`, has a door, and `hold-404` names
/// none, cy, attending `agent/cy`, reads the door of each, and the turn `u` of `ana's hold`
/// (§8.3, §8.4).
///
/// Expected behavior:
/// - both door reads stop alike, as a reader of a door by another registration than its own;
/// - the turn read stops as a reader of a turn its registration did not pull;
/// - each stop is one that the projection answers as nothing (`unseen`).
#[test]
fn another_registration_s_door_and_turn_read_as_nothing_whether_or_not_they_are_there() {
    let mut world = reading();
    let ana = Id("ana's hold".to_owned());
    let none = Id("hold-404".to_owned());
    world.put::<kind::Door>(
        ana.clone(),
        Some(Door {
            registration: ana.clone(),
            address: name("a door"),
            carries: Carries::Bell,
            wait: Time(30),
            at_once: 1,
        }),
    );
    world.put::<kind::Hands>(ana.clone(), Hands::default());
    world.put::<kind::Door>(none.clone(), None);
    world.put::<kind::Hands>(none.clone(), Hands::default());
    world.put::<kind::Turn>((ana.clone(), Generation(1), name("u")), None);

    let doors = [Thing::Door(ana.clone()), Thing::Door(none)]
        .map(|thing| converse::<Project>(&read("cy", thing), &world).0);
    let turn = Thing::Turn(ana, Generation(1), name("u"));
    let turn = converse::<Project>(&read("cy", turn), &world).0;

    assert_eq!(
        doors,
        [Err(NotBuilt(ANOTHER_DOOR)), Err(NotBuilt(ANOTHER_DOOR))]
    );
    assert_eq!(turn, Err(NotBuilt(ANOTHER_TURN)));
    assert!(unseen(ANOTHER_DOOR));
    assert!(unseen(ANOTHER_TURN));
}
