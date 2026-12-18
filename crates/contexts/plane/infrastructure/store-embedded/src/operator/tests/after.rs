// SPDX-License-Identifier: Apache-2.0
//! What a store does after a copy: the time a store behind takes from a backup or an export of a
//! store ahead, and a handle whose backup or export failed inside its read.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use kernel::shape::ledger::{Bookmark, Time};
use store::{Commit, Error, Ledger};

use super::super::{exported, image, imported, restored};
use super::{Set, at, memory, step};
use crate::courier::tests::answered;
use crate::scratch::own;
use crate::{Embedded, Memory};

/// Returns a handle on a new store in memory, named by the word given and the calling test, whose
/// clock reads `now`, and its time as it first reads it.
fn clocked(name: &str, now: u64) -> (Embedded<Arc<Set>>, Result<Time, Error>) {
    let clock = Arc::new(Set::default());
    clock.0.store(now, Ordering::SeqCst);
    let store = Memory::new(&own(name), clock).unwrap().open().unwrap();
    let time = answered(store.time());
    (store, time)
}

/// Commits at era 1, on the head (1, 1), the step of one entry at `place` stamped with the time
/// the store reads, and returns that time and what the commit answered.
fn stamped(
    store: &Embedded<Arc<Set>>,
    place: Bookmark,
) -> (Result<Time, Error>, Result<Commit, Error>) {
    let time = answered(store.time());
    let mut next = step(1, at(1, 1), place, None);
    for entry in &mut next.entries {
        entry.time = time.unwrap_or(Time(0));
    }
    (time, answered(store.commit(next)))
}

/// A backup and an export of a store whose time is ahead give a store behind the later time.
///
/// Scenario: a store in memory whose clock reads 50 holds a step whose entry is at 50, and is
/// backed up and exported; two new stores in memory whose clocks read 10, running behind it, take
/// the backup by a restore and the export by an import, each at era 1; then each commits, at era
/// 1 on the head (1, 1), a step whose entry is stamped with the time the store then reads (§1.1).
///
/// Expected behavior:
/// - the store ahead reads 50, and each store behind reads 10 before;
/// - after the restore and after the import each reads 50, the later of the two times;
/// - each step stamped so lands, at (2, 2) after the restore and at (1, 2) after the import.
#[test]
fn a_backup_and_an_export_of_a_store_ahead_give_a_store_behind_the_later_time() {
    let (ahead, ahead_time) = clocked("a store ahead", 50);
    let mut first = step(0, at(0, 0), at(1, 1), None);
    for entry in &mut first.entries {
        entry.time = Time(50);
    }
    assert_eq!(answered(ahead.commit(first)), Ok(Commit::Landed(at(1, 1))));
    let (_, backup) = image(&mut ahead.connection(), &mut |_| Ok(())).unwrap();
    let (_, export) = exported(&mut ahead.connection(), &mut |_| Ok(())).unwrap();
    let (restoring, restoring_time) = clocked("behind, restoring", 10);
    let (importing, importing_time) = clocked("behind, importing", 10);
    let records = super::super::export::read(&export).unwrap();

    restored(&mut restoring.connection(), backup, 1, &mut |_| Ok(())).unwrap();
    imported(&mut importing.connection(), &records, 1).unwrap();
    let after_restore = stamped(&restoring, at(2, 2));
    let after_import = stamped(&importing, at(1, 2));

    assert_eq!(ahead_time, Ok(Time(50)));
    assert_eq!(
        (restoring_time, importing_time),
        (Ok(Time(10)), Ok(Time(10)))
    );
    assert_eq!(after_restore, (Ok(Time(50)), Ok(Commit::Landed(at(2, 2)))));
    assert_eq!(after_import, (Ok(Time(50)), Ok(Commit::Landed(at(1, 2)))));
}

/// A backup or an export that fails inside its read ends its transaction, so its handle commits
/// and copies again.
///
/// Scenario: a store in memory holds one step; a backup fails at the crate's test point inside its
/// read transaction, after the heads are read, and the same handle commits a second step; an
/// export fails at the same point, and the same handle commits a third step and takes a backup.
///
/// Expected behavior:
/// - the backup and the export each answer what the point answered, `unavailable`;
/// - the steps after them land, at (1, 2) and at (1, 3);
/// - the backup after them gives the head (1, 3).
#[test]
fn a_backup_or_an_export_that_fails_inside_its_read_ends_its_transaction() {
    let store = memory("a copy that fails");
    let commit = |on: u64| answered(store.commit(step(0, at(1, on), at(1, on + 1), None)));
    let one = answered(store.commit(step(0, at(0, 0), at(1, 1), None)));
    assert_eq!(one, Ok(Commit::Landed(at(1, 1))));

    let backup = image(&mut store.connection(), &mut |_| Err(Error::Unavailable)).map(drop);
    let second = commit(1);
    let export = exported(&mut store.connection(), &mut |_| Err(Error::Unavailable)).map(drop);
    let third = commit(2);
    let again = image(&mut store.connection(), &mut |_| Ok(())).map(|(heads, _)| heads);

    assert_eq!(
        (backup, export),
        (Err(Error::Unavailable), Err(Error::Unavailable))
    );
    assert_eq!(
        (second, third),
        (Ok(Commit::Landed(at(1, 2))), Ok(Commit::Landed(at(1, 3))))
    );
    assert_eq!(again, Ok(vec![(super::space(), at(1, 3))]));
}
