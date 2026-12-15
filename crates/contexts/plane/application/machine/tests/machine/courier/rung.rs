// SPDX-License-Identifier: Apache-2.0
//! A bell rung through the door's port (§8.4, rules 1 and 2): a door opened as the wire carries
//! one, the bell the machine spells for a pass's hand, the door's reply taken, and a door that
//! gives none leaving the hand outstanding; through a door the test scripts.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use door::{Door, Rang, Ringing, Unrung};
use kernel::shape::hand::{Outstanding, Reply};
use munus_machine::{Heard, Rung, Unreplied};
use wire::{DoorKept, Natural, Signal, Signalled, Text};

use super::blocked::{registered_world, sent};
use super::doors::keyed;
use crate::journey::wait::bells::Bells;
use crate::space::{World, answered};

/// The door's URL.
const URL: &str = "http://door.example/bell";

/// A door that says what its test scripts, and keeps each bell it was rung with: its URL, its
/// bytes and the time it was given.
pub(super) struct Scripted {
    /// What it says.
    says: Rang,
    /// Each bell.
    rung: Mutex<Vec<(String, String, Duration)>>,
}

impl Scripted {
    /// Returns the door that says `says`.
    pub(super) fn saying(says: Rang) -> Self {
        Self {
            says,
            rung: Mutex::new(Vec::new()),
        }
    }

    /// Returns the door that answers `body` with status 200.
    pub(super) fn answering(body: &str) -> Self {
        Self::saying(Rang::Answered(body.as_bytes().to_vec()))
    }

    /// Returns each bell it was rung with.
    pub(super) fn rung(&self) -> Vec<(String, String, Duration)> {
        self.rung.lock().unwrap().clone()
    }
}

impl Door for Scripted {
    fn ring<'a>(&'a self, url: &'a str, bell: &'a str, within: Duration) -> Ringing<'a> {
        self.rung
            .lock()
            .unwrap()
            .push((url.to_owned(), bell.to_owned(), within));
        Box::pin(std::future::ready(self.says.clone()))
    }

    fn admits(&self, url: &str) -> Result<(), String> {
        match url.strip_prefix("http://") {
            Some(_) => Ok(()),
            None => Err("the door's URL is not in `http`".to_owned()),
        }
    }
}

/// Returns a text of the wire.
fn text(value: &str) -> Text {
    Text::new(value).unwrap()
}

/// A world whose runtime's door at [`URL`] was opened as the wire carries one, with a wait of 30
/// seconds, what munus kept of it, and the hand a pass at 0 recorded for a task ana sent there.
fn rung_world(name: &str) -> (World, Heard, Outstanding) {
    let (mut world, registration) = registered_world(name);
    let door = wire::Door::new(
        text(&registration.0),
        text(URL),
        Some(Natural::from(30)),
        None,
    );
    let kept = answered(world.machine.heard(&text("runtime"), &Signal::Door(door))).unwrap();
    sent(&mut world, keyed(0), "first");
    world.at(0);
    let pass = world.react().unwrap();
    let hand = pass.bells().into_iter().next().unwrap();
    (world, kept, hand)
}

/// A door opened as the wire carries one is kept as it stands, and its bell names the hand, the
/// task, its seat, the attempt and the time by which a reply counts; the door's `taken` is taken.
///
/// Scenario: the runtime registered by prefix at `agent/run` opens its door at the URL with a
/// wait of 30 seconds, as the wire's door; ana sends a task to `agent/run/k0`, and the courier
/// passes at 0, recording a hand; the machine rings it through a door that answers
/// `{"reply":"taken"}` (§8.4, rules 1 and 2).
///
/// Expected behavior:
/// - the door is kept at its URL, with a wait of 30, one hand at once, and no task woken;
/// - the door is rung once, at its URL, within the 30 seconds left, with the bell of the hand,
///   the task, `agent/run/k0`, attempt 1, and a reply counting until 30;
/// - the reply is taken: it ends the hand as `taken`, and refuses nothing.
#[test]
fn a_bell_names_its_hand_and_the_door_s_taken_is_taken() {
    let (world, kept, hand) = rung_world("rung-taken");
    let door = Scripted::answering(r#"{"reply":"taken"}"#);

    let rung = answered(world.machine.ring(&door, &hand)).unwrap();

    let registration = hand.door.registration.0.clone();
    let opened = DoorKept::new(
        text(&registration),
        text(URL),
        Natural::from(30),
        Natural::from(1),
        Natural::from(0),
    );
    assert_eq!(kept, Heard::Kept(Signalled::Door(opened)));
    let bell = format!(
        r#"{{"hand":"{}","task":"{}","address":"agent/run/k0","attempt":"1","counts_until":"30"}}"#,
        hand.id.0, hand.task.0
    );
    assert_eq!(
        door.rung(),
        [(URL.to_owned(), bell, Duration::from_secs(30))]
    );
    let Rung::Replied(replied) = rung else {
        panic!("the bell came to {rung:?}");
    };
    assert_eq!(replied.refused, None);
    assert_eq!(
        replied.ended.and_then(|ended| ended.reply),
        Some(Reply::Taken)
    );
}

/// A door that gives no reply records nothing, and the hand stays outstanding: another status, a
/// body that is no reply; and a hand whose time has passed is not rung.
///
/// Scenario: the door's hand recorded at 0; the machine rings it through a door that answers
/// status 500, then one that answers 200 with `{"reply":"later"}`, then one that answers
/// `{"reply":"refused"}`; in a second world, the clock moved to 30, the hand's time, before it is
/// rung (§8.4, rule 2).
///
/// Expected behavior:
/// - the first is no reply for its status, the second a body that is no reply;
/// - the third is still taken, ending the hand as `refused`;
/// - at 30 the hand is late, and its door is never rung.
#[test]
fn a_door_that_gives_no_reply_records_nothing_and_a_late_hand_is_not_rung() {
    let (world, _, hand) = rung_world("rung-unreplied");
    let failed = Scripted::saying(Rang::Unanswered(Unrung::Status(500)));
    let garbled = Scripted::answering(r#"{"reply":"later"}"#);
    let refused = Scripted::answering(r#"{"reply":"refused"}"#);
    let (late_world, _, late_hand) = rung_world("rung-late");
    let late = Scripted::answering(r#"{"reply":"taken"}"#);
    late_world.at(30);

    let rungs = [
        answered(world.machine.ring(&failed, &hand)).unwrap(),
        answered(world.machine.ring(&garbled, &hand)).unwrap(),
    ];
    let last = answered(world.machine.ring(&refused, &hand)).unwrap();
    let too_late = answered(late_world.machine.ring(&late, &late_hand)).unwrap();

    assert_eq!(
        rungs,
        [
            Rung::Unreplied(Unreplied::Door(Unrung::Status(500))),
            Rung::Unreplied(Unreplied::Garbled),
        ]
    );
    let Rung::Replied(replied) = last else {
        panic!("the bell came to {last:?}");
    };
    assert_eq!(
        replied.ended.and_then(|ended| ended.reply),
        Some(Reply::Refused)
    );
    assert_eq!(too_late, Rung::Unreplied(Unreplied::Late));
    assert_eq!(late.rung(), Vec::<(String, String, Duration)>::new());
}

/// A door is opened only by its registration's own principal, and a card is kept for its
/// registration, as the wire carries each.
///
/// Scenario: the runtime registered at `agent/run`; ana opens a door on its registration; the
/// runtime sends its card, saying a wait of 60 seconds and that a repeated hand is safe (§3.4,
/// §8.4).
///
/// Expected behavior:
/// - ana's door is refused `not_holder`;
/// - the card is kept for the registration, and answered as it stands: its wait and that a repeated
///   hand is safe.
#[test]
fn a_door_is_opened_by_its_registrant_alone_and_a_card_is_kept() {
    let (world, registration) = registered_world("rung-holder");
    let door = wire::Door::new(text(&registration.0), text(URL), None, None);
    let mut card = wire::Card::new(text(&registration.0), Some(Natural::from(60)));
    card.repeat_safe = true;

    let ana = answered(world.machine.heard(&text("ana"), &Signal::Door(door))).unwrap();
    let stands = wire::CardSeen::from(card.clone());
    let kept = answered(world.machine.heard(&text("runtime"), &Signal::Card(card))).unwrap();

    let Heard::Refused { refusal, .. } = ana else {
        panic!("ana's door was {ana:?}");
    };
    assert_eq!(
        refusal.reason(),
        &wire::Open::Known(wire::Reason::NotHolder)
    );
    assert_eq!(
        kept,
        Heard::Kept(Signalled::Card(wire::CardKept::standing(
            text(&registration.0),
            stands
        )))
    );
}

/// A door at a URL no bell can reach is refused as it opens, and one that can be reached is kept
/// and wakes the courier's loop in process, so that what waits under it is rung at once.
///
/// Scenario: a machine that rings through a door admitting `http` alone, nudging a seam of the
/// test's; the runtime opens its door at `https://door.example/bell`, then at the `http` URL
/// (§8.4, rule 2).
///
/// Expected behavior:
/// - the first is refused `door_unreachable`, naming the URL and why, and nudges nothing;
/// - the second is kept, and nudges the courier's loop of the space once.
#[test]
fn a_door_no_bell_can_reach_is_refused_and_one_kept_wakes_the_loop() {
    let (world, registration) = registered_world("rung-reached");
    let bells = Bells::new(world.clock());
    let ringer: Arc<dyn Door> = Arc::new(Scripted::answering(r#"{"reply":"taken"}"#));
    let machine = world.nudged(bells.clone()).ringing(ringer);
    let door = |url: &str| {
        Signal::Door(wire::Door::new(
            text(&registration.0),
            text(url),
            None,
            None,
        ))
    };

    let refused =
        answered(machine.heard(&text("runtime"), &door("https://door.example/bell"))).unwrap();
    let nudged_before = bells.named().len();
    let kept = answered(machine.heard(&text("runtime"), &door(URL))).unwrap();

    let Heard::Refused { refusal, .. } = refused else {
        panic!("the door was {refused:?}");
    };
    assert_eq!(
        refusal.reason(),
        &wire::Open::Known(wire::Reason::DoorUnreachable)
    );
    assert_eq!(refusal.details()["url"], "https://door.example/bell");
    assert_eq!(refusal.details()["why"], "the door's URL is not in `http`");
    assert_eq!(nudged_before, 0);
    assert!(matches!(kept, Heard::Kept(Signalled::Door(_))), "{kept:?}");
    assert_eq!(bells.named().len(), 1);
}
