// SPDX-License-Identifier: Apache-2.0
//! The index by overlap of regions on SQLite: the plan of each statement.

use rusqlite::Connection;
use rusqlite::types::Value;

use super::{
    ALL, BEGINS, CLEARED, EVERY, FORKED, INTERVALS_FROM, INTERVALS_OF, PREFIX, PREFIXES_FROM,
    PREFIXES_NUMBERED, REACHING, SEAT, SEATS_FROM, SEATS_NUMBERED, STARTING,
};
use crate::followers::CURSOR;
use crate::schema;

/// Returns SQLite's plan of a statement on a database with the store's schema, a line for each
/// step.
pub(crate) fn plan(connection: &Connection, query: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {query}"))
        .unwrap();
    let keys = statement.parameter_count();
    statement
        .query_map(
            rusqlite::params_from_iter(std::iter::repeat_n(Value::Null, keys)),
            |row| row.get(3),
        )
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Returns the table, the index and the columns a step of a plan searches by, in their order and
/// each once, from SQLite's words `SEARCH <table> USING [COVERING] INDEX <index> (<column>=? AND
/// …)` or `… USING PRIMARY KEY (…)`; none for a step that searches nothing.
pub(crate) fn searched(step: &str) -> Option<(String, String, Vec<String>)> {
    let rest = step.strip_prefix("SEARCH ")?;
    let (table, rest) = rest.split_once(" USING ")?;
    let rest = rest.strip_prefix("COVERING ").unwrap_or(rest);
    let (index, rest) = rest.split_once(" (")?;
    let index = index.strip_prefix("INDEX ").unwrap_or(index);
    let mut columns: Vec<String> = Vec::new();
    for term in rest.strip_suffix(')')?.split(" AND ") {
        let column = term.split(['=', '<', '>']).next()?.to_owned();
        if !columns.contains(&column) {
            columns.push(column);
        }
    }
    Some((table.to_owned(), index.to_owned(), columns))
}

/// Every statement of the index is a search by the index it is written for, on the columns it is
/// written for, and none scans.
///
/// Scenario: SQLite's plan of each statement that reads what a fact covers, finds a fact by its
/// id, clears a fact's rows, and reads a follower's cursor, on a database with the store's schema
/// made. What is held is the table, the index and the columns each step searches by, and that no
/// step scans; not the rest of the plan's words. The reads of the intervals of a type, and of a
/// type in a range of texts, are held by the test after this one.
///
/// Expected behavior:
/// - no step of any plan is a scan;
/// - each plan's one step searches its table on every column of the index that the statement
///   constrains, by the index it is written for: the role's every seat, a seat's point, a seat's
///   number, a prefix's text, a prefix's number, an interval's type and fork with its first or
///   its last number, or the primary key.
#[test]
fn every_statement_of_the_index_is_a_search_by_the_index_it_is_written_for() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let [seats, prefixes, intervals] = ALL;
    let [no_seat, no_prefix, no_interval, no_every] = CLEARED;
    let key = |table: &str, index: &str, columns: &[&str]| {
        let columns = columns.iter().map(|column| (*column).to_owned()).collect();
        Some((table.to_owned(), index.to_owned(), columns))
    };
    let role = ["space", "role"];
    let point = ["space", "role", "point"];
    let numbered = ["space", "role", "within", "number"];
    let text = ["space", "role", "prefix"];
    let forked = ["space", "role", "within", "fork"];
    let reaching = ["space", "role", "within", "fork", "last"];
    let starting = ["space", "role", "within", "fork", "first"];
    let fact = ["space", "fact"];
    let written = [
        (EVERY, key("cover_every", "cover_every_role", &role)),
        (SEAT, key("cover_seat", "cover_seat_point", &point)),
        (SEATS_FROM, key("cover_seat", "cover_seat_point", &point)),
        (
            SEATS_NUMBERED,
            key("cover_seat", "cover_seat_number", &numbered),
        ),
        (PREFIX, key("cover_prefix", "cover_prefix_prefix", &text)),
        (
            PREFIXES_FROM,
            key("cover_prefix", "cover_prefix_prefix", &text),
        ),
        (
            PREFIXES_NUMBERED,
            key("cover_prefix", "cover_prefix_number", &numbered),
        ),
        (
            REACHING,
            key("cover_interval", "cover_interval_last", &reaching),
        ),
        (
            STARTING,
            key("cover_interval", "cover_interval_first", &starting),
        ),
        (
            FORKED,
            key("cover_interval", "cover_interval_first", &forked),
        ),
        (seats, key("cover_seat", "cover_seat_point", &role)),
        (prefixes, key("cover_prefix", "cover_prefix_prefix", &role)),
        (
            intervals,
            key("cover_interval", "cover_interval_first", &role),
        ),
        (no_seat, key("cover_seat", "PRIMARY KEY", &fact)),
        (no_prefix, key("cover_prefix", "PRIMARY KEY", &fact)),
        (no_interval, key("cover_interval", "PRIMARY KEY", &fact)),
        (no_every, key("cover_every", "PRIMARY KEY", &fact)),
        (CURSOR, key("cursor", "PRIMARY KEY", &["space", "follower"])),
    ];

    for (query, due) in written {
        let steps = plan(&connection, query);
        let scans: Vec<&String> = steps
            .iter()
            .filter(|step| step.starts_with("SCAN"))
            .collect();
        let found: Vec<_> = steps.iter().map(|step| searched(step)).collect();
        assert_eq!(scans, Vec::<&String>::new(), "{query}");
        assert_eq!(found, [due], "{query}: {steps:?}");
    }
}

/// The reads of the intervals of a type, and of a type in a range of texts, search by either of
/// the two indexes of `cover_interval`, on its space, its role and its type.
///
/// Scenario: SQLite's plan of the two reads, on a database with the store's schema made. They
/// constrain only the columns that both of `cover_interval`'s indexes open with, so either index
/// is as good and SQLite may take either from one release to the next; what is held is that the
/// one it takes is one of the two, and the columns it searches by.
///
/// Expected behavior:
/// - each plan's one step searches `cover_interval` by one of its two indexes, on its space, its
///   role and its type.
#[test]
fn the_reads_of_an_interval_s_type_search_by_either_of_its_two_indexes() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let either = ["cover_interval_first", "cover_interval_last"];
    let within = ["space", "role", "within"].map(str::to_owned).to_vec();

    for query in [INTERVALS_OF, INTERVALS_FROM] {
        let steps = plan(&connection, query);
        let found: Vec<_> = steps
            .iter()
            .map(|step| {
                searched(step).map(|(table, index, columns)| {
                    (table, either.contains(&index.as_str()), columns)
                })
            })
            .collect();
        let due = Some(("cover_interval".to_owned(), true, within.clone()));
        assert_eq!(found, [due], "{query}: {steps:?}");
    }
}

/// Each search of a seat, of a prefix or of every seat of a role, held to the ids that begin with a
/// start, is a range of its index on the fact's id too, and every other search held so searches as
/// it does without.
///
/// Scenario: SQLite's plan of each of the 15 statements that read what a fact covers, with the
/// condition on the start of the id a read by overlap and a start adds, on a database with the
/// store's schema made. What is held is the table, the index of the first three, and the columns
/// each searches by.
///
/// Expected behavior:
/// - what covers a seat at a point, a prefix at its text and every seat of a role are each one
///   search by the index it is written for, on every column before the fact and on the fact;
/// - each of the other 12 is one search, of the table and by the columns of the same statement
///   without the condition.
#[test]
fn a_search_held_to_the_start_of_an_id_is_a_range_of_its_index_at_a_seat() {
    let mut connection = Connection::open_in_memory().unwrap();
    schema::make(&mut connection).unwrap();
    let begun = |query: &str| -> Vec<Option<(String, String, Vec<String>)>> {
        plan(&connection, &format!("{query}{BEGINS}"))
            .iter()
            .map(|step| searched(step))
            .collect()
    };
    let by = |table: &str, index: &str, columns: &[&str]| {
        let columns = columns.iter().map(|column| (*column).to_owned()).collect();
        Some((table.to_owned(), index.to_owned(), columns))
    };

    let ranged = [SEAT, PREFIX, EVERY].map(begun);
    assert_eq!(
        ranged,
        [
            [by(
                "cover_seat",
                "cover_seat_point",
                &["space", "role", "point", "fact"]
            )],
            [by(
                "cover_prefix",
                "cover_prefix_prefix",
                &["space", "role", "prefix", "fact"]
            )],
            [by(
                "cover_every",
                "cover_every_role",
                &["space", "role", "fact"]
            )],
        ]
    );
    let others = [
        SEATS_FROM,
        SEATS_NUMBERED,
        PREFIXES_FROM,
        PREFIXES_NUMBERED,
        INTERVALS_OF,
        INTERVALS_FROM,
        REACHING,
        STARTING,
        FORKED,
    ];
    for query in others.into_iter().chain(ALL) {
        let on = |found: Option<(String, String, Vec<String>)>| {
            found.map(|(table, _, columns)| (table, columns))
        };
        let with: Vec<_> = begun(query).into_iter().map(on).collect();
        let without: Vec<_> = (plan(&connection, query).iter())
            .map(|step| on(searched(step)))
            .collect();
        assert!(
            matches!(without.as_slice(), [Some(_)]),
            "{query}: {without:?}"
        );
        assert_eq!(with, without, "{query}");
    }
}
