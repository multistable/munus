// SPDX-License-Identifier: Apache-2.0
//! A start on a store whose plane stopped between keeping a door and having the addresses under it
//! looked at (§8.4, rule 7): the next start has each looked at once. Each journey's test names the
//! invariants it holds, in the kit's words.

use kernel::doors::open::Open;
use kernel::seats::door::Opening;
use kernel::shape::hand::Carries;
use kernel::shape::parties::Credential;
use store_suite::Point as Lost;

use super::{asked, bo_world, calls};
use crate::space::{agent, answered, name, principal, take};

/// A wake owed under a door that was kept, and whose addresses were not looked at since the plane
/// stopped, is called once a plane starts again; with no start, it is not.
///
/// Holds `nothing-lost`.
///
/// Scenario: bo is registered, with a card saying what runs at its door is woken when asked, and no
/// door; ana sends bo a task asking for a wake at 0, bo takes it, and the courier passes; at 5 bo opens
/// its door, and the store keeps the door but its answer is lost, so that the opening ends there; the
/// courier passes at 6; then another machine starts on the store at 7, and the courier passes.
///
/// Expected behavior:
/// - the opening ends in an error, and the pass at 6 calls nothing;
/// - after the start, the pass at 7 records call 1; a second start and a pass call nothing more.
#[test]
fn a_wake_under_a_door_kept_as_the_plane_stopped_is_called_after_the_next_start() {
    let (mut world, bo) = bo_world("wakes-started");
    let (task, _) = asked(&mut world, agent("bo"), "are you there?");
    world.act("bo", Some(agent("bo")), take(&task.0)).unwrap();
    calls(&world, &[0]);
    world.at(5);
    let opening = Opening {
        credential: Credential("bo".to_owned()),
        registration: bo,
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let ended = answered(world.machine.signal::<Open>(&principal("bo"), &opening));
    let before = calls(&world, &[6]);
    world.machine = world.restarted();
    world.at(7);
    answered(world.machine.started()).unwrap();
    let started = calls(&world, &[7]);
    answered(world.machine.started()).unwrap();
    let again = calls(&world, &[8]);

    assert!(ended.is_err(), "{ended:?}");
    assert_eq!(
        (before, started, again),
        (vec![None], vec![Some(1)], vec![None])
    );
}
