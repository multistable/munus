// SPDX-License-Identifier: Apache-2.0
//! How a read by ids finds its rows: by a key or an index, and never by a scan of the space, which
//! no call of the port can see but which grows with the ledger.

use rusqlite::Connection;

use super::{ENTRIES_BY_ID, FACTS_BY_ID};
use crate::schema;

/// Returns the plan SQLite makes of `query` with two ids, as its lines.
fn plan(query: &str) -> Vec<String> {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let explained = format!("EXPLAIN QUERY PLAN {}", query.replace("{ids}", "?, ?"));
    let mut statement = connection.prepare(&explained).unwrap();
    statement
        .query_map(["s", "a", "b"], |row| row.get::<_, String>(3))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Reads of facts and of entries by ids, as SQLite plans them.
///
/// Scenario: the statements of a read by ids, against the store's schema with no statistics.
///
/// Expected behavior:
/// - the facts are found by the table's key on the space and the id;
/// - the entries are found by the index `entry_id` on the space and the id, and not by the
///   table's key on the space alone, which reads every entry of the space.
#[test]
fn a_read_by_ids_is_found_by_its_key_and_reads_no_space_whole() {
    let facts = plan(FACTS_BY_ID);
    assert!(
        facts
            .iter()
            .any(|line| line.contains("PRIMARY KEY (space=? AND id=?)")),
        "{facts:?}"
    );
    let entries = plan(ENTRIES_BY_ID);
    assert!(
        entries
            .iter()
            .any(|line| line.contains("INDEX entry_id (space=? AND id=?)")),
        "{entries:?}"
    );
}
