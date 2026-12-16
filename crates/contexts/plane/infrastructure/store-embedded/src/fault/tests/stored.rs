// SPDX-License-Identifier: Apache-2.0
//! What a store answers where SQLite meets a cause for real on its handle's own connection: a
//! commit past the most pages the connection may hold, and a write on a connection that only
//! queries. A file whose pages another hand overwrote is the crate's tests' own, in
//! `tests/store-embedded/file.rs`.

use kernel::shape::ledger::Id;
use store::{By, Cause, Code, Error, Fact, Keys, Ledger};

use crate::Memory;
use crate::courier::tests::{Still, answered, made, space};

/// A fact under `f`, written as `bytes` bytes.
fn fact(bytes: usize) -> Fact {
    Fact {
        id: Id("f".to_owned()),
        made: false,
        written: vec![b'x'; bytes],
        keys: Keys::default(),
    }
}

/// A commit past the most pages the store's connection may hold answers a full volume, named
/// `SQLITE_FULL`, and lands nothing.
///
/// Scenario: a store in memory whose handle's connection may hold no more pages than the database
/// holds, as a volume with no room left holds no more; a step that makes a fact of 64 KiB
/// committed through it, then the fact read.
///
/// Expected behavior:
/// - the commit answers `unusable`, a full volume, named `SQLITE_FULL`;
/// - the read finds no row of the fact.
#[test]
fn a_commit_past_the_most_pages_answers_a_full_volume_and_lands_nothing() {
    let place = Memory::new("a commit with no room", Still).unwrap();
    let store = place.open().unwrap();
    let pages: i64 = (store.connection())
        .query_row("PRAGMA page_count", [], |row| row.get(0))
        .unwrap();
    (store.connection())
        .pragma_update(None, "max_page_count", pages)
        .unwrap();

    let committed = answered(store.commit(made(vec![fact(64 * 1024)])));
    let read = answered(store.read(&space(), By::Facts(vec![Id("f".to_owned())])));

    let full = Cause::Full(Code::Sqlite("SQLITE_FULL"));
    assert_eq!(committed, Err(Error::Unusable(full)));
    assert_eq!(read.map(|read| read.rows.len()), Ok(0));
}

/// A write on a connection that only queries answers a store that takes no writes, named
/// `SQLITE_READONLY`.
///
/// Scenario: a store in memory whose handle's connection is set to query only; a step of one fact
/// committed through it.
///
/// Expected behavior:
/// - the commit answers `unusable`, read-only, named `SQLITE_READONLY`.
#[test]
fn a_write_on_a_connection_that_only_queries_answers_read_only() {
    let place = Memory::new("a connection that only queries", Still).unwrap();
    let store = place.open().unwrap();
    (store.connection())
        .pragma_update(None, "query_only", true)
        .unwrap();

    let committed = answered(store.commit(made(vec![fact(8)])));

    let read_only = Cause::ReadOnly(Code::Sqlite("SQLITE_READONLY"));
    assert_eq!(committed, Err(Error::Unusable(read_only)));
}
