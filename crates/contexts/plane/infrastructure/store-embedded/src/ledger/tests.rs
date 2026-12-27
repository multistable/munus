// SPDX-License-Identifier: Apache-2.0
//! How a read by ids finds its rows: each table by its key or the index named, never by a scan
//! of the space, which no call of the port can see but which grows with the ledger; and how a read
//! by overlap and the start of an id reads back no fact it does not answer.

use std::sync::PoisonError;

use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::{Region, Seat};
use rusqlite::Connection;
use store::By;
use store::kept::keys;

use super::{ENTRIES_BY_ID, FACTS_BY_ID, read};
use crate::memory::{Heard, connect};
use crate::schema;

/// Returns the plan SQLite makes of `query` with two ids, on a store's schema, as its lines.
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
/// Scenario: the statements of a read by ids, against the store's schema and its statistics.
///
/// Expected behavior:
/// - the facts are found by the table's key on the space and the id, and nothing else;
/// - the entries by the index `entry_id` on the space and the id, and nothing else: not by the
///   table's key on the space alone, which reads every entry of the space.
#[test]
fn a_read_by_ids_is_found_by_its_key_and_reads_no_space_whole() {
    assert_eq!(
        plan(FACTS_BY_ID),
        ["SEARCH fact USING PRIMARY KEY (space=? AND id=?)"]
    );
    assert_eq!(
        plan(ENTRIES_BY_ID),
        ["SEARCH entry USING INDEX entry_id (space=? AND id=?)"]
    );
}

/// A read by overlap and the start of an id reads back the facts whose ids begin so, and no other
/// fact that covers the seat.
///
/// Scenario: a store whose one seat a hold covers and three tasks wait at; the statements SQLite
/// runs for the read by that seat of the ids that begin `hold-`.
///
/// Expected behavior:
/// - the read answers the hold alone;
/// - the one statement that reads facts by their ids names one id, so no task is read back.
#[test]
fn a_read_by_overlap_and_a_start_reads_back_no_fact_that_begins_otherwise() {
    let heard = Heard::default();
    let mut connection = connect("begun", Some(&heard)).unwrap();
    schema::make(&mut connection).unwrap();
    let name = |text: &str| Name(text.to_owned());
    let (space, role) = (Space(name("s")), name("agent"));
    let point = name("busy");
    for id in ["hold-1", "task-1", "task-2", "task-3"] {
        connection
            .execute(
                "INSERT INTO fact (space, id, written, revision) VALUES (?1, ?2, x'00', 1)",
                rusqlite::params![keys::space(&space), id],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO cover_seat (space, fact, role, point) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![keys::space(&space), id, keys::role(&space, &role), point.0],
            )
            .unwrap();
    }
    heard.lock().unwrap_or_else(PoisonError::into_inner).clear();
    let region = Region::Seat(Seat {
        space: space.clone(),
        role,
        point,
    });
    let begun = By::RegionBegins {
        region,
        start: "hold-".to_owned(),
    };

    let found = read(&mut connection, &space, begun).unwrap();

    let ids: Vec<&str> = found.rows.iter().map(|row| row.id.0.as_str()).collect();
    assert_eq!(ids, ["hold-1"]);
    let by_id: Vec<String> = (heard.lock().unwrap_or_else(PoisonError::into_inner).iter())
        .filter(|text| text.contains("FROM fact "))
        .cloned()
        .collect();
    assert_eq!(by_id, [FACTS_BY_ID.replace("{ids}", "?")]);
}
