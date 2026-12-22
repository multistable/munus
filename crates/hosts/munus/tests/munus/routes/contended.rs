// SPDX-License-Identifier: Apache-2.0
//! Acts that other writers overtake: an act whose every decision finds the anchor moved past it is
//! answered 503 `unavailable`, never 500, and the client sends it again under its id until it
//! lands, once; and many senders acting at once each land every act exactly once, none answered a
//! fault.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Barrier, PoisonError};

use machine::Failed;
use wire::{MadeAs, Read, Seen, Text, Thing};

use super::served::{World, act, dev};

/// Ana's send to `agent/bo`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// How many senders act at once.
const SENDERS: usize = 12;

/// How many acts each sender makes.
const EACH: usize = 4;

/// What the seat `agent/<who>` reads, as `who`, through the client.
fn seat(world: &World, who: &str) -> Seen {
    let seat = Text::new(&format!("agent/{who}")).unwrap();
    let read = Read::new(MadeAs::Seat(seat.clone()), Thing::Seat(seat));
    world.client(who).read(&dev(), &read).unwrap()
}

/// What a seat seen counts: its unattended tasks, its gated ones, and how many wait for a holder;
/// none for anything else seen.
fn counted(seen: &Seen) -> Option<(u64, u64, usize)> {
    if let Seen::Seat(seat) = seen {
        Some((seat.unattended.get(), seat.gated.get(), seat.waiting.len()))
    } else {
        None
    }
}

/// The failures the server told its host of so far.
fn told(world: &World) -> Vec<Failed> {
    world
        .told
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// An act whose every decision another writer overtakes is answered 503 `unavailable`, never 500;
/// the client sends it again under its id, and once a decision is no longer overtaken it lands,
/// once.
///
/// Scenario: a space served over HTTP where ana and bo registered. The anchor refuses each of its
/// next advances as behind, as where another writer moved it past them, so that every decision of
/// an act is made again. Ana sends bo `status?` byte for byte. The anchor then refuses as many
/// advances again as that send was decided in, so that every decision of the client's first
/// attempt is overtaken and none after it, however long the decisions take. Ana sends it through
/// the client, then byte for byte again.
///
/// Expected behavior:
/// - the act sent byte for byte is answered 503, the problem `unavailable` of the code `transient`;
/// - the client's send is answered its receipt;
/// - the server told its host of two failures, each the store's `unavailable`, never a fault: the
///   send byte for byte, and the client's first attempt;
/// - bo's seat holds one task unattended: the act landed once;
/// - the act sent again byte for byte is answered 200, with the client's receipt.
#[test]
fn an_act_overtaken_at_every_decision_is_answered_503_and_lands_once_when_sent_again() {
    let world = World::new("routes-overtaken", &["ana", "bo"]);
    world.behind.store(usize::MAX, Ordering::SeqCst);

    let overtaken =
        String::from_utf8_lossy(&world.sent(&world.post("ana", "acts", SEND))).into_owned();
    let decided = usize::MAX - world.behind.load(Ordering::SeqCst);
    world.behind.store(decided, Ordering::SeqCst);
    let receipt = world.client("ana").act(&dev(), &act(SEND)).unwrap();
    let again = String::from_utf8_lossy(&world.sent(&world.post("ana", "acts", SEND))).into_owned();

    assert!(overtaken.starts_with("HTTP/1.1 503 "), "{overtaken}");
    assert!(overtaken.contains(r#""code":"transient""#), "{overtaken}");
    assert!(
        overtaken.contains(r#""reason":"unavailable""#),
        "{overtaken}"
    );
    let told = told(&world);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told.iter()
            .all(|failed| *failed == Failed::Store(store::Error::Unavailable)),
        "{told:?}"
    );
    assert_eq!(counted(&seat(&world, "bo")), Some((1, 0, 1)));
    assert!(again.starts_with("HTTP/1.1 200 OK\r\n"), "{again}");
    assert!(
        again.ends_with(&serde_json::to_string(&receipt).unwrap()),
        "{again}"
    );
}

/// Many senders acting at once through the client each land every act exactly once, and none is
/// answered a fault.
///
/// Scenario: a space served over HTTP where twelve senders, `s0` to `s11`, registered. On twelve
/// threads let go together, each sends four messages through its client, each to the next sender
/// round the ring, under ids of its own.
///
/// Expected behavior:
/// - every send is answered its receipt, naming its own id;
/// - each sender's seat holds four tasks unattended: every act landed once;
/// - the server told its host of nothing: one write of the space at a time, so no act was
///   overtaken and answered `unavailable`, and none is a fault.
#[test]
fn many_senders_at_once_land_every_act_exactly_once_and_none_is_a_fault() {
    let senders: Vec<String> = (0..SENDERS).map(|one| format!("s{one}")).collect();
    let names: Vec<&str> = senders.iter().map(String::as_str).collect();
    let world = Arc::new(World::new("routes-contended", &names));
    let together = Arc::new(Barrier::new(SENDERS));

    let sending: Vec<_> = (0..SENDERS)
        .map(|one| {
            let (world, together) = (Arc::clone(&world), Arc::clone(&together));
            std::thread::spawn(move || {
                let client = world.client(&format!("s{one}"));
                let to = (one + 1) % SENDERS;
                together.wait();
                (0..EACH)
                    .map(|each| {
                        let id = format!("s{one}-{each}");
                        let line = format!(
                            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/s{one}"}},"declared":["agent/s{to}"],"content":"m{each}"}}"#
                        );
                        (id, client.act(&dev(), &act(&line)))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let sent: Vec<_> = sending
        .into_iter()
        .flat_map(|sending| sending.join().unwrap())
        .collect();

    assert_eq!(sent.len(), SENDERS * EACH);
    for (id, receipt) in &sent {
        let receipt = receipt.as_ref().unwrap();
        assert!(
            serde_json::to_string(receipt).unwrap().contains(id),
            "{id}: {receipt:?}"
        );
    }
    for who in &names {
        let each = u64::try_from(EACH).unwrap_or(u64::MAX);
        assert_eq!(counted(&seat(&world, who)), Some((each, 0, EACH)), "{who}");
    }
    let told = told(&world);
    assert!(
        !told.iter().any(|failed| matches!(failed, Failed::Fault(_))),
        "{told:?}"
    );
    assert!(told.is_empty(), "{told:?}");
}
