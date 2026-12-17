// SPDX-License-Identifier: Apache-2.0
//! Every statement the store runs seeks: gathered from SQLite's trace while the storage suite runs
//! whole in memory, then planned on a store of several spaces and many rows, each table it reaches
//! by a key or an index that names more than the space, never by a scan, by the space alone or by
//! a skip-scan over its leading column. A statement written tomorrow that reads a table or a space
//! whole fails here, naming each table and how it is reached. What it does not plan it names: the
//! statements it cannot prepare on its store ([`UNPLANNED`]), and those that read a table whole by
//! what they are (an export's reads, `operator::rows::drained`, and [`WHOLE`]); a new one of either
//! fails until it is listed with why.

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};
use std::thread;

use kernel::shape::ledger::Time;
use rusqlite::Connection;
use store::Error;
use store::kept::export::Kind;
use store_suite::Factory;

use crate::kills::drive;
use crate::memory::Heard;
use crate::operator::rows::drained;
use crate::{Clock, Embedded, Memory};

/// The tables of one row, which a statement reads whole by reading it: the era and the clock.
const ONE_ROW: [&str; 2] = ["era", "clock"];

/// The statements the test cannot prepare on the store it plans on, each by the schema they name
/// and why: a restore's, and its check's, read the image attached as `incoming`, which that store
/// does not hold.
const UNPLANNED: [(&str, &str); 1] = [(
    "incoming.",
    "a restore's or its check's, of the image a restore attaches as `incoming`",
)];

/// The statements, but an export's, that read a table whole by what they are, each with why.
const WHOLE: [(&str, &str); 1] = [(
    "SELECT EXISTS (SELECT 1 FROM head)",
    "an import asks whether the store holds any ledger, and stops at its first head",
)];

/// A clock that gives the time it is asked at, from 1.
#[derive(Debug, Default)]
struct Ticks(std::sync::atomic::AtomicU64);

impl Clock for Ticks {
    fn now(&self) -> Time {
        Time(1 + self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
    }
}

/// Places in memory, each named apart and each telling `heard` the statements it runs, which the
/// suite runs on.
#[derive(Default)]
struct Places {
    /// How many places were made.
    made: std::sync::atomic::AtomicU64,
    /// The statements every place has run.
    heard: Heard,
}

impl Factory for Places {
    type Place = Memory<Ticks>;
    type Opened = Embedded<Ticks>;

    fn place(&self) -> impl Future<Output = Result<Self::Place, Error>> + Send {
        let made = self.made.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let named = format!("plans {made}");
        std::future::ready(Memory::heard(
            &named,
            Ticks::default(),
            Arc::clone(&self.heard),
        ))
    }

    fn open(
        &self,
        place: &Self::Place,
    ) -> impl Future<Output = Result<Self::Opened, Error>> + Send {
        std::future::ready(place.open())
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        let slot: Arc<Mutex<(Option<T>, Option<Waker>)>> = Arc::new(Mutex::new((None, None)));
        let given = Arc::clone(&slot);
        thread::spawn(move || {
            let done = drive(work);
            let mut held = given.lock().unwrap_or_else(PoisonError::into_inner);
            held.0 = Some(done);
            if let Some(waker) = held.1.take() {
                waker.wake();
            }
        });
        std::future::poll_fn(move |context| {
            let mut held = slot.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(done) = held.0.take() {
                Poll::Ready(done)
            } else {
                held.1 = Some(context.waker().clone());
                Poll::Pending
            }
        })
    }

    fn patience(&self) -> u64 {
        1_000_000
    }
}

/// Returns a store of five spaces, each of 2,000 entries, facts, parties, counts and amounts.
fn filled() -> Connection {
    let mut connection = Connection::open_in_memory().unwrap();
    crate::schema::make(&mut connection).unwrap();
    connection
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000),
                  s(space) AS (VALUES ('a'), ('b'), ('c'), ('d'), ('e'))
             INSERT INTO entry (space, revision, generation, time, author, id, written)
                 SELECT space, i, 1, i, 'p', 'act ' || i, x'00' FROM s, n;
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000),
                  s(space) AS (VALUES ('a'), ('b'), ('c'), ('d'), ('e'))
             INSERT INTO fact (space, id, written, revision) SELECT space, 'fact ' || i, x'00', i FROM s, n;
             INSERT INTO fact_party (space, party, fact) SELECT space, 'party ' || (revision % 7), id FROM fact;
             INSERT INTO counted (space, measure, grouped, fact, once, since)
                 SELECT space, 'm', 'g ' || (revision % 9), id, id, revision FROM fact;
             INSERT INTO appended (space, revision, place, measure, grouped, time, amount)
                 SELECT space, revision, 1, 'm', 'g ' || (revision % 9), revision, 1 FROM fact;",
        )
        .unwrap();
    connection
}

/// Returns how many columns the key or index a plan line names holds, from the store's schema.
fn columns(store: &Connection, table: &str, line: &str) -> usize {
    let counted = |query: &str, name: &str| -> usize {
        store
            .query_row(query, [name], |row| row.get::<_, i64>(0))
            .map_or(0, |count| usize::try_from(count).unwrap_or(0))
    };
    match line
        .split(" INDEX ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
    {
        Some(index) => counted("SELECT count(*) FROM pragma_index_info(?1)", index),
        None => counted(
            "SELECT count(*) FROM pragma_table_info(?1) WHERE pk > 0",
            table,
        ),
    }
}

/// Returns how a plan line reads a table whole: by a scan; by a skip-scan, which SQLite writes
/// `ANY(<column>)` for, a seek past every value of a leading column the statement does not bind,
/// as a read by start that leaves out its space is planned; by an automatic index, which SQLite
/// writes `USING AUTOMATIC … INDEX` for and builds by reading the table whole for the one
/// statement; or by the space alone, where the key or index names more than the space. None where
/// it seeks, and for a table of [`ONE_ROW`].
fn whole(store: &Connection, line: &str, tables: &BTreeSet<String>) -> Option<String> {
    let mut words = line.split_whitespace();
    let (how, table) = (words.next()?, words.next()?);
    if !tables.contains(table) || ONE_ROW.contains(&table) {
        return None;
    }
    match how {
        _ if line.contains("ANY(") => Some(format!("{table} by a skip-scan: {line}")),
        _ if line.contains(" AUTOMATIC ") => Some(format!(
            "{table} by an automatic index, which a scan builds: {line}"
        )),
        "SCAN" => Some(format!("{table} read whole: {line}")),
        "SEARCH" if line.ends_with("(space=?)") && columns(store, table, line) > 1 => {
            Some(format!("{table} by its space alone: {line}"))
        }
        _ => None,
    }
}

/// Every statement the store runs seeks a key or an index by more than the space.
///
/// Scenario: the storage suite's groups run whole on stores in memory, each statement any
/// connection runs gathered by SQLite's trace; each planned with its parameters unbound on a store
/// of five spaces and 10,000 rows in each of `entry`, `fact`, `fact_party`, `counted` and
/// `appended`, with the store's statistics.
///
/// Expected behavior:
/// - the suite held, so that the statements are those of every call of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or index names more;
/// - every statement but those [`UNPLANNED`] lists is planned;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn every_statement_the_store_runs_seeks() {
    let places = Places::default();
    let runs = [
        drive(store_suite::ledger::every(&places)),
        drive(store_suite::ledger::carried::every(&places)),
        drive(store_suite::ledger::counted::every(&places)),
        drive(store_suite::ledger::turns::every(&places)),
        drive(store_suite::beside::every(&places)),
        drive(store_suite::courier::every(&places)),
        drive(store_suite::followers::every(&places)),
        drive(store_suite::operator::every(&places)),
    ];
    for run in &runs {
        assert!(run.broken().is_empty(), "{run}");
    }
    let ran = places
        .heard
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let store = filled();
    let tables: BTreeSet<String> = store
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let exports: BTreeSet<&str> = (Kind::ALL.iter())
        .filter_map(|kind| drained(*kind))
        .map(str::trim)
        .collect();
    let mut planned = 0;
    let mut found = Vec::new();
    for text in &ran {
        let verb = text.split_whitespace().next().unwrap_or("").to_uppercase();
        if !["SELECT", "INSERT", "UPDATE", "DELETE", "WITH", "REPLACE"].contains(&verb.as_str()) {
            continue;
        }
        let exempt =
            exports.contains(text.as_str()) || WHOLE.iter().any(|(whole, _)| text == whole);
        let Ok(mut explained) = store.prepare(&format!("EXPLAIN QUERY PLAN {text}")) else {
            if !UNPLANNED.iter().any(|(naming, _)| text.contains(naming)) {
                found.push(format!(
                    "{text}\n    cannot be planned, and is not listed in `UNPLANNED`"
                ));
            }
            continue;
        };
        if exempt {
            continue;
        }
        planned += 1;
        let unbound = vec![rusqlite::types::Null; explained.parameter_count()];
        let lines: Vec<String> = explained
            .query_map(rusqlite::params_from_iter(unbound), |row| {
                row.get::<_, String>(3)
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for line in &lines {
            if let Some(why) = whole(&store, line, &tables) {
                found.push(format!("{text}\n    {why}"));
            }
        }
    }
    assert!(planned > 50, "only {planned} statements were planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// A plan that builds an automatic index is a table read whole, as a skip-scan is.
///
/// Scenario: on the store of five spaces with the store's statistics, a statement no store
/// writes, which joins what a space counts to its amounts by their time, a column no index holds,
/// planned by SQLite; and the read by start with its space left out.
///
/// Expected behavior:
/// - SQLite plans the join with `USING AUTOMATIC … INDEX` on `appended`, which the test names a
///   table read whole, by an automatic index;
/// - and the read without its space by a skip-scan of `fact`.
#[test]
fn an_automatic_index_and_a_skip_scan_are_tables_read_whole() {
    let store = filled();
    let tables: BTreeSet<String> = ["appended", "counted", "fact"]
        .map(str::to_owned)
        .into_iter()
        .collect();
    let planned = |text: &str| -> Vec<String> {
        let mut explained = store
            .prepare(&format!("EXPLAIN QUERY PLAN {text}"))
            .unwrap();
        let unbound = vec![rusqlite::types::Null; explained.parameter_count()];
        (explained.query_map(rusqlite::params_from_iter(unbound), |row| row.get(3)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let judged = |text: &str, table: &str| -> Vec<String> {
        (planned(text).iter())
            .filter(|line| line.split_whitespace().nth(1) == Some(table))
            .filter_map(|line| whole(&store, line, &tables))
            .collect()
    };

    let automatic = judged(
        "SELECT 1 FROM counted JOIN appended ON appended.time = counted.since
         WHERE counted.space = ?1",
        "appended",
    );
    let skipped = judged(
        "SELECT id FROM fact WHERE id >= ?1 AND id < ?1 || CAST(x'FF' AS TEXT)",
        "fact",
    );

    assert_eq!(automatic.len(), 1, "{automatic:?}");
    assert!(
        automatic[0].contains("by an automatic index"),
        "{automatic:?}"
    );
    assert_eq!(skipped.len(), 1, "{skipped:?}");
    assert!(skipped[0].contains("by a skip-scan"), "{skipped:?}");
}
