// SPDX-License-Identifier: Apache-2.0
//! A wake asked while a door is opened over its address, or while a card there changes, through two
//! machines on one store (§8.4, rule 7): what one decided from no door, or from a card, never waits
//! past the door or the card that the other keeps meanwhile. Each journey's test names the
//! invariants it holds, in the kit's words.

use kernel::acts::Stated;
use kernel::doors::open::Describe;
use kernel::seats::door::Carding;
use kernel::shape::ledger::Id;
use kernel::shape::machine::Decision;
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Card, Waking};
use kernel::shape::task::Deferral;
use munus_machine::Admission;

use super::{asked, bo_world, calls, carded, opened};
use crate::moving::Point;
use crate::space::{agent, answered, made, principal, send};

/// The card of `bo`'s `registration` that says what runs at its door is woken as `waking` says.
fn card_of(registration: &Id, waking: Waking) -> Carding {
    Carding {
        credential: Credential("bo".to_owned()),
        registration: registration.clone(),
        card: Card {
            repeat_safe: false,
            shared_state: false,
            wait: None,
            waking,
        },
    }
}

/// `ana`'s send to `bo` that asks for a wake.
fn asking() -> Stated {
    let Stated::Send(mut stated) = send(agent("bo"), "are you there?") else {
        panic!("a send");
    };
    stated.wake = true;
    Stated::Send(stated)
}

/// A task sent, and a wake asked, between a door's reads and its keep are brought due by that door:
/// the send found no door and the opening found nothing owed, and the opening is decided again.
///
/// Holds `nothing-lost`.
///
/// Scenario: bo is registered, with a card saying what runs at its door is woken when asked, and no
/// door; bo opens its door at 0, and before the door is kept another machine on the same store lands
/// ana's send to bo, which asks for a wake; the courier passes at 0.
///
/// Expected behavior:
/// - the send lands;
/// - the pass at 0 records call 1 of the wake, and rings bo's door for the task.
#[test]
fn a_wake_asked_between_a_door_s_reads_and_its_keep_is_called_at_that_door() {
    let (world, bo) = bo_world("wakes-raced-door");
    let another = world.another();
    let (told, heard) = std::sync::mpsc::channel();
    world.machine.store().arm(Point::Keep, move || {
        let sending = made("ana", Some(agent("ana")), "another's send", asking());
        let came = answered(another.admit(&principal("ana"), &sending, b"are you there?"));
        told.send(matches!(came, Ok(Admission::Landed { .. })))
            .unwrap();
    });

    opened(&world, "bo", &bo);
    let pass = world.react().unwrap();

    assert!(heard.recv().unwrap());
    assert_eq!((pass.calls().len(), pass.bells().len()), (1, 1), "{pass:?}");
}

/// A wake owed, and put off by a card that says no, between another card's reads and its keep, is
/// brought due by that other card.
///
/// Holds `nothing-lost`.
///
/// Scenario: bo's door is open and its card says what runs there is woken when asked; bo says so again
/// at 0, and before that card reads the one that stands, another machine lands ana's send to bo, which
/// asks for a wake, keeps a card of bo's saying not to be woken, and passes; then the courier passes
/// at 0.
///
/// Expected behavior:
/// - the pass between holds the wake, and calls nothing;
/// - the pass at 0 records call 1.
#[test]
fn a_wake_put_off_by_a_card_between_another_s_reads_and_its_keep_is_called_under_the_other() {
    let (world, bo) = bo_world("wakes-raced-card");
    opened(&world, "bo", &bo);
    let another = world.another();
    let (told, heard) = std::sync::mpsc::channel();
    let no = card_of(&bo, Waking::Not);
    world.machine.store().arm(Point::Signal, move || {
        let sending = made("ana", Some(agent("ana")), "another's send", asking());
        answered(another.admit(&principal("ana"), &sending, b"are you there?")).unwrap();
        let carded = answered(another.signal::<Describe>(&principal("bo"), &no));
        assert!(matches!(carded.map(|heard| heard.kept), Ok(Ok(Some(_)))));
        told.send(answered(another.react()).unwrap()).unwrap();
    });

    carded(&world, "bo", &bo);
    let between = heard.recv().unwrap();
    let after = calls(&world, &[0]);

    assert_eq!(between.calls(), [], "{between:?}");
    assert_eq!(after, [Some(1)]);
}

/// A send that asks for a wake is decided again where the card it read changed before its commit: its
/// receipt says what the card that stands says.
///
/// Holds `nothing-lost`.
///
/// Scenario: bo's door is open and its card says what runs there is woken when asked; ana sends bo a
/// task asking for a wake, and before the commit another machine keeps a card of bo's saying not to be
/// woken.
///
/// Expected behavior:
/// - the receipt says the wake is deferred by the card.
#[test]
fn a_wake_asked_while_its_card_changes_is_decided_by_the_card_that_stands() {
    let (mut world, bo) = bo_world("wakes-raced-receipt");
    opened(&world, "bo", &bo);
    let another = world.another();
    let no = card_of(&bo, Waking::Not);
    world.machine.store().arm(Point::Commit, move || {
        let carded = answered(another.signal::<Describe>(&principal("bo"), &no));
        assert!(matches!(carded.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    });

    let (_, decision) = asked(&mut world, agent("bo"), "are you there?");

    assert_eq!(decision, Some(Decision::Deferred(Deferral::Card)));
}
