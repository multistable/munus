// SPDX-License-Identifier: Apache-2.0
//! How a store in memory is opened and gone: a name holds one store while it or a handle on it
//! stands, and nothing of it once neither does; what it lacks; and the store's time.

use std::sync::Mutex;

use kernel::shape::ledger::{Id, Time};
use munus_store_embedded::{Clock, Memory};
use store::{By, Capability, Commit, Error, Ledger, Store};

use crate::factory::{Backward, drive};
use crate::fixture::{at, one, space};

/// A clock that gives the times it was given, in order, and then the last one again.
struct Scripted(Mutex<Vec<u64>>);

impl Clock for Scripted {
    fn now(&self) -> Time {
        let mut left = self.0.lock().unwrap();
        let now = left.first().copied().unwrap_or_default();
        if left.len() > 1 {
            left.remove(0);
        }
        Time(now)
    }
}

/// A name that holds a store is refused while the store or a handle on it stands.
///
/// Scenario: a store in memory is made under a name; another is asked under the same name while
/// it stands, again once the place is dropped and a handle on it is still open, and again once
/// the handle is dropped too.
///
/// Expected behavior:
/// - while the place stands, the second answers `unavailable`;
/// - while only the handle stands, the third answers `unavailable` too;
/// - once neither stands, the fourth is made.
#[test]
fn a_name_that_holds_a_store_is_refused_while_the_store_or_a_handle_on_it_stands() {
    let first = Memory::new("held", Backward::default()).unwrap();

    let beside = Memory::new("held", Backward::default()).err();
    let handle = first.open().unwrap();
    drop(first);
    let after_the_place = Memory::new("held", Backward::default()).err();
    drop(handle);
    let after_both = Memory::new("held", Backward::default());

    assert_eq!(beside, Some(Error::Unavailable));
    assert_eq!(after_the_place, Some(Error::Unavailable));
    assert!(after_both.is_ok(), "{:?}", after_both.err());
}

/// A store in memory is shared by its handles, and gone once nothing holds it.
///
/// Scenario: one handle on a store in memory commits a step, a second handle opened on the same
/// place reads it, and then the place and both handles are dropped and a store is made again
/// under the same name.
///
/// Expected behavior:
/// - the second handle reads the entry under its id, at the head after the step;
/// - the store made again holds nothing: the head of a space with no entry, and no entry under
///   the id.
#[test]
fn a_store_in_memory_is_shared_by_its_handles_and_gone_once_nothing_holds_it() {
    let place = Memory::new("gone", Backward::default()).unwrap();
    let writer = place.open().unwrap();
    let landed = drive(writer.commit(one(at(0, 0), at(1, 1), 1, "x"))).unwrap();
    let reader = place.open().unwrap();
    let shared = drive(reader.read(&space(), By::Entries(vec![Id("x".to_owned())]))).unwrap();
    drop((place, writer, reader));

    let again = Memory::new("gone", Backward::default())
        .unwrap()
        .open()
        .unwrap();
    let after = drive(again.read(&space(), By::Entries(vec![Id("x".to_owned())]))).unwrap();

    assert_eq!(landed, Commit::Landed(at(1, 1)));
    assert_eq!((shared.head, shared.rows.len()), (at(1, 1), 1));
    assert_eq!((after.head, after.rows.len()), (at(0, 0), 0));
}

/// A store in memory lacks durability and failover, and not a backup or several writers.
///
/// Scenario: a handle on a store in memory is asked what it lacks: its backup and restore are
/// the same as on a file.
///
/// Expected behavior:
/// - it lacks durability and failover, in that order, and nothing else.
#[test]
fn a_store_in_memory_lacks_durability_and_failover_and_not_a_backup_or_several_writers() {
    let store = Memory::new("lacks", Backward::default())
        .unwrap()
        .open()
        .unwrap();

    let lacks = store.lacks();

    assert_eq!(lacks, [Capability::Durability, Capability::Failover]);
}

/// The store's time is its clock's, and never runs back when the clock does.
///
/// Scenario: a store whose clock gives 5, 9, 7 and 12, read four times on one handle and once
/// on another (§1.1).
///
/// Expected behavior:
/// - the first handle reads 5, 9, 9 and 12: where the clock ran back to 7, the store gives 9;
/// - the second handle then reads 12, the store's time and not its own.
#[test]
fn the_store_s_time_is_its_clock_s_and_never_runs_back_when_the_clock_does() {
    let place = Memory::new("time", Scripted(Mutex::new(vec![5, 9, 7, 12]))).unwrap();
    let (first, second) = (place.open().unwrap(), place.open().unwrap());

    let read: Vec<Time> = (0..4).map(|_| drive(first.time()).unwrap()).collect();
    let other = drive(second.time()).unwrap();

    assert_eq!(read, [Time(5), Time(9), Time(9), Time(12)]);
    assert_eq!(other, Time(12));
}

/// A clock past what SQLite's integer holds leaves the store's time unavailable.
///
/// Scenario: a store whose clock gives 7 and then 2^63, read twice on one handle: no clock reaches
/// 2^63 seconds, so such a reading is the clock's failure, and `too_large` is only for a number a
/// call names (§1.1).
///
/// Expected behavior:
/// - the first read gives 7;
/// - the second answers `unavailable`.
#[test]
fn a_clock_past_what_sqlite_s_integer_holds_leaves_the_store_s_time_unavailable() {
    let place = Memory::new("time past", Scripted(Mutex::new(vec![7, 1 << 63]))).unwrap();
    let store = place.open().unwrap();

    let read = [drive(store.time()), drive(store.time())];

    assert_eq!(read, [Ok(Time(7)), Err(Error::Unavailable)]);
}
