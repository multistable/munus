// SPDX-License-Identifier: Apache-2.0
//! How a store on a file is made and opened again: the one opener that makes the file in the
//! write-ahead log, a file opened again only where it holds a store at the version the store
//! reads, a file whose pages another hand overwrote, what a store on a file lacks, its time shared
//! by every place on the file, and handles opened at once.

use std::fs::OpenOptions;
use std::io::{Seek, SeekFrom, Write};
use std::sync::{Arc, Barrier};
use std::thread;

use kernel::shape::ledger::Time;
use munus_store_embedded::{Clock, File, Unopened};
use rusqlite::Connection;
use store::{Capability, Cause, Code, Commit, Error, Ledger, Store};

use crate::factory::{Backward, drive};
use crate::files::{path, remove};
use crate::fixture::{at, one};

/// A clock that stands at the time it is given.
struct At(u64);

impl Clock for At {
    fn now(&self) -> Time {
        Time(self.0)
    }
}

/// Returns what one pragma answers on a connection of the test's own on a file, as text.
fn pragma(file: &std::path::Path, name: &str) -> String {
    Connection::open(file)
        .unwrap()
        .query_row(
            &format!("SELECT CAST({name} AS TEXT) FROM pragma_{name}"),
            [],
            |row| row.get(0),
        )
        .unwrap()
}

/// The opener makes the file in the write-ahead log, at the store's version, and refuses a file
/// that holds a store.
///
/// Scenario: a store is made on a new file, and the file is read by a connection of the test's
/// own; then a store is asked to be made again on the same file.
///
/// Expected behavior:
/// - the file's journal is the write-ahead log, and its schema is at version 13;
/// - the second making answers `unavailable`, and the file is still at version 13.
#[test]
fn the_opener_makes_the_file_in_the_write_ahead_log_and_refuses_a_file_that_holds_a_store() {
    let file = path("made.db");
    remove(&file);

    drop(File::new(&file, Backward::default()).unwrap());
    let made = (pragma(&file, "journal_mode"), pragma(&file, "user_version"));
    let again = File::new(&file, Backward::default()).err();

    assert_eq!(made, ("wal".to_owned(), "13".to_owned()));
    assert_eq!(
        (again, pragma(&file, "user_version")),
        (Some(Unopened::Store(Error::Unavailable)), "13".to_owned())
    );
    remove(&file);
}

/// A file is opened again only where it holds a store in the write-ahead log at the store's
/// version.
///
/// Scenario: a store is asked to be opened again on a file that does not exist; on a file that
/// SQLite alone made, in its default journal; on a store's file whose schema a connection of the
/// test's own set back to version 5, an earlier one, with a handle asked of a place opened
/// before that; and on one set on to version 14, as a later store would leave it.
///
/// Expected behavior:
/// - the missing file answers `unusable`, a file that cannot be opened, named `SQLITE_CANTOPEN`;
/// - the file in the default journal is refused for its journal, `delete` where the store gives
///   `wal`;
/// - the file at version 5 is refused, saying it holds version 5 and the store reads version 13;
/// - the handle on it answers `unreadable`;
/// - the file at version 14 is refused, saying it holds version 14.
#[test]
fn a_file_is_opened_again_only_where_it_holds_a_store_in_the_write_ahead_log_at_its_version() {
    let (missing, plain) = (path("missing.db"), path("plain.db"));
    let (older, later) = (path("older.db"), path("later.db"));
    for each in [&missing, &plain, &older, &later] {
        remove(each);
    }
    Connection::open(&plain)
        .unwrap()
        .execute_batch("CREATE TABLE t (x INTEGER)")
        .unwrap();
    let before = File::new(&older, Backward::default()).unwrap();
    drop(File::new(&later, Backward::default()).unwrap());
    for (each, version) in [(&older, 5), (&later, 14)] {
        Connection::open(each)
            .unwrap()
            .pragma_update(None, "user_version", version)
            .unwrap();
    }

    let opened =
        [&missing, &plain, &older, &later].map(|each| File::at(each, Backward::default()).err());
    let handle = before.open().err();

    let journal = Unopened::Setting {
        setting: "journal_mode",
        answered: "delete".to_owned(),
        given: "wal".to_owned(),
    };
    let version = Unopened::Version {
        holds: 5,
        reads: 13,
    };
    assert_eq!(
        opened,
        [
            Some(Unopened::Store(Error::Unusable(Cause::Unopenable(
                Code::Sqlite("SQLITE_CANTOPEN")
            )))),
            Some(journal),
            Some(version.clone()),
            Some(Unopened::Version {
                holds: 14,
                reads: 13
            })
        ]
    );
    assert_eq!(
        version.to_string(),
        "the file holds the store's schema at version 5, and the store reads version 13"
    );
    assert_eq!(handle, Some(Error::Unreadable));
    for each in [&missing, &plain, &older, &later] {
        remove(each);
    }
}

/// The opener leaves a file that holds another database, or that is no database, as it was.
///
/// Scenario: a store is asked to be made on a file where SQLite alone made a database of a table
/// of its own, at version 0 and in its default journal, and on a file of a thousand bytes that is
/// no database.
///
/// Expected behavior:
/// - the making on the other database answers `unavailable`, and the one on the file that is
///   no database answers `unusable`, corrupt, named `SQLITE_NOTADB`;
/// - the database keeps its journal, `delete`, and its one table, and gains none of the store's;
/// - the file that is no database keeps its bytes.
#[test]
fn the_opener_leaves_a_file_that_holds_another_database_or_none_as_it_was() {
    let (other, none) = (path("other database.db"), path("no database.db"));
    for each in [&other, &none] {
        remove(each);
    }
    Connection::open(&other)
        .unwrap()
        .execute_batch("CREATE TABLE theirs (x INTEGER)")
        .unwrap();
    let bytes = vec![b'x'; 1000];
    std::fs::write(&none, &bytes).unwrap();

    let made = [&other, &none].map(|each| File::new(each, Backward::default()).err());

    let corrupt = Error::Unusable(Cause::Corrupt(Code::Sqlite("SQLITE_NOTADB")));
    assert_eq!(
        made,
        [
            Some(Unopened::Store(Error::Unavailable)),
            Some(Unopened::Store(corrupt))
        ]
    );
    let tables: Vec<String> = Connection::open(&other)
        .unwrap()
        .prepare("SELECT name FROM sqlite_schema")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        (pragma(&other, "journal_mode"), tables),
        ("delete".to_owned(), vec!["theirs".to_owned()])
    );
    assert_eq!(std::fs::read(&none).unwrap(), bytes);
    for each in [&other, &none] {
        remove(each);
    }
}

/// A handle on a file whose journal is no longer the write-ahead log is unavailable.
///
/// Scenario: a store is made on a file and its place kept; then a connection of the test's own
/// sets the file's journal to `DELETE`, and a handle is asked of the place through the port's own
/// error, as a host asks it. A setting not taken is the connection's, not what the file holds.
///
/// Expected behavior:
/// - the handle answers `unavailable`, and not `unreadable`.
#[test]
fn a_handle_on_a_file_whose_journal_is_no_longer_the_write_ahead_log_is_unavailable() {
    let file = path("journal moved.db");
    remove(&file);
    let place = File::new(&file, Backward::default()).unwrap();
    Connection::open(&file)
        .unwrap()
        .pragma_update_and_check(None, "journal_mode", "DELETE", |row| {
            row.get::<_, String>(0)
        })
        .unwrap();

    let handle = place.open().err();

    assert_eq!(handle, Some(Error::Unavailable));
    remove(&file);
}

/// A store on a file lacks failover, and nothing else.
///
/// Scenario: a handle on a store on a file is asked what it lacks: it keeps what it commits,
/// serves several writers, takes a backup and a restore, and has no replica.
///
/// Expected behavior:
/// - it lacks failover, and nothing else.
#[test]
fn a_store_on_a_file_lacks_failover_and_nothing_else() {
    let file = path("lacks.db");
    remove(&file);
    let store = File::new(&file, Backward::default())
        .unwrap()
        .open()
        .unwrap();

    let lacks = store.lacks().to_vec();

    assert_eq!(lacks, [Capability::Failover]);
    remove(&file);
}

/// The store's time is kept in the file, so every place on it shares it.
///
/// Scenario: two places on one file stand for two processes, since they share nothing in
/// memory: the first's clock reads 100, the second's 50; each reads the store's time once, the
/// first and then the second (§1.1).
///
/// Expected behavior:
/// - the first reads 100;
/// - the second reads 100 too, and not its own clock's 50.
#[test]
fn the_store_s_time_is_kept_in_the_file_so_every_place_on_it_shares_it() {
    let file = path("time.db");
    remove(&file);
    let first = File::new(&file, At(100)).unwrap().open().unwrap();
    let second = File::at(&file, At(50)).unwrap().open().unwrap();

    let read = [drive(first.time()), drive(second.time())];

    assert_eq!(read, [Ok(Time(100)), Ok(Time(100))]);
    remove(&file);
}

/// The store's time is written only when the clock is past it.
///
/// Scenario: a handle on a store on a file whose clock stands at 100 reads the store's time once,
/// which writes it; then a connection of the test's own takes the file's write lock and holds it
/// while the handle reads the time three times more (§1.1). A read that wrote would wait for the
/// lock past the busy timeout.
///
/// Expected behavior:
/// - the first read gives 100;
/// - each read under the held lock gives 100 at once, since none of them writes.
#[test]
fn the_store_s_time_is_written_only_when_the_clock_is_past_it() {
    let file = path("time written.db");
    remove(&file);
    let store = File::new(&file, At(100)).unwrap().open().unwrap();
    let first = drive(store.time());
    let holder = Connection::open(&file).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();

    let held: Vec<_> = (0..3).map(|_| drive(store.time())).collect();

    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(first, Ok(Time(100)));
    assert_eq!(held, [Ok(Time(100)), Ok(Time(100)), Ok(Time(100))]);
    drop(store);
    remove(&file);
}

/// Handles opened at once on one file are each taken, and their racing commits land once.
///
/// Scenario: a store is made on a file; then eight threads, released together, each open it
/// again, take a handle and commit a step of their own on the empty head. No connection but the
/// opener's sets the journal, so none of them meets the lock that connections setting it at once
/// meet.
///
/// Expected behavior:
/// - every opening and every handle is taken;
/// - one step lands at (1, 1), and each other is told the head moved there.
#[test]
fn handles_opened_at_once_on_one_file_are_each_taken_and_their_racing_commits_land_once() {
    let file = path("at once.db");
    remove(&file);
    drop(File::new(&file, Backward::default()).unwrap());
    let together = Arc::new(Barrier::new(8));

    let racing: Vec<_> = (0..8)
        .map(|writer| {
            let (file, together) = (file.clone(), Arc::clone(&together));
            thread::spawn(move || {
                together.wait();
                let store = File::at(&file, Backward::default())
                    .map_err(Error::from)?
                    .open()?;
                drive(store.commit(one(at(0, 0), at(1, 1), 1, &format!("w{writer}"))))
            })
        })
        .collect();
    let mut answers: Vec<_> = racing
        .into_iter()
        .map(|each| each.join().unwrap())
        .collect();
    answers.sort_by_key(|answer| format!("{answer:?}"));

    let mut due = vec![Ok(Commit::Landed(at(1, 1)))];
    due.extend((0..7).map(|_| Ok(Commit::Moved(store::Moved::Head { now: at(1, 1) }))));
    due.sort_by_key(|answer| format!("{answer:?}"));
    assert_eq!(answers, due);
    remove(&file);
}

/// A file of the seventh version, which holds no count of the holds begun, is opened by no path and
/// left as it was, so that no hold is ever numbered again.
///
/// Scenario: a store's file set back to the seventh version by a connection of the test's own, the
/// four tables that version lacks taken away, with a hold's fact in it; a place opened before that
/// is asked for a handle, and the file is asked to be opened again and to be made anew (§3.3, rule
/// 3).
///
/// Expected behavior:
/// - opened again, it is refused: the file holds version 7, and the store reads version 13;
/// - the handle answers `unreadable`, and the making `unavailable`;
/// - the file is still at version 7, and holds no table of the holds begun.
#[test]
fn a_file_of_the_seventh_version_is_opened_by_no_path_and_left_as_it_was() {
    let seventh = path("seventh.db");
    remove(&seventh);
    let before = File::new(&seventh, Backward::default()).unwrap();
    Connection::open(&seventh)
        .unwrap()
        .execute_batch(
            "DROP TABLE served; DROP TABLE worked; DROP TABLE begun; DROP TABLE counted; PRAGMA user_version = 7;
             INSERT INTO fact (space, id, written, revision) VALUES ('a', 'h', x'68', 1);",
        )
        .unwrap();

    let again = File::at(&seventh, Backward::default()).err();
    let handle = before.open().err();
    let anew = File::new(&seventh, Backward::default()).err();

    assert_eq!(
        again.map(|refused| refused.to_string()),
        Some(
            "the file holds the store's schema at version 7, and the store reads version 13"
                .to_owned()
        )
    );
    assert_eq!(
        (handle, anew),
        (
            Some(Error::Unreadable),
            Some(Unopened::Store(Error::Unavailable))
        )
    );
    let tables: i64 = Connection::open(&seventh)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name = 'begun'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        (pragma(&seventh, "user_version"), tables),
        ("7".to_owned(), 0)
    );
}

/// A file whose pages another hand overwrote answers a corrupt store, where a handle is opened on
/// the place the store was served from and where the store is opened again.
///
/// Scenario: a store on a file, its schema made and one step committed, its one handle then
/// dropped, which leaves every page in the file; every byte past the file's first page, which
/// holds its header and its schema, overwritten by another hand; a new handle opened on the place,
/// then the store opened again on the file.
///
/// Expected behavior:
/// - the handle answers `unusable`, corrupt, named `SQLITE_CORRUPT`, its file's header whole;
/// - the opening again is refused the same: no call made again reads the store.
#[test]
fn a_file_whose_pages_were_overwritten_answers_corrupt() {
    let file = path("overwritten.db");
    remove(&file);
    let place = File::new(&file, Backward::default()).unwrap();
    let landed = drive(
        place
            .open()
            .unwrap()
            .commit(one(at(0, 0), at(1, 1), 1, "e1")),
    );
    let mut written = OpenOptions::new().write(true).open(&file).unwrap();
    let length = written.metadata().unwrap().len();
    written.seek(SeekFrom::Start(4096)).unwrap();
    written
        .write_all(&vec![0xff; usize::try_from(length - 4096).unwrap()])
        .unwrap();
    written.sync_all().unwrap();
    drop(written);

    let handle = place.open().map(drop);
    let again = File::at(&file, Backward::default()).map(drop);

    let corrupt = Error::Unusable(Cause::Corrupt(Code::Sqlite("SQLITE_CORRUPT")));
    assert!(matches!(landed, Ok(Commit::Landed(_))), "{landed:?}");
    assert_eq!(handle, Err(corrupt));
    assert_eq!(again, Err(Unopened::Store(corrupt)));
    remove(&file);
}
