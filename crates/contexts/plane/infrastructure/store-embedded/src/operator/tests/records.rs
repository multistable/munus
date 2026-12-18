// SPDX-License-Identifier: Apache-2.0
//! What an export's records hold, field by field, for a ledger whose every value is known, and
//! what an import of them writes.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use kernel::shape::ledger::{Grouped, Id, Measure, Name, Signal, Time};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::parties::{Author, Party, Plane};
use kernel::shape::seats::{Region, Seat, Worked};
use kernel::shape::turn::{Item, Served};
use store::kept::export::{Kind, Record};
use store::records::Field;
use store::{
    Appended, Beside, Commit, Counts, Fact, Followers, Kept, Keys, Ledger, Recorded, Step,
};

use super::super::{exported, imported};
use super::{Set, at, memory, space};
use crate::Memory;
use crate::courier::tests::answered;
use crate::scratch::own;

/// Returns the seat of `role` in `a` at `point`.
fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: space(),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the step in `a` at era 0 of one entry by the plane at (1, `revision`) at `time`, on the
/// head before it, which writes `facts`, appends to `m` where it is the first, serves `f` to the
/// head of the seat `agent` `p`, and is work under the hold `h` where it is the second.
fn step(revision: u64, time: u64, facts: Vec<Fact>) -> Step {
    let on = if revision == 1 {
        at(0, 0)
    } else {
        at(1, revision - 1)
    };
    let measures = if revision == 1 {
        vec![Appended {
            measure: Measure {
                name: Name("m".to_owned()),
            },
            group: vec![Grouped::Party(Party::Seat(seat("agent", "p")))],
            amount: -5,
        }]
    } else {
        Vec::new()
    };
    Step {
        space: space(),
        era: store::Era(0),
        expected: on,
        signals: Vec::new(),
        entries: vec![Recorded {
            at: at(1, revision),
            time: Time(time),
            author: Author::Plane(Plane),
            id: Id(format!("r{revision}")),
            written: format!("entry {revision}").into_bytes(),
            content: format!("content {revision}").into_bytes(),
        }],
        facts,
        measures,
        heads: vec![Served {
            seat: seat("agent", "p"),
            word: Item::Task,
            fact: Id("f".to_owned()),
        }],
        worked: (revision == 2).then(|| Worked {
            hold: Id("h".to_owned()),
            at: Time(time),
            due: None,
        }),
        turns: Vec::new(),
        values: Vec::new(),
    }
}

/// Returns the fact `f` at the state written, naming the party `p`, covering a seat, a prefix, an
/// interval and every seat of `lock`, falling due at 30, and counting `f` in `m` for `p` since 10.
fn f(written: &[u8]) -> Fact {
    let lock = Name("lock".to_owned());
    Fact {
        id: Id("f".to_owned()),
        made: false,
        written: written.to_vec(),
        keys: Keys {
            parties: vec![Party::Seat(seat("agent", "p"))],
            regions: vec![
                Region::Seat(seat("lock", "room/2")),
                Region::Prefix {
                    space: space(),
                    role: lock.clone(),
                    prefix: Name("wing".to_owned()),
                },
                Region::Interval {
                    space: space(),
                    role: lock.clone(),
                    within: Name("room".to_owned()),
                    from: 3,
                    to: 10,
                },
                Region::All {
                    space: space(),
                    role: lock,
                },
            ],
            within: Vec::new(),
            due: Some(Time(30)),
            counts: vec![Counts {
                measure: Measure {
                    name: Name("m".to_owned()),
                },
                group: vec![Grouped::Party(Party::Seat(seat("agent", "p")))],
                once: Id("o".to_owned()),
                since: Time(10),
            }],
        },
    }
}

/// Returns a record of a kind from its fields.
fn record(kind: Kind, fields: Vec<Field>) -> Record {
    Record { kind, fields }
}

/// Returns a text field.
fn text(value: &str) -> Field {
    Field::Text(value.to_owned())
}

/// Returns a bytes field.
fn bytes(value: &str) -> Field {
    Field::Bytes(value.as_bytes().to_vec())
}

/// Returns the records due of the ledger the test writes, in the order an export holds them.
fn due() -> Vec<Record> {
    let (n, a, lock) = (Field::Number, || text("a"), || text("1:a4:lock"));
    let entry = |revision: u64, time: u64| {
        let (written, content) = (format!("entry {revision}"), format!("content {revision}"));
        let fields = [n(1), n(revision), n(time), text("plane()")];
        let named = [
            text(&format!("r{revision}")),
            bytes(&written),
            bytes(&content),
        ];
        record(
            Kind::Entry,
            [vec![a()], fields.to_vec(), named.to_vec()].concat(),
        )
    };
    let p = "seat(1:a5:agent1:p)";
    let mut due = vec![
        record(Kind::Time, vec![n(40)]),
        record(Kind::Head, vec![a(), n(1), n(2), n(20)]),
        entry(1, 10),
        entry(2, 20),
        record(
            Kind::Fact,
            vec![a(), text("f"), bytes("f2"), n(2), Field::Maybe(Some(30))],
        ),
        record(
            Kind::Fact,
            vec![a(), text("g"), bytes("g1"), n(1), Field::Maybe(None)],
        ),
        record(Kind::Party, vec![a(), text("f"), text(p)]),
        record(Kind::Seat, vec![a(), text("f"), lock(), text("room/2")]),
        record(Kind::Prefix, vec![a(), text("f"), lock(), text("wing")]),
        record(
            Kind::Interval,
            vec![a(), text("f"), lock(), text("room"), n(3), n(9)],
        ),
        record(Kind::Every, vec![a(), text("f"), lock()]),
        record(
            Kind::Appended,
            vec![
                a(),
                n(1),
                n(0),
                text("m"),
                text(&format!("1*party({p})")),
                n(10),
                Field::Amount(-5),
            ],
        ),
        record(Kind::SeatHead, vec![a(), text("1:a5:agent1:p"), n(2)]),
        record(
            Kind::Signal,
            vec![
                a(),
                text("heartbeat"),
                text("t"),
                n(25),
                bytes("beat"),
                Field::Maybe(Some(35)),
            ],
        ),
        record(
            Kind::Refusal,
            vec![
                a(),
                text("not_holder"),
                text("none()"),
                text("plane()"),
                n(1),
            ],
        ),
        record(Kind::LastAble, vec![a(), n(33)]),
        record(Kind::Cursor, vec![a(), text("indexer"), n(1), n(2)]),
    ];
    due.extend(carried());
    due
}

/// Returns the records due of what the test's steps carried, in the order an export holds them:
/// `f` served twice to `p`, the work under `h`, each region `f` was keyed at, and what it counts in.
fn carried() -> Vec<Record> {
    let (n, a) = (Field::Number, || text("a"));
    let served = |place: u64| {
        let fields = vec![
            a(),
            text("1:a5:agent1:p"),
            n(place),
            text("task"),
            text("f"),
        ];
        record(Kind::Served, fields)
    };
    let begun = |region: &str| record(Kind::Begun, vec![a(), text(region), text("f")]);
    vec![
        served(1),
        served(2),
        record(Kind::Worked, vec![a(), text("h"), n(20)]),
        begun("all(1:a4:lock)"),
        begun("interval(1:a4:lock4:room1:32:10)"),
        begun("prefix(1:a4:lock4:wing)"),
        begun("seat(1:a4:lock6:room/2)"),
        record(
            Kind::Counted,
            vec![
                a(),
                text("f"),
                text("m"),
                text("1*party(seat(1:a5:agent1:p))"),
                text("o"),
                n(10),
            ],
        ),
    ]
}

/// An export's records hold, field by field, every value of a ledger the test knows.
///
/// Scenario: a store in memory whose clock reads 40 gives its time; in space `a` a step at (1, 1)
/// at time 10 makes the facts `f` and `g`, appends -5 to `m` and serves `f` to the head of the
/// seat `p`, and a step at (1, 2) at time 20 moves `f`, serves it to that head again and is work
/// under the hold `h`, which the space does not hold as a fact; `f` names a party,
/// covers a seat, a prefix, an interval and every seat of a role, and falls due at 30. A heartbeat
/// about `t` is kept, a refusal counted, a last time the plane could admit and a follower's cursor
/// kept. The store is exported, and its bytes read back as records; the records are imported at
/// era 1 into a new store in memory, which is exported in turn.
///
/// Expected behavior:
/// - the time is read as 40, and each step and call lands;
/// - the records are exactly those due, one of each kind the store makes, in the export's order:
///   the time, the head, both entries at their times with their authors, ids, bytes and content,
///   `f` at its last step 2 and `g` at 1 with their due times, each row of what `f` names and
///   covers, the amount with its step, place, group and time, the seat's head at 2, the signal,
///   the count, the last time and the cursor, then both items served to `p` at their places 1 and
///   2, the work under `h` at 20, each region `f` was keyed at, by its exact kept form, and the
///   group it counts in, with the id `o` it counts once there, since 10;
/// - the import gives the head (1, 2), and the new store's export is the first's, byte for byte,
///   so the import wrote every field as the export holds it.
#[test]
fn an_export_s_records_hold_every_value_of_a_ledger_field_by_field() {
    let clock = Arc::new(Set::default());
    clock.0.store(40, Ordering::SeqCst);
    let store = Memory::new(&own("records known"), clock)
        .unwrap()
        .open()
        .unwrap();
    let time = answered(store.time());
    let g = Fact {
        id: Id("g".to_owned()),
        made: false,
        written: b"g1".to_vec(),
        keys: Keys::default(),
    };
    let first = answered(store.commit(step(1, 10, vec![f(b"f1"), g])));
    let second = answered(store.commit(step(2, 20, vec![f(b"f2")])));
    let beat = Kept {
        at: Time(25),
        value: b"beat".to_vec(),
        due: Some(Time(35)),
    };
    let refusal = Refusal {
        code: Name("not_holder".to_owned()),
        rule: None,
        values: Values::None,
    };
    let t = Id("t".to_owned());
    let kept = [
        answered(store.keep(&space(), Signal::Heartbeat, &t, beat, at(1, 2))),
        answered(store.count(&space(), &refusal, &Author::Plane(Plane))).map(drop),
        answered(store.keep_last_able(&space(), Time(33))),
        answered(store.save(&Name("indexer".to_owned()), &space(), at(1, 2))),
    ];

    let (_, export) = exported(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let records = super::super::export::read(&export);
    let into = memory("records imported");
    let taken = records.as_deref().unwrap_or_default();
    let imported_at = imported(&mut into.connection(), taken, 1);
    let again = exported(&mut into.connection(), &mut |_| Ok(())).map(|(_, bytes)| bytes);

    assert_eq!(time, Ok(Time(40)));
    assert_eq!(
        (first, second),
        (Ok(Commit::Landed(at(1, 1))), Ok(Commit::Landed(at(1, 2))))
    );
    assert_eq!(kept, [Ok(()), Ok(()), Ok(()), Ok(())]);
    assert_eq!(records, Ok(due()));
    assert_eq!(imported_at, Ok(vec![(space(), at(1, 2))]));
    assert_eq!(again, Ok(export));
}
