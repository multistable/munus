// SPDX-License-Identifier: Apache-2.0
//! A door opened again on its registration (§8.4, rules 2 and 4): it stands in place of the one
//! before, so how many hands it has at once is what it says now, for the bells already out as for
//! the next; and what the door has done stays, since a door lasts across its registration's new
//! starts: a bell out is not rung again, an unanswered key keeps its schedule, the door stays
//! unreached, and a key where it said `gone` stays retired.

use kernel::doors::open::Open;
use kernel::project::{Seen, Thing};
use kernel::shape::hand::{Hands, Reply};
use kernel::shape::ledger::Id;
use wire::Text;

use super::super::answered::reply;
use super::super::doors::at;
use super::back::{bells, rung};
use super::{opened_at, opening, passes_at, registered_world, sent};
use crate::moving::Point;
use crate::space::{World, answered, principal};

/// The space `name`, whose runtime opened its door with `at_once` hands at once; and its
/// registration.
fn door_world(name: &str, at_once: u32) -> (World, Id) {
    let (world, registration) = registered_world(name);
    opened_at(&world, "runtime", &registration, at_once);
    (world, registration)
}

/// The tasks ana sends, one to each of `points`.
fn work(world: &mut World, points: &[&str]) -> Vec<Id> {
    (points.iter())
        .map(|point| sent(world, at(point), "work"))
        .collect()
}

/// The hands at the runtime's door, as its registrant reads them.
fn hands(world: &World, registration: &Id) -> Hands {
    match world.read("runtime", at("run"), Thing::Door(registration.clone())) {
        Ok(Seen::Door { hands, .. }) => hands,
        other => panic!("the door did not read: {other:?}"),
    }
}

/// Since when the courier has something to do, as the space's owner reads its health; none where
/// it has nothing.
pub(super) fn behind_since(world: &World) -> Option<u64> {
    let health = answered(world.machine.health(&Text::new("owner").unwrap())).unwrap();
    health.unwrap().courier.oldest_due.map(|due| due.get())
}

/// A task that waits for a door's room is rung as soon as the door is opened again with more,
/// whether it was sent before the opening or after it.
///
/// Scenario: a door of one hand at once, rung for one task at 0, and of three rung for three; ana
/// sends a task to another key, and at 5 the door is opened again with one hand more, or first with
/// fewer and then with more. The courier passes at 5. In another space ana sends the task after the
/// opening.
///
/// Expected behavior:
/// - the task that waits is rung at 5, alone.
#[test]
fn a_task_that_waits_is_rung_once_its_door_is_opened_again_with_more_room() {
    let cases = [(1, vec![2]), (3, vec![4]), (3, vec![1, 4])];
    for (case, (first, then)) in cases.iter().enumerate() {
        let came = [false, true].map(|after| {
            let (mut world, registration) = door_world(&format!("more-{case}-{after}"), *first);
            let keys = ["run/k1", "run/k2", "run/k3"];
            work(&mut world, &keys[..usize::try_from(*first).unwrap()]);
            assert_eq!(bells(&world, 0).len(), usize::try_from(*first).unwrap());
            let mut waits = Vec::new();
            if !after {
                waits = work(&mut world, &["run/new"]);
                assert_eq!(rung(&world, 4), []);
            }
            world.at(5);
            for at_once in then {
                opened_at(&world, "runtime", &registration, *at_once);
            }
            if after {
                waits = work(&mut world, &["run/new"]);
            }
            rung(&world, 5) == waits
        });

        assert_eq!(came, [true, true], "{first} at once, then {then:?}");
    }
}

/// A door opened again with less room hands nothing more until fewer bells than that are out, and
/// meanwhile nothing there is due: the courier does not pass the space, and its owner does not read
/// that the courier is behind.
///
/// Scenario: a door of three hands at once, with two bells out since 0; ana sends a task to a third
/// key before the door is opened again at 5 with one hand at once, before the courier passes, or
/// after it. The courier is called at 5, 10 and 20; then the door answers one bell, and the other.
///
/// Expected behavior:
/// - no call of the courier passes the space at 5, 10 or 20, or once one bell is answered, and at
///   none of those times does the courier read as behind;
/// - the task is rung once both bells are answered.
#[test]
fn a_door_opened_again_with_less_room_is_due_only_once_it_has_room() {
    let came = [false, true].map(|after| {
        let (mut world, registration) = door_world(&format!("less-{after}"), 3);
        work(&mut world, &["run/k1", "run/k2"]);
        let out = bells(&world, 0);
        world.at(5);
        let before = (!after).then(|| work(&mut world, &["run/new"]));
        opened_at(&world, "runtime", &registration, 1);
        let new = before.unwrap_or_else(|| work(&mut world, &["run/new"]));
        let mut quiet: Vec<(usize, Option<u64>)> = [5, 10, 20]
            .map(|now| (passes_at(&world, now), behind_since(&world)))
            .to_vec();
        world.at(21);
        reply(&world, &registration, &out[0], Reply::Taken);
        quiet.push((passes_at(&world, 21), behind_since(&world)));
        reply(&world, &registration, &out[1], Reply::Taken);
        (out.len(), quiet, rung(&world, 22) == new)
    });

    assert_eq!(
        came,
        [(2, vec![(0, None); 4], true), (2, vec![(0, None); 4], true)]
    );
}

/// A bell out when a door is opened again stays out: it is not rung again, its reply counts, and
/// where none comes it is tried again on its key's schedule, as the attempt after it.
///
/// Scenario: a door of two hands at once rings two tasks at 0, and is opened again at 5 with one,
/// two or three. The courier passes at 5; the door answers the first bell at 6; the second runs out
/// at 30, and the courier passes at 31, at 89 and at 90.
///
/// Expected behavior:
/// - each time, the same two bells are out after the opening, and no other is rung;
/// - the reply ends the first; the second is rung again at 90, as attempt 2, and not before.
#[test]
fn a_bell_out_stays_out_when_its_door_is_opened_again() {
    let came = [1, 2, 3].map(|then| {
        let (mut world, registration) = door_world(&format!("kept-{then}"), 2);
        let tasks = work(&mut world, &["run/k1", "run/k2"]);
        let out = bells(&world, 0);
        world.at(5);
        opened_at(&world, "runtime", &registration, then);
        let again = bells(&world, 5).len();
        let ids = |hands: Hands| -> Vec<Id> {
            (hands.outstanding.into_iter())
                .map(|hand| hand.id)
                .collect()
        };
        let stands = ids(hands(&world, &registration)) == [out[0].id.clone(), out[1].id.clone()];
        world.at(6);
        reply(&world, &registration, &out[0], Reply::Taken);
        let left = ids(hands(&world, &registration)) == [out[1].id.clone()];
        let quiet = [31, 89].map(|now| bells(&world, now).len());
        let next: Vec<(bool, u32)> = (bells(&world, 90).into_iter())
            .map(|bell| (bell.task == tasks[1], bell.attempt))
            .collect();
        (again, stands, left, quiet, next)
    });

    assert_eq!(
        came,
        [1, 2, 3].map(|_| (0, true, true, [0, 0], vec![(true, 2)]))
    );
}

/// A door that stopped answering stays unreached when it is opened again, and a key where it said
/// `gone` stays retired: only a reply says the door is reached, and `gone` holds for as long as the
/// registration lasts.
///
/// Scenario: a door of one hand at once is rung for a task at 0 and does not answer, so that its
/// wait runs out by 31; it is opened again. In another space it answers `gone` to the bell, is
/// opened again, and ana sends another task to that key and one to another.
///
/// Expected behavior:
/// - the first door reads as unreached before the opening and after it;
/// - the second rings the task at the other key alone.
#[test]
fn a_door_opened_again_stays_unreached_and_its_gone_keys_stay_retired() {
    let (mut world, registration) = door_world("stays-unreached", 1);
    work(&mut world, &["run/k1"]);
    assert_eq!((bells(&world, 0).len(), bells(&world, 31).len()), (1, 0));
    let before = hands(&world, &registration).unreached;
    opened_at(&world, "runtime", &registration, 1);
    let unreached = [before, hands(&world, &registration).unreached];

    let (mut world, registration) = door_world("stays-gone", 1);
    work(&mut world, &["run/k1"]);
    let out = bells(&world, 0);
    reply(&world, &registration, &out[0], Reply::Gone);
    opened_at(&world, "runtime", &registration, 1);
    let sent = work(&mut world, &["run/k1", "run/k2"]);

    assert_eq!(unreached, [true, true]);
    assert_eq!(rung(&world, 1), [sent[1].clone()]);
}

/// A task sent while another server on the same store opens the door again is rung by the room the
/// door has now: the send, decided on the door before, is decided again before it lands.
///
/// Scenario: two machines on one store, as two servers hold it; a door of one hand at once, its bell
/// out since 0. At 5 ana sends a task to another key through the first, and before that send lands
/// the runtime opens the door again through the second, with two hands at once. The courier passes.
///
/// Expected behavior:
/// - the task is rung at 5, with the first bell still out.
#[test]
fn a_task_sent_as_another_server_opens_its_door_again_is_rung_by_the_room_it_has_now() {
    let (mut world, registration) = door_world("two-servers", 1);
    work(&mut world, &["run/k1"]);
    assert_eq!(bells(&world, 0).len(), 1);
    world.at(5);
    let (another, again) = (world.another(), opening("runtime", &registration, 2));
    (world.machine.store()).arm(Point::Commit, move || {
        let heard = answered(another.signal::<Open>(&principal("runtime"), &again));
        assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    });
    let sent = work(&mut world, &["run/k2"]);

    assert_eq!(rung(&world, 5), sent);
    assert_eq!(hands(&world, &registration).outstanding.len(), 2);
}

/// A bell that runs out at a door opened again with less room leaves nothing due there while the
/// bells still out fill the door: a pass that ends one reads the room of the door open now.
///
/// Scenario: a door of two hands at once is rung a task at 0 and another at 10, and a third waits
/// for its room; at 15 the door is opened again with one hand at once, and nothing moves there
/// until the first bell's wait of 30 seconds runs out. The courier passes at 30, is called at 31
/// and at 35, and passes at 40.
///
/// Expected behavior:
/// - no bell at 30, and no call passes the space at 31 or at 35, which reads as behind at neither;
/// - the third task is rung at 40, once the second bell ran out.
#[test]
fn a_bell_that_runs_out_leaves_nothing_due_at_a_door_the_others_fill() {
    let (mut world, registration) = door_world("ran-out", 2);
    work(&mut world, &["run/k1"]);
    let first = rung(&world, 0).len();
    world.at(10);
    work(&mut world, &["run/k2"]);
    let second = rung(&world, 10).len();
    let third = work(&mut world, &["run/k3"]);
    world.at(15);
    opened_at(&world, "runtime", &registration, 1);
    let after = rung(&world, 30);
    let quiet = [31, 35].map(|now| (passes_at(&world, now), behind_since(&world)));

    assert_eq!((first, second, after), (1, 1, vec![]));
    assert_eq!(quiet, [(0, None); 2]);
    assert_eq!(rung(&world, 40), third);
}
