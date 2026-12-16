// SPDX-License-Identifier: Apache-2.0
//! Every statement the store runs seeks: gathered from SQLite's trace while the storage suite runs
//! whole in memory, then planned on a store of several spaces and many rows, each table it reaches
//! by a key or an index that names more than the space. A statement written tomorrow that reads a
//! table or a space whole fails here, naming each table and how it is reached.

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};
use std::thread;

use kernel::shape::ledger::Time;
use rusqlite::Connection;
use store::Error;
use store_suite::Factory;

use crate::kills::drive;
use crate::memory::Heard;
use crate::{Clock, Embedded, Memory};

/// The tables of one row, which a statement reads whole by reading it: the era and the clock.
const ONE_ROW: [&str; 2] = ["era", "clock"];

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

/// Returns how a plan line of the statement `text` reads a table whole, or a space of it where its
/// key or index names more than the space; none where it seeks. A statement with no `WHERE` reads
/// what it says whole by what it is for, an export or a backup, and a table of [`ONE_ROW`] is read
/// whole by any.
fn whole(store: &Connection, text: &str, line: &str, tables: &BTreeSet<String>) -> Option<String> {
    let mut words = line.split_whitespace();
    let (how, table) = (words.next()?, words.next()?);
    let asks = text.to_uppercase().contains("WHERE");
    if !tables.contains(table) || ONE_ROW.contains(&table) || !asks {
        return None;
    }
    match how {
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
/// - no statement that asks by `WHERE` reaches a table but one of [`ONE_ROW`] by a scan, or by the
///   space alone where its key or index names more; each failure names the statement, the table
///   and how it is reached.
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
    let mut planned = 0;
    let mut found = Vec::new();
    for text in &ran {
        let verb = text.split_whitespace().next().unwrap_or("").to_uppercase();
        if !["SELECT", "INSERT", "UPDATE", "DELETE", "WITH", "REPLACE"].contains(&verb.as_str()) {
            continue;
        }
        let Ok(mut explained) = store.prepare(&format!("EXPLAIN QUERY PLAN {text}")) else {
            continue;
        };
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
            if let Some(why) = whole(&store, text, line, &tables) {
                found.push(format!("{text}\n    {why}"));
            }
        }
    }
    assert!(planned > 50, "only {planned} statements were planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}
