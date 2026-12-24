// SPDX-License-Identifier: Apache-2.0
//! The operator's calls without a server: the order of a restore's and an import's refusals, the
//! heads a backup or an export gives from its records, and the lock wait of a read of every record.

use kernel::shape::ledger::{Bookmark, Generation, Name, Revision, Space};
use store::Error;
use store::kept::export::{Kind, Record};
use store::records::Field;

use super::{Put, READING, heads, stands};
use crate::commit::{BEGIN, lock_wait};

/// An import into a store that holds a ledger is refused before its era, and a restore or an
/// import at an era not after the store's is refused.
///
/// Scenario: what the first flight of a restore and of an import reads under its locks, the
/// store's era 3 and whether a space holds an entry, against the eras 2, 3 and 4 they are given.
///
/// Expected behavior:
/// - an import into a store that holds a ledger is refused as `not_empty`, at every era, a stale
///   one included;
/// - an import into an empty store, and a restore whether or not the store holds a ledger, are
///   refused as `stale_era` at the era 2 or 3, and taken at the era 4.
#[test]
fn an_import_into_a_ledger_is_refused_before_its_era_and_an_era_not_after_the_store_s_is_refused() {
    let asked = [
        (Put::Import, true),
        (Put::Import, false),
        (Put::Restore, true),
        (Put::Restore, false),
    ];

    let answered: Vec<[Result<(), Error>; 3]> = asked
        .iter()
        .map(|(put, held)| [2, 3, 4].map(|era| stands(*put, (3, *held), era)))
        .collect();

    let stale = || [Err(Error::StaleEra), Err(Error::StaleEra), Ok(())];
    assert_eq!(
        answered,
        [
            [
                Err(Error::NotEmpty),
                Err(Error::NotEmpty),
                Err(Error::NotEmpty)
            ],
            stale(),
            stale(),
            stale(),
        ]
    );
}

/// The heads a backup or an export gives are its records' heads, by space.
///
/// Scenario: the records of two spaces' heads, `a` at generation 1 and revision 5 and `b` at
/// generation 2 and revision 9, between the store's time and an entry; then a head's record whose
/// generation is a text.
///
/// Expected behavior:
/// - the heads are `a`'s and `b`'s, in the order of their records, and no other record gives
///   one;
/// - the head whose generation is a text is unreadable.
#[test]
fn the_heads_a_backup_or_an_export_gives_are_its_records_heads_by_space() {
    let head = |space: &str, generation: u64, revision: u64| Record {
        kind: Kind::Head,
        fields: vec![
            Field::Text(space.to_owned()),
            Field::Number(generation),
            Field::Number(revision),
            Field::Number(1),
        ],
    };
    let time = Record {
        kind: Kind::Time,
        fields: vec![Field::Number(1)],
    };
    let entry = Record {
        kind: Kind::Entry,
        fields: vec![Field::Text("a".to_owned())],
    };
    let records = [time, head("a", 1, 5), head("b", 2, 9), entry];
    let mut broken = head("a", 1, 5);
    broken.fields[1] = Field::Text("1".to_owned());

    let given = heads(&records);
    let unreadable = heads(&[broken]);

    let at = |generation, revision| Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    };
    assert_eq!(
        given,
        Ok(vec![
            (Space(Name("a".to_owned())), at(1, 5)),
            (Space(Name("b".to_owned())), at(2, 9)),
        ])
    );
    assert_eq!(unreadable, Err(Error::Unreadable));
}

/// A read of every record waits for a lock as long as a commit does, from the one text that says
/// the store's lock wait: a backup, an export and a restore's plan behind another's lock are
/// refused by the server at its end, not cut by a command's bound on an answer.
///
/// Scenario: the opening of a read of every record, and of a commit's transaction.
///
/// Expected behavior:
/// - each ends with the store's lock wait, ten seconds, and the read's opens one snapshot that
///   writes nothing.
#[test]
fn a_read_of_every_record_waits_for_a_lock_as_long_as_a_commit_does() {
    let waits = lock_wait!();

    assert_eq!(waits, "SET LOCAL lock_timeout = '10s'");
    assert!(BEGIN.ends_with(waits), "{BEGIN}");
    assert!(READING.ends_with(waits), "{READING}");
    assert!(
        READING.starts_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;"),
        "{READING}"
    );
}
