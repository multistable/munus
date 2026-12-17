// SPDX-License-Identifier: Apache-2.0
//! What SQLite's planner is told of each index: fixed statistics, the same in every store,
//! written by the store and never by `ANALYZE`.
//!
//! With no statistics, SQLite prices a seek on a key's first column, the space, as no dearer than
//! one on an index that names the space and the row, and may read every row of a space where it
//! could seek one: an entry by its id, a fact's rows by party, a group's amounts. SQLite's own
//! advice for a new database is to "prepopulate the `sqlite_stat1` table (using ordinary INSERT
//! statements) with content that describes a typical database for your application"
//! (<https://sqlite.org/queryplanner-ng.html>, checklist, item 4), and, for plans that do not move,
//! to "never run a full ANALYZE nor the \"PRAGMA optimize\" command in the application"
//! (<https://sqlite.org/lang_analyze.html>, §2.2). So the statistics describe a store's shape and not
//! its rows, and plans do not move with the data: each index of [`ROWS`] rows, in which the space
//! is shared by every row and each column after it narrows the rows by [`NARROWS`], to one where a
//! unique key is whole. They are written from the schema itself, so that an index a migration adds
//! is priced alike with no line here; `plans` holds that every statement seeks with them.

use rusqlite::{Connection, TransactionBehavior};

/// How many rows the statistics say each index holds.
const ROWS: u64 = 1_000_000;

/// How many times each column after the space narrows the rows an index finds.
const NARROWS: u64 = 10;

/// One row of `sqlite_stat1`: the table, the index, and what it says of the index.
type Stat = (String, String, String);

/// One row of `sqlite_stat1` as a store may hold it: its index none where `ANALYZE` wrote a row
/// of a table with no index.
type Held = (String, Option<String>, String);

/// Returns the statistics of every index of the schema `connection` holds, in the order of the
/// schema: the table, the index's name as `sqlite_stat1` names it (a table's own key, where the
/// table has no rowid, by the table's name), and the counts.
///
/// # Errors
///
/// A failure of SQLite's.
fn statistics(connection: &Connection) -> rusqlite::Result<Vec<Stat>> {
    let tables: Vec<(String, String)> = connection
        .prepare(
            "SELECT name, sql FROM sqlite_schema
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut stats = Vec::new();
    for (table, sql) in tables {
        let without_rowid = sql.trim_end().to_uppercase().ends_with("WITHOUT ROWID");
        let indexes: Vec<(String, bool, String)> = connection
            .prepare("SELECT name, \"unique\", origin FROM pragma_index_list(?1) ORDER BY name")?
            .query_map([&table], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<_, _>>()?;
        for (index, unique, origin) in indexes {
            let columns: Vec<String> = connection
                .prepare("SELECT name FROM pragma_index_info(?1) ORDER BY seqno")?
                .query_map([&index], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            let last = columns.len().saturating_sub(1);
            let counts = std::iter::once(ROWS).chain(columns.iter().enumerate().map(
                |(place, column)| match (place, column.as_str()) {
                    (0, "space") => ROWS,
                    (place, _) if unique && place == last => 1,
                    _ => NARROWS,
                },
            ));
            let counts: Vec<String> = counts.map(|count| count.to_string()).collect();
            let named = if origin == "pk" && without_rowid {
                table.clone()
            } else {
                index
            };
            stats.push((table.clone(), named, counts.join(" ")));
        }
    }
    Ok(stats)
}

/// Returns what the statistics' tables hold, `sqlite_stat1`'s rows in the order of [`statistics`],
/// each index as a text where it names one, and the rows of `sqlite_stat4`; none of either where a
/// table is missing. A person's `ANALYZE` writes rows of any shape: a table with no index, as the
/// era and the clock, under no index at all, and, in a build with it, the samples of `sqlite_stat4`.
fn held(connection: &Connection) -> rusqlite::Result<(Vec<Held>, i64)> {
    let named = |table: &str| -> rusqlite::Result<bool> {
        connection.query_row(
            "SELECT count(*) > 0 FROM sqlite_schema WHERE name = ?1",
            [table],
            |row| row.get(0),
        )
    };
    let rows = if named("sqlite_stat1")? {
        connection
            .prepare("SELECT tbl, idx, stat FROM sqlite_stat1 ORDER BY tbl, idx")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?
    } else {
        Vec::new()
    };
    let samples = if named("sqlite_stat4")? {
        connection.query_row("SELECT count(*) FROM sqlite_stat4", [], |row| row.get(0))?
    } else {
        0
    };
    Ok((rows, samples))
}

/// Returns whether what the statistics' tables hold, `held`, is exactly `wanted` and no sample.
fn standing(held: &(Vec<Held>, i64), wanted: &[Stat]) -> bool {
    let (rows, samples) = held;
    *samples == 0
        && rows.len() == wanted.len()
        && (rows.iter().zip(wanted)).all(|((table, index, stat), want)| {
            (table, index.as_ref(), stat) == (&want.0, Some(&want.1), &want.2)
        })
}

/// Writes the statistics of every index in place of whatever the statistics' tables held, rows of
/// any shape and any sample of `sqlite_stat4`, in the transaction the caller holds, and has the
/// connection read them.
///
/// # Errors
///
/// A failure of SQLite's.
pub(crate) fn write(connection: &Connection) -> rusqlite::Result<()> {
    let stats = statistics(connection)?;
    connection.execute_batch(
        "ANALYZE sqlite_schema; DELETE FROM sqlite_stat1; DROP TABLE IF EXISTS sqlite_stat4;",
    )?;
    let mut put =
        connection.prepare("INSERT INTO sqlite_stat1 (tbl, idx, stat) VALUES (?1, ?2, ?3)")?;
    for (table, index, counts) in &stats {
        put.execute([table, index, counts])?;
    }
    connection.execute_batch("ANALYZE sqlite_schema;")
}

/// Writes the statistics where the store holds others, of any shape, or none, in one transaction
/// that waits on any other writer and reads them again inside it; costs one read where they stand.
///
/// # Errors
///
/// A failure of SQLite's, `SQLITE_BUSY` among them; nothing is written then.
pub(crate) fn kept(connection: &mut Connection) -> rusqlite::Result<()> {
    let mut wanted = statistics(connection)?;
    wanted.sort();
    if standing(&held(connection)?, &wanted) {
        return Ok(());
    }
    let pricing = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !standing(&held(&pricing)?, &wanted) {
        write(&pricing)?;
    }
    pricing.commit()
}

/// Drops the statistics' tables from a database, as a backup's image is taken: they are derived
/// from the schema, so an image is the same whichever build took it, and a build that keeps no
/// statistics restores it.
///
/// # Errors
///
/// A failure of SQLite's.
pub(crate) fn dropped(connection: &Connection) -> rusqlite::Result<()> {
    connection
        .execute_batch("DROP TABLE IF EXISTS sqlite_stat1; DROP TABLE IF EXISTS sqlite_stat4;")
}

#[cfg(test)]
mod tests;
