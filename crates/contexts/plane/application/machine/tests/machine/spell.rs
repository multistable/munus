// SPDX-License-Identifier: Apache-2.0
//! The bytes the machine spells of an entry and of a fact: each spelled kind, in each of its
//! cases, read back whole and in the bytes spelling 8 pins, and the bytes spellings 1 to 7
//! pinned read as what they were written from; a door's hands, its queue among them; the kinds it
//! does not spell refused by name; and a spelling of another number or of none, a field too many
//! and a number past its type, each refused.

use kernel::shape::ledger::{Entry, Fact, Generation, Id, Name, Revision, Time};
use kernel::shape::saying::{ClosingRule, Of, Open, Rest, Set, SetDefault, Tally};
use kernel::shape::turn::{self, By, Ended, Fetched, Head, Turn};
use munus_machine::spell::{self, NotSpelled, SPELLING, Unread};

mod cards;
mod clause;
mod eighth;
mod fifth;
mod first;
mod fourth;
mod gated;
mod hands;
mod kind;
mod scanned;
mod second;
mod seventh;
mod sixth;
mod third;
mod values;

use values::{entries, holds, id, keys, looked, message, principal, role, seat, tasks, wakes};

/// Each spelled kind, in each of its cases, reads back whole from its bytes, under its id.
///
/// Scenario: a role; a hold live, released, handed, and ended by each of the five lapses
/// (`Lease`, `Term`, `Revoke`, `Source` and `Restore`); a message; a task in each position and
/// closed by each ending, each with every field other than its default and every list of two; what is
/// owed of wakes at an address, with a call out and with none;
/// and an entry by a principal with a chain of holds and a capacity, one by the owner and one of
/// the plane, each naming two facts (§1.1, §1.2).
///
/// Expected behavior:
/// - each fact is written under its id, a role under `role review`, with the keys it was given, and
///   reads back equal, whole;
/// - each entry reads back equal, whole, its facts in their order.
#[test]
fn each_spelled_kind_in_each_of_its_cases_reads_back_whole_under_its_id() {
    let mut facts = vec![(id("role review"), Fact::Role(role()))];
    facts.extend(holds().into_iter().map(|hold| (id("h2"), Fact::Hold(hold))));
    facts.push((id("m1"), Fact::Message(message())));
    facts.extend(tasks().into_iter().map(|task| (id("t1"), Fact::Task(task))));
    facts.extend((wakes().into_iter()).map(|kept| (kept.id.clone(), Fact::Wakes(kept))));

    let spelled: Vec<Result<(Id, Fact), String>> = facts
        .iter()
        .map(|(_, fact)| {
            let written = spell::fact(fact, keys()).map_err(|NotSpelled(kind)| kind.to_owned())?;
            let read = spell::read_fact(&written.written).map_err(|Unread(what)| what)?;
            assert_eq!(written.keys, keys());
            Ok((written.id, read))
        })
        .collect();
    let read: Vec<Result<Entry, Unread>> = entries()
        .iter()
        .map(|entry| spell::read_entry(&spell::entry(entry)))
        .collect();

    assert_eq!(spelled, facts.into_iter().map(Ok).collect::<Vec<_>>());
    assert_eq!(read, entries().into_iter().map(Ok).collect::<Vec<_>>());
}

/// An offer and a set are not spelled, and each is named by its kind.
///
/// Scenario: a fact of each kind the machine does not spell yet (§3.3, §4.7).
///
/// Expected behavior:
/// - each is refused, naming an offer and a set.
#[test]
fn an_offer_and_a_set_are_not_spelled_and_each_is_named() {
    let offer = kernel::shape::seats::Offer {
        to: kernel::shape::seats::Offeree::Principal(principal("bo")),
        of: kernel::shape::seats::Offering::Seat(seat("agent", "bo")),
    };

    let set = Set::Open(Open {
        id: id("s1"),
        root: id("m1"),
        sender: seat("agent", "ana"),
        principal: principal("ana"),
        line: ClosingRule::One,
        rest: Rest::Cancel,
        default: SetDefault::Stop,
        deadline: Time(3),
        of: Of::Copies(vec![id("t1")]),
        tally: Tally::default(),
    });

    let refused: Vec<Result<store::Fact, NotSpelled>> = [Fact::Offer(offer), Fact::Set(set)]
        .iter()
        .map(|fact| spell::fact(fact, keys()))
        .collect();

    assert_eq!(
        refused,
        vec![Err(NotSpelled("an offer")), Err(NotSpelled("a set"))]
    );
}

/// Bytes of another spelling, of none, or holding more than one value are refused, and none is
/// read.
///
/// Scenario: the bytes of a role, with the spelling's number changed to the next, taken away,
/// and with a second value beside the role; and bytes that are no JSON.
///
/// Expected behavior:
/// - each is refused, saying what it holds.
#[test]
fn bytes_of_another_spelling_of_none_or_of_two_values_are_refused() {
    let bytes =
        spell::fact(&Fact::Role(role()), keys()).map_or_else(|_| Vec::new(), |fact| fact.written);
    let spelled: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let with = |change: &dyn Fn(&mut serde_json::Map<String, serde_json::Value>)| {
        let mut object = spelled.as_object().cloned().unwrap_or_default();
        change(&mut object);
        serde_json::Value::Object(object).to_string().into_bytes()
    };
    let next = with(&|object| {
        object.insert("spelling".to_owned(), (SPELLING + 1).into());
    });
    let none = with(&|object| {
        object.remove("spelling");
    });
    let two = with(&|object| {
        object.insert("hold".to_owned(), serde_json::Value::Null);
    });

    assert_eq!(
        spell::read_fact(&next),
        Err(Unread(format!(
            "the spelling {}, where 1, 2, 3, 4, 5, 6, 7, 8 and {SPELLING} are read",
            SPELLING + 1
        )))
    );
    assert_eq!(
        spell::read_fact(&none),
        Err(Unread("bytes that name no spelling".to_owned()))
    );
    assert_eq!(
        spell::read_fact(&two),
        Err(Unread(
            "a spelling that holds other than one value".to_owned()
        ))
    );
    assert!(spell::read_fact(b"{").is_err());
    assert_eq!(spell::read_fact(&bytes), Ok(Fact::Role(role())));
}

/// A turn in each of its cases: open, having fetched two tasks, the first by a pull made at 4 and the
/// second by one that keeps no time, and ended by each of the three ends (§4.6).
fn turns() -> Vec<Turn> {
    let fetched = vec![
        Fetched {
            task: id("t1"),
            revision: Revision(4),
            time: Some(Time(4)),
        },
        Fetched {
            task: id("t2"),
            revision: Revision(6),
            time: None,
        },
    ];
    let open = Turn::Open(turn::Open {
        name: Name("work".to_owned()),
        registration: id("h2"),
        incarnation: Generation(2),
        opened: Time(3),
        fetched: fetched.clone(),
    });
    let ended = |by| {
        Turn::Ended(Ended {
            name: Name("work".to_owned()),
            registration: id("h2"),
            incarnation: Generation(2),
            opened: Time(3),
            fetched: fetched.clone(),
            ended: Time(9),
            by,
        })
    };
    let mut every = vec![open];
    every.extend([By::Attend(Revision(8)), By::Hour, By::Registration].map(ended));
    every
}

/// A turn in each of its cases, and what was reported as shown, read back whole from their bytes,
/// and a turn is given to the store with what it is found by.
///
/// Scenario: a turn open, which fetched `t1` at revision 4, at time 4, and `t2` at 6, at no
/// time kept, and the same turn ended
/// by an `attend` at revision 8, by its hour and by its registration (§4.6, §10); and, reported in
/// generation 2, the position 3 shown at a seat and the second custody of a task shown.
///
/// Expected behavior:
/// - each turn reads back equal, whole, and the store is given its registration `h2`, its
///   incarnation 2, its name `work`, the two tasks it fetched at their revisions, and that it is
///   open for the first alone;
/// - the position reads back as 3 and the custody as 2, each of generation 2.
#[test]
fn a_turn_in_each_of_its_cases_and_what_was_reported_as_shown_read_back_whole() {
    let given: Vec<(bool, Vec<store::Fetched>, Result<Turn, Unread>)> = turns()
        .iter()
        .map(|turn| {
            let kept = spell::turn(turn);
            assert_eq!(
                (kept.registration, kept.incarnation, kept.name),
                (id("h2"), Generation(2), Name("work".to_owned()))
            );
            (kept.open, kept.fetched, spell::read_turn(&kept.written))
        })
        .collect();

    let due: Vec<(bool, Vec<store::Fetched>, Result<Turn, Unread>)> = turns()
        .into_iter()
        .map(|turn| {
            let open = matches!(turn, Turn::Open(_));
            let fetched = (kernel::saying::turn::fetched(&turn).iter())
                .map(|pull| store::Fetched {
                    task: pull.task.clone(),
                    revision: pull.revision,
                })
                .collect();
            (open, fetched, Ok(turn))
        })
        .collect();
    assert_eq!(given, due);
    assert_eq!(given.iter().filter(|(open, _, _)| *open).count(), 1);
    let again = Generation(2);
    let place = spell::shown::read_place(&spell::shown::place(again, Head(3)));
    let custody = spell::shown::read_custody(&spell::shown::custody(again, 2));
    assert_eq!(place, Ok((again, Head(3))));
    assert_eq!(custody, Ok((again, 2)));
}

/// The bytes of every value the tests spell, one a line: each fact, then each entry, then each
/// turn, the position shown at a seat, a heartbeat's time and each card, alone and beside what it
/// says; then each gated act and a plan's index, which spelling 7 spells and no earlier one held;
/// then what is owed of wakes at an address and what happened there, which spelling 8 spells and no
/// earlier one held; then the custody a task was shown under, which only spelling 9 holds.
fn spelled() -> Vec<String> {
    let mut facts = vec![Fact::Role(role())];
    facts.extend(holds().into_iter().map(Fact::Hold));
    facts.push(Fact::Message(message()));
    facts.extend(tasks().into_iter().map(Fact::Task));
    let mut written: Vec<Vec<u8>> = facts
        .iter()
        .map(|fact| spell::fact(fact, keys()).map_or_else(|_| Vec::new(), |fact| fact.written))
        .collect();
    written.extend(entries().iter().map(spell::entry));
    written.extend(turns().iter().map(|turn| spell::turn(turn).written));
    written.push(spell::shown::place(Generation(1), Head(3)));
    written.push(spell::beat(Time(60)));
    written.extend(cards::cards().iter().map(spell::door::card));
    written.extend((cards::cards().iter()).map(|card| spell::door::carded(card, cards::SAYS)));
    let mut planned: Vec<Fact> = gated::gated().into_iter().map(Fact::Gated).collect();
    planned.push(Fact::PlanIndex(gated::index()));
    planned.extend(wakes().into_iter().map(Fact::Wakes));
    written
        .extend((planned.iter()).map(|fact| {
            spell::fact(fact, keys()).map_or_else(|_| Vec::new(), |fact| fact.written)
        }));
    written.push(spell::door::looked(looked()));
    written.push(spell::shown::custody(Generation(1), 2));
    written
        .into_iter()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

/// A heartbeat's time reads back whole from its bytes, and bytes of another value hold no heartbeat.
///
/// Scenario: a heartbeat that came at 60 (§1.3); and the position 3 shown at a seat, read as a
/// heartbeat.
///
/// Expected behavior:
/// - the heartbeat reads back as 60;
/// - the position's bytes read as no heartbeat.
#[test]
fn a_heartbeat_s_time_reads_back_whole() {
    let read = spell::read_beat(&spell::beat(Time(60)));
    let other = spell::read_beat(&spell::shown::place(Generation(1), Head(3)));

    assert_eq!(read, Ok(Time(60)));
    assert_eq!(
        other,
        Err(Unread("bytes that hold no heartbeat".to_owned()))
    );
}

/// Spelling 9 writes each value in the bytes it is pinned to, field by field in the order the
/// kernel declares them, whatever else the build holds.
///
/// Scenario: every value of the round trip above, spelled, and each card, alone and beside what it
/// says, then each gated act, a plan's index, what is owed of wakes at an address and what happened
/// there, and the custody a task was shown under; against the bytes kept beside the test in
/// `spell/spelling-9.txt`, one value a line.
///
/// Expected behavior:
/// - each value's bytes are the line pinned for it, so that a spelling changed under its number,
///   or fields written in another order, fail here.
#[test]
fn spelling_nine_writes_each_value_in_the_bytes_it_is_pinned_to() {
    let pinned: Vec<&str> = include_str!("spell/spelling-9.txt").lines().collect();

    assert_eq!(spelled(), pinned);
}

/// An object with a field more than its type, and a number past its type's range, are refused,
/// and neither is read.
///
/// Scenario: the bytes of a role with one field added beside its own; and the bytes of a live hold
/// whose `units`, a number of 32 bits, is 2^32 (§3.2).
///
/// Expected behavior:
/// - the role is refused, as no object of its number of fields;
/// - the hold is refused at its `units`, past 2^32.
#[test]
fn a_field_too_many_and_a_number_past_its_type_are_refused() {
    let changed = |fact: Fact, change: &dyn Fn(&mut serde_json::Value)| {
        let bytes = spell::fact(&fact, keys()).map_or_else(|_| Vec::new(), |fact| fact.written);
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        change(&mut value);
        value.to_string().into_bytes()
    };
    let one_more = changed(Fact::Role(role()), &|value| {
        if let Some(role) = value
            .get_mut("role")
            .and_then(serde_json::Value::as_object_mut)
        {
            role.insert("more".to_owned(), serde_json::Value::Null);
        }
    });
    let past = changed(Fact::Hold(holds().remove(0)), &|value| {
        if let Some(live) = value.pointer_mut("/hold/Live") {
            live["units"] = (u64::from(u32::MAX) + 1).into();
        }
    });

    assert_eq!(
        spell::read_fact(&one_more),
        Err(Unread("a `Role` that is no object of 14 fields".to_owned()))
    );
    assert_eq!(
        spell::read_fact(&past),
        Err(Unread("units: 4294967296, past 2^32".to_owned()))
    );
}

/// A value the spelling does not hold is refused, each where it is wrong, and none is read: a case
/// named twice, a bare case that carries something, a truth where nothing is carried, a list of
/// one item too few or too many for its pair, and a string for a number.
///
/// Scenario: the bytes of the role and of the message above, each changed in one place: the role's
/// `eligible` naming `Any` beside `Principals`; its `matching` carrying `null`; the message's
/// party `Plane` carrying `true`; its first party, a pair of a label and a party, written as a list
/// of one and of three; and the role's `term` written as a string.
///
/// Expected behavior:
/// - each is refused, its `Unread` naming the field and what is wrong there.
#[test]
fn a_value_the_spelling_does_not_hold_is_refused_where_it_is_wrong() {
    let lines = spelled();
    let message = 1 + holds().len();
    let bad = |line: usize, from: &str, to: &str| {
        let text = lines.get(line).map_or("", String::as_str);
        assert!(text.contains(from), "no `{from}` in line {line}");
        text.replacen(from, to, 1).into_bytes()
    };
    let pair =
        "[\"Creditor\",{\"Seat\":{\"space\":\"work\",\"role\":\"agent\",\"point\":\"ana\"}}]";
    let rows = [
        bad(
            0,
            "\"eligible\":{\"Principals\":[\"ana\",\"bo\"]}",
            "\"eligible\":{\"Principals\":[\"ana\",\"bo\"],\"Any\":null}",
        ),
        bad(
            0,
            "\"matching\":\"Interval\"",
            "\"matching\":{\"Interval\":null}",
        ),
        bad(message, "\"Plane\":null", "\"Plane\":true"),
        bad(message, pair, "[\"Creditor\"]"),
        bad(
            message,
            pair,
            &format!("{},\"Witness\"]", pair.trim_end_matches(']')),
        ),
        bad(0, "\"term\":40", "\"term\":\"40\""),
    ];

    let read: Vec<Result<Fact, Unread>> =
        rows.iter().map(|bytes| spell::read_fact(bytes)).collect();

    assert_eq!(
        read,
        [
            "eligible: a `Eligible` that names no case",
            "matching: a `Match` whose case `Interval` carries what it holds not",
            "envelope: parties: a `Plane` that is not `null`",
            "envelope: parties: a `pair` whose case carries no list of 2",
            "envelope: parties: a `pair` whose case carries no list of 2",
            "term: a number that is no whole number from 0",
        ]
        .map(|what| Err(Unread(what.to_owned())))
        .to_vec()
    );
}
