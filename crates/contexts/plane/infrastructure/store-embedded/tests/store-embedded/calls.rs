// SPDX-License-Identifier: Apache-2.0
//! What the store answers that the suite does not ask: a first entry at generation 0, a number
//! past what SQLite's integer holds in a step, a read over a window or a feed's cursor, a seat
//! numbered past it, the operator's calls given no bytes or an era past it, a read by id that
//! stays in its space, and the time a head keeps.

use std::future::ready;

use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Name, Space, Time, Window};
use kernel::shape::seats::{Region, Seat};
use munus_store_embedded::{Embedded, Memory};
use store::{
    By, Commit, Era, Error, Fact, Followers, Keys, Ledger, Operator, Read, Row, Sink, Supply,
};

use crate::factory::{Backward, drive, own};
use crate::fixture::{at, one, space};

/// Returns a handle on a new store in memory, named by the word given and the calling test.
fn opened(name: &str) -> Embedded<Backward> {
    Memory::new(&own(name), Backward::default())
        .unwrap()
        .open()
        .unwrap()
}

/// Returns what a read of the entries under an id found: the head and how many rows.
fn entries(store: &Embedded<Backward>, id: &str) -> (Bookmark, usize) {
    let read: Read = drive(store.read(&space(), By::Entries(vec![Id(id.to_owned())]))).unwrap();
    (read.head, read.rows.len())
}

/// Bytes that go nowhere and come from nowhere, for the operator's calls.
struct Nowhere;

impl Sink for Nowhere {
    fn write(&mut self, _: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        ready(Ok(()))
    }
}

impl Supply for Nowhere {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        ready(Ok(None))
    }
}

/// A space's first entry may be at generation 0, as the port's text lets it follow the empty
/// head.
///
/// Scenario: a step on the head of a space with no entry, generation 0 and revision 0, whose one
/// entry is at generation 0 and revision 1: in the same generation at the next revision (§1.1).
///
/// Expected behavior:
/// - it lands at (0, 1);
/// - the entry reads back under its id at that head.
#[test]
fn a_space_s_first_entry_may_be_at_generation_0_as_the_port_s_text_lets_it_follow_the_empty_head() {
    let store = opened("generation 0");

    let landed = drive(store.commit(one(at(0, 0), at(0, 1), 1, "x"))).unwrap();

    assert_eq!(landed, Commit::Landed(at(0, 1)));
    assert_eq!(entries(&store, "x"), (at(0, 1), 1));
}

/// A step that names a number past what SQLite's integer holds is too large, and writes nothing.
///
/// Scenario: two steps on the empty head, each of one entry: one at generation 1 and a revision
/// past the integer's largest value, which follows the empty head at a later generation; and one
/// at (1, 1) whose time is past it.
///
/// Expected behavior:
/// - each is answered `too_large`;
/// - neither entry reads back, and the head is still the empty one.
#[test]
fn a_step_that_names_a_number_past_what_sqlite_s_integer_holds_is_too_large_and_writes_nothing() {
    let store = opened("numbers");
    let past = u64::try_from(i64::MAX).unwrap() + 1;

    let answered = [
        drive(store.commit(one(at(0, 0), at(1, past), 1, "revision"))),
        drive(store.commit(one(at(0, 0), at(1, 1), past, "time"))),
    ];

    assert_eq!(answered, [Err(Error::TooLarge), Err(Error::TooLarge)]);
    assert_eq!(entries(&store, "revision"), (at(0, 0), 0));
    assert_eq!(entries(&store, "time"), (at(0, 0), 0));
}

/// At a later generation an entry takes a later revision, and never the same or an earlier one.
///
/// Scenario: two spaces whose heads stand at (1, 2), after two entries; on each, steps of one
/// entry at generation 2 and the revision before the head's, the head's own, the next one, and
/// one forty past it (§1.1).
///
/// Expected behavior:
/// - in each space the first two entries land at (1, 1) and (1, 2);
/// - at (2, 1) and at (2, 2) each is refused as not next, and writes nothing;
/// - at (2, 3) it lands in the first space, and at (2, 42) in the second.
#[test]
fn at_a_later_generation_an_entry_takes_a_later_revision_and_never_the_same_or_an_earlier_one() {
    let store = opened("later generation");
    let b = Space(Name("b".to_owned()));
    let in_space = |home: &Space, on, place, id| {
        let mut made = one(on, place, 1, id);
        made.space = home.clone();
        made
    };
    for home in [space(), b.clone()] {
        let first = drive(store.commit(in_space(&home, at(0, 0), at(1, 1), "first")));
        let second = drive(store.commit(in_space(&home, at(1, 1), at(1, 2), "second")));
        assert_eq!(
            (first, second),
            (Ok(Commit::Landed(at(1, 1))), Ok(Commit::Landed(at(1, 2))))
        );
    }

    let refused = [
        drive(store.commit(in_space(&space(), at(1, 2), at(2, 1), "earlier"))),
        drive(store.commit(in_space(&space(), at(1, 2), at(2, 2), "same"))),
    ];
    let next = drive(store.commit(in_space(&space(), at(1, 2), at(2, 3), "next")));
    let past = drive(store.commit(in_space(&b, at(1, 2), at(2, 42), "past")));

    assert_eq!(refused, [Err(Error::NotNext), Err(Error::NotNext)]);
    assert_eq!(entries(&store, "earlier"), (at(2, 3), 0));
    assert_eq!(entries(&store, "same"), (at(2, 3), 0));
    assert_eq!(next, Ok(Commit::Landed(at(2, 3))));
    assert_eq!(past, Ok(Commit::Landed(at(2, 42))));
}

/// A seat numbered past 2^63 is kept and found by itself and by its prefixes, and by no interval.
///
/// Scenario: one step of one entry and two facts: one covers the seat of the role `lock` at
/// `slot/9223372036854775808`, a number of the type `slot` past what SQLite's integer holds, and
/// one the seat at `slot/9223372036854775807`, the largest it holds; the store keeps the first
/// with no number, since no interval it keeps can hold it (§3.1).
///
/// Expected behavior:
/// - the step lands at (1, 1);
/// - a read by the first seat finds it alone, and a read by the prefix `slot` finds both;
/// - a read by the interval of `slot` from 0 up to 2^63 - 1 finds neither, and one from 2^63 - 1
///   up to 2^63 is too large.
#[test]
fn a_seat_numbered_past_2_63_is_kept_and_found_by_itself_and_its_prefixes_and_by_no_interval() {
    let store = opened("numbered past");
    let lock = Name("lock".to_owned());
    let at_point = |point: &str| {
        Region::Seat(Seat {
            space: space(),
            role: lock.clone(),
            point: Name(point.to_owned()),
        })
    };
    let (past, largest) = (
        at_point("slot/9223372036854775808"),
        at_point("slot/9223372036854775807"),
    );
    let slots = |from: u64, to: u64| Region::Interval {
        space: space(),
        role: lock.clone(),
        within: Name("slot".to_owned()),
        from,
        to,
    };
    let mut both = one(at(0, 0), at(1, 1), 1, "both");
    both.facts = [("past", &past), ("largest", &largest)]
        .map(|(id, region)| Fact {
            id: Id(id.to_owned()),
            made: false,
            written: id.as_bytes().to_vec(),
            keys: Keys {
                regions: vec![region.clone()],
                ..Keys::default()
            },
        })
        .to_vec();
    let found = |region: Region| -> Result<Vec<String>, Error> {
        drive(store.read(&space(), By::Region(region)))
            .map(|read| read.rows.into_iter().map(|row| row.id.0).collect())
    };
    let under = Region::Prefix {
        space: space(),
        role: lock.clone(),
        prefix: Name("slot".to_owned()),
    };
    let top = i64::MAX.unsigned_abs();

    let landed = drive(store.commit(both));

    assert_eq!(landed, Ok(Commit::Landed(at(1, 1))));
    assert_eq!(found(past), Ok(vec!["past".to_owned()]));
    assert_eq!(
        found(under),
        Ok(vec!["largest".to_owned(), "past".to_owned()])
    );
    assert_eq!(found(slots(0, top)), Ok(Vec::new()));
    assert_eq!(found(slots(top, top + 1)), Err(Error::TooLarge));
}

/// The operator takes no bytes as nothing, and an era past 2^63 as too large.
///
/// Scenario: a store in memory that holds no ledger is asked for a backup and an export into a
/// sink that keeps nothing, and for a restore and an import from a supply that gives no bytes,
/// at era 1 and at era 2^63, past what SQLite's integer holds.
///
/// Expected behavior:
/// - the backup and the export each give no head;
/// - at era 1, the restore and the import each answer `unreadable`;
/// - at era 2^63, each answers `too_large`, before it reads its supply.
#[test]
fn the_operator_takes_no_bytes_as_nothing_and_an_era_past_2_63_as_too_large() {
    let store = opened("no bytes");
    let past = Era(1 << 63);

    let given = [
        drive(store.backup(&mut Nowhere)),
        drive(store.export(&mut Nowhere)),
    ];
    let taken = [
        drive(store.restore(&mut Nowhere, Era(1))).err(),
        drive(store.import(&mut Nowhere, Era(1))).err(),
        drive(store.restore(&mut Nowhere, past)).err(),
        drive(store.import(&mut Nowhere, past)).err(),
    ];

    assert_eq!(given, [Ok(Vec::new()), Ok(Vec::new())]);
    assert_eq!(
        taken,
        [
            Some(Error::Unreadable),
            Some(Error::Unreadable),
            Some(Error::TooLarge),
            Some(Error::TooLarge)
        ]
    );
}

/// A feed from a cursor past what SQLite's integer holds is too old.
///
/// Scenario: a store in memory holds one step, at (1, 1); its feed is asked from the empty
/// cursor, and from cursors whose revision, or whose generation, is 2^63, which no entry can be
/// at, so they name no entry the space holds.
///
/// Expected behavior:
/// - from the empty cursor, the feed gives the one entry;
/// - from each cursor past the integer, the feed answers that the cursor is too old.
#[test]
fn a_feed_from_a_cursor_past_what_sqlite_s_integer_holds_is_too_old() {
    let store = opened("feed past");
    drive(store.commit(one(at(0, 0), at(1, 1), 1, "x"))).unwrap();

    let whole = drive(store.feed(&space(), at(0, 0), 10)).unwrap();
    let past =
        [at(1, 1 << 63), at(1 << 63, 1)].map(|cursor| drive(store.feed(&space(), cursor, 10)));

    assert!(
        matches!(&whole, store::Feed::Entries(fed) if fed.len() == 1),
        "{whole:?}"
    );
    assert_eq!(past, [Ok(store::Feed::TooOld), Ok(store::Feed::TooOld)]);
}

/// A read by id answers what its own space holds under the id, and nothing of another space.
///
/// Scenario: two spaces, `a` and `b`, each with an entry under the id `x` and the fact `f`, each
/// written with its space's name (§9, clause 1).
///
/// Expected behavior:
/// - each step lands at (1, 1), each space counting its own revisions;
/// - a read of the entries under `x` in each space finds its own entry alone;
/// - a read of the fact `f` in each space finds its own state alone.
#[test]
fn a_read_by_id_answers_what_its_own_space_holds_under_the_id_and_nothing_of_another() {
    let store = opened("spaces");
    let b = Space(Name("b".to_owned()));
    let mut landed = Vec::new();
    for (home, written) in [(space(), "in a"), (b.clone(), "in b")] {
        let mut made = one(at(0, 0), at(1, 1), 1, "x");
        made.space = home;
        made.entries[0].written = written.as_bytes().to_vec();
        made.facts = vec![Fact {
            id: Id("f".to_owned()),
            made: false,
            written: written.as_bytes().to_vec(),
            keys: Keys::default(),
        }];
        landed.push(drive(store.commit(made)));
    }

    let found = |home: &Space, by: By| -> Vec<Row> { drive(store.read(home, by)).unwrap().rows };
    let row = |written: &str, id: &str| Row {
        id: Id(id.to_owned()),
        written: written.as_bytes().to_vec(),
    };

    assert_eq!(
        landed,
        [Ok(Commit::Landed(at(1, 1))), Ok(Commit::Landed(at(1, 1)))]
    );
    assert_eq!(
        found(&space(), By::Entries(vec![Id("x".to_owned())])),
        [row("in a", "x")]
    );
    assert_eq!(
        found(&b, By::Entries(vec![Id("x".to_owned())])),
        [row("in b", "x")]
    );
    assert_eq!(
        found(&space(), By::Facts(vec![Id("f".to_owned())])),
        [row("in a", "f")]
    );
    assert_eq!(
        found(&b, By::Facts(vec![Id("f".to_owned())])),
        [row("in b", "f")]
    );
}

/// The head keeps the time of the step's last entry, so a later step may not go behind it.
///
/// Scenario: a step of two entries at the times 5 and 7, and then a step on its head of one
/// entry at 6, behind the last entry but not the first (§1.1).
///
/// Expected behavior:
/// - the first lands at (1, 2);
/// - the second is refused as `time_behind`, and writes nothing.
#[test]
fn the_head_keeps_the_time_of_the_step_s_last_entry_so_a_later_step_may_not_go_behind_it() {
    let store = opened("last time");
    let mut two = one(at(0, 0), at(1, 1), 5, "five");
    let mut seven = one(at(1, 1), at(1, 2), 7, "seven").entries;
    two.entries.append(&mut seven);

    let landed = drive(store.commit(two));
    let behind = drive(store.commit(one(at(1, 2), at(1, 3), 6, "six")));

    assert_eq!(landed, Ok(Commit::Landed(at(1, 2))));
    assert_eq!(behind, Err(Error::TimeBehind));
    assert_eq!(entries(&store, "six"), (at(1, 2), 0));
}

/// A read over a window that names a time past what SQLite's integer holds is too large.
///
/// Scenario: a store in memory read for one group of a measure at 2^63, over a rolling window of
/// that length, and over a fixed window from it and to it, each read otherwise at the time 10;
/// and once at 2^63 - 1, over a rolling window of 2^63 - 1.
///
/// Expected behavior:
/// - each of the four past the integer answers `too_large`;
/// - the one just below it sums to 0, at the head of a space with no entry.
#[test]
fn a_read_over_a_window_that_names_a_time_past_what_sqlite_s_integer_holds_is_too_large() {
    let store = opened("sums past");
    let past = Time(u64::try_from(i64::MAX).unwrap() + 1);
    let largest = Time(past.0 - 1);
    let sends = Measure {
        name: Name("sends".to_owned()),
    };
    let group = [Grouped::About(None)];
    let read = |window: Window, now: Time| drive(store.sum(&space(), &sends, &group, window, now));

    let refused = [
        read(Window::Rolling(Time(5)), past).err(),
        read(Window::Rolling(past), Time(10)).err(),
        read(
            Window::Fixed {
                from: past,
                to: Time(20),
            },
            Time(10),
        )
        .err(),
        read(
            Window::Fixed {
                from: Time(0),
                to: past,
            },
            Time(10),
        )
        .err(),
    ];
    let below = read(Window::Rolling(largest), largest).unwrap();

    assert_eq!(refused, [Some(Error::TooLarge); 4]);
    assert_eq!((below.head, below.sum()), (at(0, 0), 0));
}
