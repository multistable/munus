// SPDX-License-Identifier: Apache-2.0
//! The format of an export held to literals: each kind's byte and fields, and the bytes of an
//! export of no record, so that a change of the format is seen as one.

use crate::records::{Field, Shape};

use super::{Kind, Record, complete, lacking, read, written};

/// Returns a record of a kind whose every field is the least of its type.
fn least(kind: Kind) -> Record {
    let fields = <Kind as crate::records::Kind>::shape(kind)
        .iter()
        .map(|shape| match shape {
            Shape::Number => Field::Number(0),
            Shape::Amount => Field::Amount(0),
            Shape::Text => Field::Text(String::new()),
            Shape::Bytes => Field::Bytes(Vec::new()),
            Shape::Maybe => Field::Maybe(None),
        })
        .collect();
    Record { kind, fields }
}

/// Each kind of an export is its byte and its fields, as these literals.
///
/// Scenario: every kind of record an export holds, in the order of the kinds, each written alone
/// as an export of one record whose fields are the least of their types, and the byte that opens
/// that record read after the opening and the format's number.
///
/// Expected behavior:
/// - the kinds come in this order, each opening its record with its place from 1;
/// - each holds these fields, in this order.
#[test]
fn each_kind_of_an_export_is_its_byte_and_its_fields_as_these_literals() {
    use Shape::{Amount, Bytes, Maybe, Number, Text};
    let opening = b"munus export\n".len() + 8;

    let found: Vec<(Kind, Option<u8>, Vec<Shape>)> = Kind::ALL
        .iter()
        .map(|kind| {
            let bytes = written(&[least(*kind)]).unwrap_or_default();
            let shape = <Kind as crate::records::Kind>::shape(*kind).to_vec();
            (*kind, bytes.get(opening).copied(), shape)
        })
        .collect();

    let kept: Vec<(Kind, Option<u8>, Vec<Shape>)> = vec![
        (Kind::Time, Some(1), vec![Number]),
        (Kind::Head, Some(2), vec![Text, Number, Number, Number]),
        (
            Kind::Entry,
            Some(3),
            vec![Text, Number, Number, Number, Text, Text, Bytes, Bytes],
        ),
        (Kind::Fact, Some(4), vec![Text, Text, Bytes, Number, Maybe]),
        (Kind::Party, Some(5), vec![Text, Text, Text]),
        (Kind::Seat, Some(6), vec![Text, Text, Text, Text]),
        (Kind::Prefix, Some(7), vec![Text, Text, Text, Text]),
        (
            Kind::Interval,
            Some(8),
            vec![Text, Text, Text, Text, Number, Number],
        ),
        (Kind::Every, Some(9), vec![Text, Text, Text]),
        (
            Kind::Appended,
            Some(10),
            vec![Text, Number, Number, Text, Text, Number, Amount],
        ),
        (Kind::SeatHead, Some(11), vec![Text, Text, Number]),
        (
            Kind::Signal,
            Some(12),
            vec![Text, Text, Text, Number, Bytes, Maybe],
        ),
        (
            Kind::Refusal,
            Some(13),
            vec![Text, Text, Text, Text, Number],
        ),
        (Kind::LastAble, Some(14), vec![Text, Number]),
        (Kind::Cursor, Some(15), vec![Text, Text, Number, Number]),
        (Kind::Served, Some(16), vec![Text, Text, Number, Text, Text]),
        (Kind::Worked, Some(17), vec![Text, Text, Number]),
        (Kind::Begun, Some(18), vec![Text, Text, Text]),
        (Kind::Lacks, Some(19), vec![Number]),
        (
            Kind::Counted,
            Some(20),
            vec![Text, Text, Text, Text, Text, Number],
        ),
        (
            Kind::Turn,
            Some(21),
            vec![Text, Text, Number, Text, Number, Bytes],
        ),
        (
            Kind::Fetched,
            Some(22),
            vec![Text, Text, Number, Text, Text, Number],
        ),
    ];
    assert_eq!(found, kept);
}

/// An export of no record is its opening, its format's number and its end, and reads back as
/// none.
///
/// Scenario: an export written of no record, then read back.
///
/// Expected behavior:
/// - its bytes are `munus export` and a line feed, the number 4 in 8 bytes, the end record's byte
///   255, the count 0 in 8 bytes, and the FNV-1a hash of every byte before it;
/// - it reads back as no record.
#[test]
fn an_export_of_no_record_is_its_opening_its_number_and_its_end_and_reads_back_as_none() {
    let mut bytes = b"munus export\n".to_vec();
    bytes.extend_from_slice(&4_u64.to_be_bytes());
    bytes.push(0xff);
    bytes.extend_from_slice(&0_u64.to_be_bytes());
    bytes.extend_from_slice(&0x7f40_3ede_0396_abcc_u64.to_be_bytes());

    let given = written(&[]);
    let back = read(&bytes);

    assert_eq!(given, Ok(bytes));
    assert_eq!(back, Ok(Vec::new()));
}

/// An export is written only of records in the kinds' order.
///
/// Scenario: a store's head and its time, each a record whose fields are the least of their
/// types, given to the writer of an export in that order, which is not the kinds', and then in
/// the kinds' order.
///
/// Expected behavior:
/// - out of the kinds' order, the export is refused as unreadable, and nothing is written;
/// - in their order, it is written, and reads back as the two records, the time first.
#[test]
fn an_export_is_written_only_of_records_in_the_kinds_order() {
    let (head, time) = (least(Kind::Head), least(Kind::Time));

    let disordered = written(&[head.clone(), time.clone()]);
    let ordered = written(&[time.clone(), head.clone()]).and_then(|bytes| read(&bytes));

    assert_eq!(disordered, Err(crate::Error::Unreadable));
    assert_eq!(ordered, Ok(vec![time, head]));
}

/// An export of the first format, which held no item served, no work and no hold begun, is
/// refused by its format.
///
/// Scenario: the bytes of an export of no record in the first format, number 1, whole and with
/// their own hash.
///
/// Expected behavior:
/// - they are refused as of another format, with its number, so that an import never takes a store
///   that held what the first format did not carry as one that held none of it;
/// - the refusal says so in these words, its code `other_format`.
#[test]
fn an_export_of_the_first_format_is_refused() {
    let mut bytes = b"munus export\n".to_vec();
    bytes.extend_from_slice(&1_u64.to_be_bytes());
    bytes.push(0xff);
    bytes.extend_from_slice(&0_u64.to_be_bytes());
    bytes.extend_from_slice(&0xfe6a_f5a1_8743_02f1_u64.to_be_bytes());

    let refused = read(&bytes);

    assert_eq!(refused, Err(crate::Error::OtherFormat(1)));
    assert_eq!(
        refused.map_err(|error| (error.code(), error.to_string())),
        Err((
            "other_format",
            "the export is not in the format this version reads: it is in format 1".to_owned()
        ))
    );
}

/// An export of a store that did not keep a kind is taken as holding none of it, by a store that
/// keeps it and by one that does not.
///
/// Scenario: an export of a store that kept no item served, no work and no hold begun, read by a
/// store that keeps every kind, by one that keeps every kind but the items and the work, and by one
/// that keeps none of the three; the same with a seat's head advanced by 1, read by a store that
/// keeps every kind; and an export that says nothing of what it lacks, read by a store that keeps
/// every kind.
///
/// Expected behavior:
/// - each of the first three takes it, as it takes the export that lacks nothing;
/// - the one whose seat's head advanced is refused as incomplete, with the items served: the items
///   it did not keep are none, and the head advanced past none.
#[test]
fn an_export_of_a_store_that_did_not_keep_a_kind_is_taken_as_holding_none_of_it() {
    let lacked = [Kind::Served, Kind::Worked, Kind::Begun];
    let export = written(&lacking(&lacked)).and_then(|bytes| read(&bytes));
    let records = export.unwrap_or_default();
    let text = |value: &str| Field::Text(value.to_owned());
    let advanced = Record {
        kind: Kind::SeatHead,
        fields: vec![text("a"), text("s"), Field::Number(1)],
    };
    let headed: Vec<Record> = std::iter::once(advanced).chain(records.clone()).collect();

    let answers = [
        complete(&records, |_| true),
        complete(&records, |kind| !lacked[..2].contains(&kind)),
        complete(&records, |kind| !lacked.contains(&kind)),
        complete(&headed, |_| true),
        complete(&[least(Kind::Time)], |_| true),
    ];

    assert_eq!(records.len(), 3);
    assert_eq!(
        answers,
        [
            Ok(()),
            Ok(()),
            Ok(()),
            Err(crate::Error::Incomplete(Kind::Served)),
            Ok(()),
        ]
    );
}

/// A record that names no kind a store can lack is unreadable.
///
/// Scenario: a record of what a store lacks, naming place 0, the place past the last kind, and the
/// place of the record's own kind; each read by a store that keeps no kind. What varies is the
/// place.
///
/// Expected behavior:
/// - each is unreadable.
#[test]
fn a_record_that_names_no_kind_a_store_can_lack_is_unreadable() {
    let naming = |place| Record {
        kind: Kind::Lacks,
        fields: vec![Field::Number(place)],
    };

    let answers = [0, 23, 19].map(|place| complete(&[naming(place)], |_| false));

    assert_eq!(answers, [Err(crate::Error::Unreadable); 3]);
}

/// A seat's head is taken only with exactly the items served to it, where the store keeps them.
///
/// Scenario: an export whose seat `s` of `a` advanced by 2, with no item served, with one, with the
/// two at the places 1 and 2, with two at 1 and 3, with three, and with the two but no head; each
/// read by a store that keeps the items served, and the first by one that does not. What varies is
/// the items and the head.
///
/// Expected behavior:
/// - with none and with one it is refused as incomplete, with the items served, in words that are
///   true of one item of two;
/// - with both it is taken, and the first is taken by a store that keeps no item;
/// - with a gap, with one too many, and with no head, it is unreadable.
#[test]
fn a_seat_s_head_is_taken_only_with_exactly_the_items_served_to_it() {
    let text = |value: &str| Field::Text(value.to_owned());
    let head = Record {
        kind: Kind::SeatHead,
        fields: vec![text("a"), text("s"), Field::Number(2)],
    };
    let export = |head: &[Record], places: &[u64]| {
        let items = places.iter().map(|place| Record {
            kind: Kind::Served,
            fields: vec![
                text("a"),
                text("s"),
                Field::Number(*place),
                text("task"),
                text("t"),
            ],
        });
        head.iter().cloned().chain(items).collect::<Vec<_>>()
    };
    let one = std::slice::from_ref(&head);

    let kept = [
        export(one, &[]),
        export(one, &[1]),
        export(one, &[1, 2]),
        export(one, &[1, 3]),
        export(one, &[1, 2, 3]),
        export(&[], &[1, 2]),
    ]
    .map(|records| complete(&records, |_| true));
    let unkept = complete(&export(one, &[]), |kind| kind != Kind::Served);

    let incomplete = Err(crate::Error::Incomplete(Kind::Served));
    let unreadable = Err(crate::Error::Unreadable);
    assert_eq!(
        kept,
        [
            incomplete,
            incomplete,
            Ok(()),
            unreadable,
            unreadable,
            unreadable
        ]
    );
    assert_eq!(unkept, Ok(()));
    assert_eq!(
        kept[1].map_err(|error| error.to_string()),
        Err(
            "what is taken is of a store that kept less than the store it is taken into keeps: not \
             every record of `served`"
                .to_owned()
        )
    );
}
