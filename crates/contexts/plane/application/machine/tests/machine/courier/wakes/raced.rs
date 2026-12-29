// SPDX-License-Identifier: Apache-2.0
//! A wake asked while a door is opened over its address, or while a card there changes, through two
//! machines on one store (§8.4, rule 7): what one decided from no door, or from a card, never waits
//! past the door or the card that the other keeps meanwhile; what is answered where the registration
//! ends there meanwhile; and what the look after a door or a card costs. Each journey's test names
//! the invariants it holds, in the kit's words.

use kernel::acts::{Releasing, Stated};
use kernel::doors::open::{Describe, Open};
use kernel::seats::door::{Carding, Opening};
use kernel::seats::end::Release;
use kernel::shape::hand::Carries;
use kernel::shape::ledger::{Id, Signal, Time};
use kernel::shape::machine::Decision;
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Card, Waking};
use kernel::shape::task::Deferral;
use munus_machine::Admission;
use store::Beside;

use super::super::doors::registered;
use super::{asked, bo_world, calls, carded, carded_as, opened};
use crate::moving::Point;
use crate::space::{World, agent, answered, made, name, principal, register, send, space};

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

/// The opening of a door on `bo`'s `registration`, with a wait of `wait` seconds.
fn door_of(registration: &Id, wait: u64) -> Opening {
    Opening {
        credential: Credential("bo".to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: Some(Time(wait)),
        at_once: None,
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

/// A door opened, or a card kept, as its registration ends on another machine is refused as one of a
/// registration that has ended, though the value is kept: it was kept before the second decision,
/// which finds the registration ended.
///
/// Scenario: bo's registration has no door and says it may be woken; bo opens its door in one world, and
/// in another says it may not be woken; before the value is kept, another machine on the same store lands
/// bo's release of the registration.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - the door stands kept, and the card is the one said last.
#[test]
fn a_door_or_a_card_kept_as_its_registration_ends_elsewhere_is_refused_though_it_stands() {
    let ending = |place: &str| {
        let (world, bo) = bo_world(place);
        let (another, hold) = (world.another(), bo.clone());
        world.machine.store().arm(Point::Keep, move || {
            let ended = Stated::Release(Releasing::Hold(Release { hold }));
            let ending = made("bo", Some(agent("bo")), "another's release", ended);
            let came = answered(another.admit(&principal("bo"), &ending, b""));
            assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
        });
        (world, bo)
    };
    let stands = |world: &World, signal, about: &Id| {
        answered(world.machine.store().signal(&space(), signal, about)).unwrap()
    };

    let (doored, bo) = ending("wakes-raced-ended-door");
    let opening = door_of(&bo, 30);
    let opened = answered(doored.machine.signal::<Open>(&principal("bo"), &opening)).unwrap();
    let door = stands(&doored, Signal::Door, &bo);
    let (carded, bo) = ending("wakes-raced-ended-card");
    let before = stands(&carded, Signal::Card, &bo);
    let no = card_of(&bo, Waking::Not);
    let said = answered(carded.machine.signal::<Describe>(&principal("bo"), &no)).unwrap();
    let after = stands(&carded, Signal::Card, &bo);

    let codes = [opened.kept, said.kept].map(|kept| kept.map(|_| ()).map_err(|why| why.code.0));
    assert_eq!(codes, [(); 2].map(|()| Err("not_holder".to_owned())));
    assert!(door.is_some());
    assert_ne!(before.map(|kept| kept.value), after.map(|kept| kept.value));
}

/// A door or a card that is not the one that stood pays one read of the store more than one said again as
/// it stands, which pays for no look after it.
///
/// Scenario: cy's registration, which has neither, opens a door, opens it again as it stands, and opens it
/// with another wait; and it gives a card that says it is woken when asked, gives it again, and gives one
/// that says each arrival wakes it.
///
/// Expected behavior:
/// - of the three, the first and the last each read the store once more than the second.
#[test]
fn a_door_or_a_card_said_again_as_it_stands_pays_for_no_look_after_it() {
    let (mut world, _) = bo_world("wakes-raced-reads");
    let cy = registered(world.act("cy", None, register("cy")));
    let reads = |saying: &dyn Fn()| {
        let before = world.machine.store().reads();
        saying();
        world.machine.store().reads() - before
    };
    let opens = |wait| {
        let opening = Opening {
            credential: Credential("cy".to_owned()),
            ..door_of(&cy, wait)
        };
        let heard = answered(world.machine.signal::<Open>(&principal("cy"), &opening));
        assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    };

    let doors = [30, 30, 60].map(|wait| reads(&|| opens(wait)));
    let cards = [Waking::WhenAsked, Waking::WhenAsked, Waking::OnArrival]
        .map(|waking| reads(&|| carded_as(&world, "cy", &cy, waking)));

    for [first, again, changed] in [doors, cards] {
        assert_eq!([first, changed], [again + 1; 2], "{doors:?}, {cards:?}");
    }
}
