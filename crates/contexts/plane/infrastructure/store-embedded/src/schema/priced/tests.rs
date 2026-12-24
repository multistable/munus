// SPDX-License-Identifier: Apache-2.0
//! The planner's statistics: written at the schema's making, the same for every store, written
//! again where a store holds others, and one read where they stand.

mod listed;
mod plans;
mod survived;

use std::thread;

use rusqlite::Connection;
use store_suite::Factory;

use self::plans::Places;
use super::{held, kept, standing, statistics};
use crate::kills::drive;
use crate::schema;

/// The statistics a store is made with, and kept.
///
/// Scenario: a store made in memory; its statistics then changed by hand, and kept again; and
/// kept once more.
///
/// Expected behavior:
/// - it is made with a row for every index, the space shared by every row and a unique key
///   whole at one row: `entry_id` reads `1000000 1000000 10 1`;
/// - changed, they are written back as they were made;
/// - kept again, nothing changes.
#[test]
fn a_store_is_made_with_its_statistics_and_keeps_them() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let made = held(&connection).unwrap();
    let mut wanted = statistics(&connection).unwrap();
    wanted.sort();
    assert!(standing(&made, &wanted), "{made:?}");
    assert!(made.0.contains(&(
        "entry".to_owned(),
        Some("entry_id".to_owned()),
        "1000000 1000000 10 1".to_owned()
    )));

    connection
        .execute(
            "UPDATE sqlite_stat1 SET stat = '1 1 1 1' WHERE idx = 'entry_id'",
            [],
        )
        .unwrap();
    kept(&mut connection).unwrap();
    assert_eq!(held(&connection).unwrap(), made);

    kept(&mut connection).unwrap();
    assert_eq!(held(&connection).unwrap(), made);
}

/// Two tests at once in one process that each run the suite on their places never share a place.
///
/// Scenario: the first place a test makes stands; meanwhile another thread, which is what another
/// test of the same process runs on, makes the first of its own.
///
/// Expected behavior:
/// - both are made.
#[test]
fn two_tests_that_make_their_places_at_once_never_share_one() {
    let first = drive(Places::default().place());

    let second = thread::spawn(|| drive(Places::default().place()).is_ok()).join();

    assert!(first.is_ok(), "{first:?}");
    assert_eq!(second.ok(), Some(true));
}
