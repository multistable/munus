// SPDX-License-Identifier: Apache-2.0
//! An act sent twice at once, or sent again after its answer was lost, lands once, and each
//! attempt is answered its one receipt.

use std::sync::{Arc, Barrier};

use store_suite::Point;
use wire::{Fact, FactKind, MadeAs, Read, Seen, Text, Thing};

use super::served::{World, act, dev};

/// Ana's send to `agent/bo`.
const SEND: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;

/// What bo's seat reads through the client.
fn bo_seat(world: &World) -> Seen {
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
        Thing::Seat(Text::new("agent/bo").unwrap()),
    );
    world.client("bo").read(&dev(), &read).unwrap()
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

/// The same act sent twice at once lands once, and both are answered its receipt: one act, which
/// opened one task, under whatever id the plane made it. An id is a count kept apart from the
/// ledger (§9, clause 3), so a decision that lost the race may have used one up.
///
/// Scenario: a space served over HTTP where ana and bo registered. Two clients of ana's, on two
/// threads let go together, each send the same act, ana's send to bo under the id `a1`.
///
/// Expected behavior:
/// - both are answered, with the same receipt, which names one task the act opened;
/// - bo's seat holds one task unattended: the act landed once.
#[test]
fn the_same_act_sent_twice_at_once_lands_once() {
    let world = Arc::new(World::new("routes-twice", &["ana", "bo"]));
    let together = Arc::new(Barrier::new(2));

    let sending = [0, 1].map(|_| {
        let (world, together) = (Arc::clone(&world), Arc::clone(&together));
        std::thread::spawn(move || {
            let ana = world.client("ana");
            together.wait();
            ana.act(&dev(), &act(SEND))
        })
    });
    let receipts = sending.map(|sending| sending.join().unwrap().unwrap());

    assert_eq!(receipts[0], receipts[1]);
    assert!(
        matches!(
            receipts[0].opened.as_slice(),
            [one] if *one == Fact::new(FactKind::Task, one.fact.clone())
        ),
        "{receipts:?}"
    );
    assert_eq!(counted(&bo_seat(&world)), Some((1, 0, 1)));
}

/// An act whose answer was lost is answered 503, sent again by the client, and answered as it was
/// recorded; one that never reached the store lands on the next attempt.
///
/// Scenario: a space served over HTTP where ana and bo registered. The store loses the answer to
/// its next commit, and ana sends bo `status?` through the client; then the store fails its next
/// commit before taking it, and ana sends bo `again?`. Then ana sends the first again, byte for
/// byte, twice.
///
/// Expected behavior:
/// - each send is answered its receipt, after the client sent it again;
/// - bo's seat holds two tasks unattended: each act landed once;
/// - the first sent again is answered the same bytes both times, 200, as it was recorded.
#[test]
fn an_act_whose_answer_was_lost_is_answered_as_it_was_recorded_when_sent_again() {
    let world = World::new("routes-lost", &["ana", "bo"]);
    let ana = world.client("ana");
    let second = SEND
        .replace(r#""a1""#, r#""a2""#)
        .replace("status?", "again?");

    world.machine.store().arm(Point::BeforeTheAnswer);
    let first = ana.act(&dev(), &act(SEND));
    world.machine.store().arm(Point::BeforeTheCommit);
    let then = ana.act(&dev(), &act(&second));
    let resent = [0, 1].map(|_| world.sent(&world.post("ana", "acts", SEND)));

    assert!(first.is_ok(), "{first:?}");
    assert!(then.is_ok(), "{then:?}");
    assert_eq!(counted(&bo_seat(&world)), Some((2, 0, 2)));
    assert_eq!(resent[0], resent[1]);
    let answer = String::from_utf8_lossy(&resent[0]);
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    let receipt = serde_json::to_string(&first.unwrap()).unwrap();
    assert!(answer.ends_with(&receipt), "{answer}");
}
