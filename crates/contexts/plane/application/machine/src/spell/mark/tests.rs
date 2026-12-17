// SPDX-License-Identifier: Apache-2.0
//! The store's mark against a store in memory: what a later release leaves, what this build
//! writes, and that it writes nothing where the mark is its own.

use std::sync::atomic::{AtomicU64, Ordering};

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal, Space, Time};
use store::{Beside, Kept};
use store_embedded::{Clock, Embedded, Memory};

use super::{ABOUT, Marked, STORE, bytes, marked};
use crate::tests::ready;

/// A clock one second on at each read, so that a value kept twice is told apart by its time.
struct Ticking(AtomicU64);

impl Clock for Ticking {
    fn now(&self) -> Time {
        Time(self.0.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

/// Returns a store in memory of its own, named `name`.
fn store(name: &str) -> (Memory<Ticking>, Embedded<Ticking>) {
    let place = Memory::new(name, Ticking(AtomicU64::new(0))).unwrap();
    let store = place.open().unwrap();
    (place, store)
}

/// Keeps `value` as the mark, as a later release would leave it.
fn kept_mark(store: &Embedded<Ticking>, value: &[u8]) {
    let kept = Kept {
        at: Time(1),
        value: value.to_vec(),
        due: None,
    };
    ready(store.keep(&space(), Signal::Progress, &about(), kept, nowhere())).unwrap();
}

/// The store-wide space the mark is kept in.
fn space() -> Space {
    Space(Name(STORE.to_owned()))
}

/// What the mark is kept about.
fn about() -> Id {
    Id(ABOUT.to_owned())
}

/// The place before every entry.
const fn nowhere() -> Bookmark {
    Bookmark {
        generation: Generation(0),
        revision: Revision(0),
    }
}

/// Returns the mark as the store keeps it: its time and its bytes.
fn mark(store: &Embedded<Ticking>) -> Option<(Time, Vec<u8>)> {
    ready(store.signal(&space(), Signal::Progress, &about()))
        .unwrap()
        .map(|kept| (kept.at, kept.value))
}

/// The mark's bytes are the spelling's number in ASCII decimal digits, and nothing else, so that
/// a build of any later release, whatever spelling it writes, writes a mark every older one reads.
///
/// Scenario: the bytes of the marks of spellings 6, 7 and 12.
///
/// Expected behavior:
/// - they are `6`, `7` and `12`, byte for byte; these never change.
#[test]
fn the_mark_s_bytes_are_the_spelling_s_number_and_never_change() {
    assert_eq!(bytes(6), b"6");
    assert_eq!(bytes(7), b"7");
    assert_eq!(bytes(12), b"12");
}

/// A fresh store is marked with this build's spelling, and a second start writes nothing.
///
/// Scenario: an empty store in memory, marked twice, the clock moving between.
///
/// Expected behavior:
/// - each is `Served`;
/// - the mark is `6`, kept at the time of the first, which the second left as it was.
#[test]
fn a_fresh_store_is_marked_once_and_an_ordinary_start_writes_nothing() {
    let (_place, store) = store("mark-fresh");

    let first = ready(marked(&store)).unwrap();
    let after_first = mark(&store);
    let second = ready(marked(&store)).unwrap();

    assert_eq!((first, second), (Marked::Served, Marked::Served));
    assert_eq!(
        after_first.as_ref().map(|(_, value)| value.as_slice()),
        Some(&b"6"[..])
    );
    assert_eq!(mark(&store), after_first);
}

/// A store a later release started on and left a mark in, whatever else it did or did not do
/// after, is ahead, and its mark is left as it was.
///
/// Scenario: two stores: one where a later release marked `7` and kept a heartbeat alone; one
/// where it marked `7` and served nothing, as when it was killed just after its mark.
///
/// Expected behavior:
/// - each is `Ahead` at 7;
/// - each mark is still `7`, at the time it was kept.
#[test]
fn a_store_a_later_release_marked_is_ahead_whatever_it_did_after() {
    let (_beat_place, beaten) = store("mark-beats");
    kept_mark(&beaten, b"7");
    let beat = Kept {
        at: Time(2),
        value: b"{\"spelling\":7,\"heartbeat\":2}".to_vec(),
        due: None,
    };
    let hold = Id("hold-1".to_owned());
    ready(beaten.keep(&space(), Signal::Heartbeat, &hold, beat, nowhere())).unwrap();
    let (_idle_place, idle) = store("mark-idle");
    kept_mark(&idle, b"7");

    for store in [&beaten, &idle] {
        assert_eq!(ready(marked(store)).unwrap(), Marked::Ahead(Some(7)));
        assert_eq!(mark(store), Some((Time(1), b"7".to_vec())));
    }
}

/// A store a later release was killed on before its mark holds nothing of it, and is marked as
/// this build's; one an earlier release marked is raised.
///
/// Scenario: an empty store, as a later release left it killed before its mark; and a store
/// marked `5`.
///
/// Expected behavior:
/// - each is `Served`, and its mark is `6`.
#[test]
fn a_store_unmarked_or_marked_lower_is_raised_to_this_build() {
    let (_none_place, unmarked) = store("mark-none");
    let (_low_place, lower) = store("mark-lower");
    kept_mark(&lower, b"5");

    for store in [&unmarked, &lower] {
        assert_eq!(ready(marked(store)).unwrap(), Marked::Served);
        assert_eq!(mark(store).map(|(_, value)| value), Some(b"6".to_vec()));
    }
}

/// A mark in a form this build does not read is ahead, unknown, and left as it was: only a build
/// that writes the mark in another form could have written it, and that is a later one.
///
/// Scenario: stores marked `x7`, ` 7` and an empty value.
///
/// Expected behavior:
/// - each is `Ahead` with no spelling, its mark as it was.
#[test]
fn a_mark_this_build_cannot_read_is_ahead_and_left() {
    for (name, value) in [
        ("mark-letters", &b"x7"[..]),
        ("mark-blank", &b" 7"[..]),
        ("mark-empty", &b""[..]),
    ] {
        let (_place, store) = store(name);
        kept_mark(&store, value);

        assert_eq!(
            ready(marked(&store)).unwrap(),
            Marked::Ahead(None),
            "{name}"
        );
        assert_eq!(mark(&store), Some((Time(1), value.to_vec())), "{name}");
    }
}
