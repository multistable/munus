// SPDX-License-Identifier: Apache-2.0
//! The operator without the storage suite: a copy at one revision while another handle commits
//! inside it, a restore that fails inside its transaction, the triggers after a restore, what a
//! restore and an import refuse, a write-ahead image, the bytes of an export, and a signal decided
//! at a revision a restore lost and the plane issued again; in `after`, what a store does after a
//! copy; in `lacks`, an export of a store that keeps less; in `version`, an image at another version
//! read as another format; and, in `records`, what an export's records hold, field by field.

mod after;
mod lacks;
mod records;
mod version;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use kernel::shape::ledger::{Bookmark, Generation, Id, Revision, Signal, Time};
use rusqlite::Connection;
use store::{Beside, Commit, Courier, Due, Era, Error, Fact, Kept, Keys, Ledger, Recorded, Step};

use super::{exported, image, imported, restored};
use crate::courier::tests::{Still, answered, space};
use crate::scratch::{Scratch, own};
use crate::{Clock, Embedded, File, Memory};

/// Returns the bookmark of a generation and a revision.
const fn at(generation: u64, revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    }
}

/// Returns the step in `a` at `era` of one entry at `place` on the head `on`, which makes or moves
/// the fact `f` to fall due at `due`, or moves no fact.
fn step(era: u64, on: Bookmark, place: Bookmark, due: Option<u64>) -> Step {
    let facts = due.map_or_else(Vec::new, |due| {
        vec![Fact {
            id: Id("f".to_owned()),
            made: false,
            written: b"f".to_vec(),
            keys: Keys {
                due: Some(Time(due)),
                ..Keys::default()
            },
        }]
    });
    Step {
        space: space(),
        era: Era(era),
        expected: on,
        signals: Vec::new(),
        entries: vec![Recorded {
            at: place,
            time: Time(place.revision.0),
            author: kernel::shape::parties::Author::Plane(kernel::shape::parties::Plane),
            id: Id(format!("r{}", place.revision.0)),
            written: b"entry".to_vec(),
            content: b"content".to_vec(),
        }],
        facts,
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
        values: Vec::new(),
    }
}

/// Commits steps at (1, 1) to (1, `last`) at era 0, none moving a fact.
fn steps(store: &Embedded<Still>, last: u64) {
    for k in 1..=last {
        let on = if k == 1 { at(0, 0) } else { at(1, k - 1) };
        let landed = answered(store.commit(step(0, on, at(1, k), None)));
        assert_eq!(landed, Ok(Commit::Landed(at(1, k))));
    }
}

/// Returns a handle on a new store in memory of the calling test's own under the name given.
fn memory(name: &str) -> Embedded<Still> {
    Memory::new(&own(name), Still).unwrap().open().unwrap()
}

/// Returns the era and the head of `a` a store reads.
fn read(store: &Embedded<Still>) -> (Era, Bookmark) {
    let read = answered(store.read(&space(), store::By::Facts(vec![Id("f".to_owned())]))).unwrap();
    (read.era, read.head)
}

/// Returns a new store in memory that holds steps at (1, 1) and (1, 2), backed up, and then one at
/// (1, 3), with the backup.
fn backed_then_third(name: &str) -> (Embedded<Still>, Vec<u8>) {
    let store = memory(name);
    steps(&store, 2);
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let third = answered(store.commit(step(0, at(1, 2), at(1, 3), None)));
    assert_eq!(third, Ok(Commit::Landed(at(1, 3))));
    (store, bytes)
}

/// Returns what SQLite answers to a change and a removal of every entry, on a connection.
fn changed(connection: &Connection) -> [Result<usize, String>; 2] {
    let answer = |query: &str| {
        connection
            .execute(query, [])
            .map_err(|error| error.to_string())
    };
    [
        answer("UPDATE entry SET written = CAST('changed' AS BLOB)"),
        answer("DELETE FROM entry"),
    ]
}

/// The refusals of an entry's change and removal, as SQLite gives them.
fn refused() -> [Result<usize, String>; 2] {
    [
        Err("an entry never changes".to_owned()),
        Err("an entry is never removed".to_owned()),
    ]
}

/// A backup and an export are each at one revision while another handle commits inside them.
///
/// Scenario: a store on a file holds two steps, and a backup and then an export are each taken
/// on one handle while, inside the read transaction of each, after its heads are read and before
/// what it copies, another handle commits the next step; each copy is put into a new store in
/// memory, by a restore and by an import.
///
/// Expected behavior:
/// - each commit inside a copy lands, at (1, 3) and at (1, 4);
/// - the backup gives the head (1, 2), and the store restored from it reads at that head;
/// - the export gives the head (1, 3), and the store imported from it reads at that head.
#[test]
fn a_backup_and_an_export_are_each_at_one_revision_while_another_handle_commits_inside_them() {
    let scratch = Scratch::new("one revision");
    let place = File::new(&scratch.path("store.db"), Still).unwrap();
    let (copying, writing) = (place.open().unwrap(), place.open().unwrap());
    steps(&writing, 2);
    let mut landed = Vec::new();
    let mut commit_next = |next: u64| {
        let on = at(1, next - 1);
        landed.push(answered(writing.commit(step(0, on, at(1, next), None))));
    };

    let (backed, bytes) = image(&mut copying.connection(), &mut |_| {
        commit_next(3);
        Ok(())
    })
    .unwrap();
    let (exported_at, export) = exported(&mut copying.connection(), &mut |_| {
        commit_next(4);
        Ok(())
    })
    .unwrap();
    let restored_into = memory("restored at one revision");
    let restored_at = restored(&mut restored_into.connection(), bytes, 1, &mut |_| Ok(()));
    let imported_into = memory("imported at one revision");
    let records = super::export::read(&export).unwrap();
    let imported_at = imported(&mut imported_into.connection(), &records, 1);

    assert_eq!(
        landed,
        [Ok(Commit::Landed(at(1, 3))), Ok(Commit::Landed(at(1, 4)))]
    );
    assert_eq!(backed, [(space(), at(1, 2))]);
    assert_eq!(restored_at, Ok(vec![(space(), at(1, 2))]));
    assert_eq!(read(&restored_into), (Era(1), at(1, 2)));
    assert_eq!(exported_at, [(space(), at(1, 3))]);
    assert_eq!(imported_at, Ok(vec![(space(), at(1, 3))]));
    assert_eq!(read(&imported_into), (Era(1), at(1, 3)));
}

/// A restore that fails inside its transaction puts nothing back and turns the triggers on again.
///
/// Scenario: a store in memory holds two steps and is backed up, then holds a third; a restore of
/// the backup at era 1 fails at the crate's test point inside its transaction, once every table
/// is replaced and while the triggers are off; then the same connection is asked in SQL to change
/// and to remove every entry.
///
/// Expected behavior:
/// - the restore answers what the point answered, `unavailable`;
/// - the store reads at era 0 and the head (1, 3), as before it;
/// - the change and the removal are each refused by the store's triggers.
#[test]
fn a_restore_that_fails_inside_its_transaction_puts_nothing_back_and_turns_the_triggers_on_again() {
    let (store, bytes) = backed_then_third("a restore that fails");

    let answer = restored(&mut store.connection(), bytes, 1, &mut |_| {
        Err(Error::Unavailable)
    });

    assert_eq!(answer, Err(Error::Unavailable));
    assert_eq!(read(&store), (Era(0), at(1, 3)));
    assert_eq!(changed(&store.connection()), refused());
}

/// After a restore that lands, the triggers refuse an entry's change and removal again.
///
/// Scenario: a store in memory holds two steps and is backed up, then holds a third; the backup is
/// restored at era 1; then the same connection is asked in SQL to change and to remove every
/// entry.
///
/// Expected behavior:
/// - the restore lands at the head (1, 2), and the store reads at era 1;
/// - the change and the removal are each refused by the store's triggers.
#[test]
fn after_a_restore_that_lands_the_triggers_refuse_an_entry_s_change_and_removal_again() {
    let (store, bytes) = backed_then_third("a restore that lands");

    let answer = restored(&mut store.connection(), bytes, 1, &mut |_| Ok(()));

    assert_eq!(answer, Ok(vec![(space(), at(1, 2))]));
    assert_eq!(read(&store), (Era(1), at(1, 2)));
    assert_eq!(changed(&store.connection()), refused());
}

/// Returns an image with the four bytes at `from` set to a big-endian number.
fn with(image: &[u8], from: usize, number: u32) -> Vec<u8> {
    let mut changed = image.to_vec();
    changed[from..from + 4].copy_from_slice(&number.to_be_bytes());
    changed
}

/// A restore refuses an image cut, broken, of another version or of another database, and an
/// export.
///
/// Scenario: a store in memory holds two steps and is backed up and exported; a new store in
/// memory is asked to restore, at era 1, its first 100 bytes, its first half, all but its last
/// page, the image with the type of its second page's b-tree overwritten, which keeps its length
/// and leaves SQLite's own check to find it, the image whose schema's version is one past the
/// store's and one before it, the image whose version-valid-for is not its change counter, the
/// image of another database, the image of another database at
/// the store's version, and the export. What varies is the bytes.
///
/// Expected behavior:
/// - each answers `unreadable`;
/// - the new store still reads at era 0 with no entry.
#[test]
fn a_restore_refuses_an_image_cut_broken_of_another_version_or_another_database_and_an_export() {
    let store = memory("refused bytes");
    steps(&store, 2);
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let (_, export) = exported(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let page = usize::from(u16::from_be_bytes([bytes[16], bytes[17]]));
    let version = u32::try_from(crate::schema::version()).unwrap();
    let mut broken = bytes.clone();
    broken[page] = 0x55;
    let other = {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch("CREATE TABLE other (x); INSERT INTO other VALUES (1);")
            .unwrap();
        connection.serialize("main").unwrap().to_vec()
    };
    let another = {
        let mut connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(&format!(
                "CREATE TABLE other (x); PRAGMA user_version = {version};"
            ))
            .unwrap();
        connection.serialize("main").unwrap().to_vec()
    };
    let cases = [
        bytes[..100].to_vec(),
        bytes[..bytes.len() / 2].to_vec(),
        bytes[..bytes.len() - page].to_vec(),
        broken,
        with(&bytes, 60, version + 1),
        with(&bytes, 60, version - 1),
        with(&bytes, 92, 0),
        other,
        another,
        export,
    ];
    let into = memory("refusing");

    let answers: Vec<_> = cases
        .into_iter()
        .map(|case| restored(&mut into.connection(), case, 1, &mut |_| Ok(())))
        .collect();

    assert_eq!(answers, vec![Err(Error::Unreadable); 10]);
    assert_eq!(read(&into), (Era(0), at(0, 0)));
}

/// A backup on a file is an image in the write-ahead log, which restores into a store in memory.
///
/// Scenario: a store on a file holds two steps and is backed up; the backup is restored at era 1
/// into a new store in memory, which keeps no write-ahead log.
///
/// Expected behavior:
/// - the image's two journal bytes say the write-ahead log, 2 and 2;
/// - the restore lands at the head (1, 2), and the store reads at era 1.
#[test]
fn a_backup_on_a_file_is_an_image_in_the_write_ahead_log_which_restores_into_memory() {
    let scratch = Scratch::new("write-ahead image");
    let place = File::new(&scratch.path("store.db"), Still).unwrap();
    let store = place.open().unwrap();
    steps(&store, 2);
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let journal = (bytes[18], bytes[19]);
    let into = memory("from a write-ahead image");

    let answer = restored(&mut into.connection(), bytes, 1, &mut |_| Ok(()));

    assert_eq!(journal, (2, 2));
    assert_eq!(answer, Ok(vec![(space(), at(1, 2))]));
    assert_eq!(read(&into), (Era(1), at(1, 2)));
}

/// Returns the 64-bit FNV-1a hash of bytes, as the format states it.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Returns an export's bytes with the eight bytes at `from` set to `number`, its hash made again.
fn rehashed(export: &[u8], from: usize, number: u64) -> Vec<u8> {
    let mut changed = export[..export.len() - 8].to_vec();
    changed[from..from + 8].copy_from_slice(&number.to_be_bytes());
    let hash = fnv(&changed);
    changed.extend_from_slice(&hash.to_be_bytes());
    changed
}

/// An import refuses an export cut, changed, of another format, or with a count that is not its
/// own, and a backup.
///
/// Scenario: a store in memory holds two steps and is exported and backed up; the export's bytes
/// are read as an import reads them: its first half, all but its last byte, one byte changed in
/// its middle, the format's number 5 and the count of records one more, each with its hash made
/// again, the backup, an export whose head comes before its time, one with a byte after its end
/// record's count, and one whose interval's first number is after its last, each hash right. What
/// varies is the bytes.
///
/// Expected behavior:
/// - the one in another format is refused as of that format, number 5, and each other is
///   unreadable;
/// - the export as written reads back.
#[test]
fn an_import_refuses_an_export_cut_changed_of_another_format_or_counted_otherwise_and_a_backup() {
    let store = memory("refused exports");
    steps(&store, 2);
    let (_, export) = exported(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let mut flipped = export.clone();
    flipped[export.len() / 2] ^= 0x55;
    let counted = export.len() - 16;
    let records = super::export::read(&export).unwrap().len();
    let cases = [
        export[..export.len() / 2].to_vec(),
        export[..export.len() - 1].to_vec(),
        flipped,
        rehashed(&export, 13, 5),
        rehashed(&export, counted, u64::try_from(records).unwrap() + 1),
        bytes,
        disordered(),
        trailing(&export),
        backwards(),
    ];

    let answers: Vec<_> = cases.iter().map(|case| import_of(case)).collect();

    let mut due = vec![Some(Error::Unreadable); 9];
    due[3] = Some(Error::OtherFormat(5));
    assert_eq!(answers, due);
    assert_eq!(
        super::export::read(&export).map(|read| read.len()),
        Ok(records)
    );
}

/// Returns what an import makes of bytes: refused as unreadable before the store is written, or
/// taken into a new store in memory.
fn import_of(bytes: &[u8]) -> Option<Error> {
    let records = match super::export::read(bytes) {
        Ok(records) => records,
        Err(error) => return Some(error),
    };
    imported(&mut memory("an import refused").connection(), &records, 1).err()
}

/// Returns an export's bytes with a byte after its end record's count, its hash made again.
fn trailing(export: &[u8]) -> Vec<u8> {
    let mut changed = export[..export.len() - 8].to_vec();
    changed.push(0);
    let hash = fnv(&changed);
    changed.extend_from_slice(&hash.to_be_bytes());
    changed
}

/// Returns an export of the store's time and an interval a fact covers whose first number is
/// after its last, its count and hash right.
fn backwards() -> Vec<u8> {
    let number = |bytes: &mut Vec<u8>, value: u64| bytes.extend_from_slice(&value.to_be_bytes());
    let text = |bytes: &mut Vec<u8>, value: &str| {
        bytes.extend_from_slice(&u64::try_from(value.len()).unwrap_or(0).to_be_bytes());
        bytes.extend_from_slice(value.as_bytes());
    };
    let mut bytes = b"munus export\n".to_vec();
    number(&mut bytes, 4);
    bytes.push(1);
    number(&mut bytes, 0);
    bytes.push(8);
    for value in ["a", "f", "1:a4:lock", "x"] {
        text(&mut bytes, value);
    }
    number(&mut bytes, 9);
    number(&mut bytes, 3);
    bytes.push(0xff);
    number(&mut bytes, 2);
    let hash = fnv(&bytes);
    bytes.extend_from_slice(&hash.to_be_bytes());
    bytes
}

/// Returns an export of a head and then the store's time, out of the kinds' order, its count and
/// hash right.
fn disordered() -> Vec<u8> {
    let number = |bytes: &mut Vec<u8>, value: u64| bytes.extend_from_slice(&value.to_be_bytes());
    let mut bytes = b"munus export\n".to_vec();
    number(&mut bytes, 4);
    bytes.push(2);
    number(&mut bytes, 1);
    bytes.push(b'a');
    for value in [1, 1, 1] {
        number(&mut bytes, value);
    }
    bytes.push(1);
    number(&mut bytes, 0);
    bytes.push(0xff);
    number(&mut bytes, 2);
    let hash = fnv(&bytes);
    bytes.extend_from_slice(&hash.to_be_bytes());
    bytes
}

/// The export of a store that holds nothing is these bytes.
///
/// Scenario: a new store in memory, whose time was never read, is exported: the format's opening,
/// its number, the store's time, the end record and the hash over every byte before it.
///
/// Expected behavior:
/// - the bytes are `munus export`, a line feed, the number 4, the time record (kind 1) of 0, the
///   end record (byte 255) counting one record, and the hash.
#[test]
fn the_export_of_a_store_that_holds_nothing_is_these_bytes() {
    let store = memory("an empty export");
    let mut due = b"munus export\n".to_vec();
    due.extend_from_slice(&4_u64.to_be_bytes());
    due.push(1);
    due.extend_from_slice(&0_u64.to_be_bytes());
    due.push(0xff);
    due.extend_from_slice(&1_u64.to_be_bytes());
    let hash = fnv(&due);
    due.extend_from_slice(&hash.to_be_bytes());

    let (heads, export) = exported(&mut store.connection(), &mut |_| Ok(())).unwrap();

    assert_eq!(heads, []);
    assert_eq!(export, due);
}

/// A signal decided at a revision a restore lost, which the plane issued again under the next
/// generation, moves no due time.
///
/// Scenario: a store in memory holds a step at (1, 1) that makes `f` due at 100, and is backed
/// up; a step at (1, 2) moves `f` to 300; the backup is restored at era 1, and the plane's entry
/// lands at (2, 2), at a revision issued before the restore, as no plane should. A heartbeat about
/// `f` decided at (1, 2) stating 50 is kept, then one decided at (2, 2) stating 60.
///
/// Expected behavior:
/// - after the first, `f` is still due at 100: the entry at revision 2 is of generation 2;
/// - after the second, `f` is due at 60.
#[test]
fn a_signal_decided_at_a_revision_a_restore_lost_and_the_plane_issued_again_moves_nothing() {
    let store = memory("a revision issued again");
    let made = answered(store.commit(step(0, at(0, 0), at(1, 1), Some(100))));
    assert_eq!(made, Ok(Commit::Landed(at(1, 1))));
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    let moved = answered(store.commit(step(0, at(1, 1), at(1, 2), Some(300))));
    assert_eq!(moved, Ok(Commit::Landed(at(1, 2))));
    restored(&mut store.connection(), bytes, 1, &mut |_| Ok(())).unwrap();
    let again = answered(store.commit(step(1, at(1, 1), at(2, 2), None)));
    assert_eq!(again, Ok(Commit::Landed(at(2, 2))));
    let (f, beat) = (Id("f".to_owned()), Signal::Heartbeat);
    let kept = |due: u64| Kept {
        at: Time(5),
        value: b"beat".to_vec(),
        due: Some(Time(due)),
    };
    let due = |at: u64| {
        Ok(vec![Due {
            space: space(),
            about: Id("f".to_owned()),
            at: Time(at),
        }])
    };

    answered(store.keep(&space(), beat, &f, kept(50), at(1, 2))).unwrap();
    let lost = answered(store.due(Time(1000), None, 10));
    answered(store.keep(&space(), beat, &f, kept(60), at(2, 2))).unwrap();
    let issued = answered(store.due(Time(1000), None, 10));

    assert_eq!(lost, due(100));
    assert_eq!(issued, due(60));
}

/// Two tests at once in one process that each make a store in memory under one name keep one each.
///
/// Scenario: a store under the name `at once` holds one step; meanwhile another thread, which is
/// what another test of the same process runs on, makes a store under the same name.
///
/// Expected behavior:
/// - the second is made while the first stands, and reads no step;
/// - the first reads its step still.
#[test]
fn two_tests_that_make_a_store_under_one_name_at_once_keep_one_each() {
    let first = memory("at once");
    steps(&first, 1);

    let second = thread::spawn(|| read(&memory("at once"))).join().ok();

    assert_eq!(second, Some((Era(0), at(0, 0))));
    assert_eq!(read(&first), (Era(0), at(1, 1)));
}

/// A clock that reads what it is set to.
#[derive(Default)]
struct Set(AtomicU64);

impl Clock for Arc<Set> {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// The store's time never goes back across a restore of a backup taken at an earlier time.
///
/// Scenario: a store in memory whose clock reads 10 is read for its time and backed up; its clock
/// then reads 20 and its time is read; the backup is restored at era 1, and its clock then reads
/// 5, running back (§1.1).
///
/// Expected behavior:
/// - the time reads 10, then 20;
/// - after the restore it reads 20, the later of the store's and the backup's.
#[test]
fn the_store_s_time_never_goes_back_across_a_restore_of_a_backup_taken_at_an_earlier_time() {
    let clock = Arc::new(Set::default());
    let set = |at: u64| clock.0.store(at, Ordering::SeqCst);
    let store = Memory::new(&own("the time across a restore"), Arc::clone(&clock))
        .unwrap()
        .open()
        .unwrap();
    set(10);
    let first = answered(store.time());
    let (_, bytes) = image(&mut store.connection(), &mut |_| Ok(())).unwrap();
    set(20);
    let second = answered(store.time());

    restored(&mut store.connection(), bytes, 1, &mut |_| Ok(())).unwrap();
    set(5);
    let after = answered(store.time());

    assert_eq!((first, second), (Ok(Time(10)), Ok(Time(20))));
    assert_eq!(after, Ok(Time(20)));
}
