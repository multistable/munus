// SPDX-License-Identifier: Apache-2.0
//! Every statement the store runs seeks: gathered from SQLite's trace while the storage suite runs
//! in memory, a test for each of its groups and one for each quarter of the ledger's clauses, then
//! planned on a store of several spaces, each table it reaches by a key or an index that names
//! more than the space, never by a scan, by the space alone or by a skip-scan over its leading
//! column. The store holds a few rows a table: the planner prices by the store's fixed statistics,
//! written from the schema, and not by the rows, so every plan is the same on one row a table, on
//! three and on thousands; each test holds that on one and on three. A statement written tomorrow that reads a table or a space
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
use store_suite::ledger;
use store_suite::{Group, every_group};

use crate::kills::drive;
use crate::memory::Heard;
use crate::operator::rows::drained;
use crate::{Clock, Embedded, Memory};

/// The tables of one row, which a statement reads whole by reading it: the era and the clock.
const ONE_ROW: [&str; 2] = ["era", "clock"];

/// The statements the test cannot prepare on the store it plans on, each by the schema they name,
/// the part whose run records it, which holds that it still does, and why: a restore's, and its
/// check's, read the image attached as `incoming`, which that store does not hold.
const UNPLANNED: [(Part, &str, &str); 1] = [(
    Part::Group(Group::Operator),
    "incoming.",
    "a restore's or its check's, of the image a restore attaches as `incoming`",
)];

/// The statements, but an export's, that read a table whole by what they are, each with the part
/// whose run records it, which holds that it still does, and why.
const WHOLE: [(Part, &str, &str); 2] = [
    (
        Part::Group(Group::Operator),
        "SELECT EXISTS (SELECT 1 FROM head)",
        "an import asks whether the store holds any ledger, and stops at its first head",
    ),
    (
        Part::Group(Group::Beside),
        "SELECT code, count FROM refusal WHERE space = ?1",
        "a space's counts of refusals, read back by code: the read sums every row of the space",
    ),
];

/// How many rows a table of the store planned on holds in each space: a few, since the plans
/// follow the store's fixed statistics and not its rows.
const ROWS: u32 = 3;

/// A part of the suite that one test records: a group, or a quarter of the ledger's clauses, which
/// together take longest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    /// A group but the ledger.
    Group(Group),
    /// A quarter of the ledger's clauses: of [`ledger::Clause::ALL`], every fourth from its
    /// place, so that the slowest, which stand together there, fall apart.
    Ledger(Quarter),
}

/// A quarter of a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Quarter {
    /// The first.
    First,
    /// The second.
    Second,
    /// The third.
    Third,
    /// The fourth.
    Fourth,
}

/// Every part a test records, each by the test that records it; held to the suite's groups by
/// [`every_group_of_the_suite_is_recorded_by_a_test`].
const PARTS: [Part; 11] = [
    Part::Ledger(Quarter::First),
    Part::Ledger(Quarter::Second),
    Part::Ledger(Quarter::Third),
    Part::Ledger(Quarter::Fourth),
    Part::Group(Group::Carried),
    Part::Group(Group::Counted),
    Part::Group(Group::Turns),
    Part::Group(Group::Beside),
    Part::Group(Group::Courier),
    Part::Group(Group::Followers),
    Part::Group(Group::Operator),
];

impl Part {
    /// The group it is of.
    const fn group(self) -> Group {
        match self {
            Self::Group(group) => group,
            Self::Ledger(_) => Group::Ledger,
        }
    }

    /// Runs it on `places`, and returns each statement any connection ran.
    fn heard(self) -> BTreeSet<String> {
        let places = Places::default();
        let run = match self {
            Self::Group(group) => drive(every_group(group, &places)),
            Self::Ledger(quarter) => {
                let at = match quarter {
                    Quarter::First => 0,
                    Quarter::Second => 1,
                    Quarter::Third => 2,
                    Quarter::Fourth => 3,
                };
                let clauses = (ledger::Clause::ALL.iter().enumerate())
                    .filter(|(n, _)| n % 4 == at)
                    .map(|(_, clause)| clause);
                let mut run = store_suite::Run::default();
                for clause in clauses {
                    run.push(clause.name(), drive(ledger::run(*clause, &places)));
                }
                run
            }
        };
        assert!(run.broken().is_empty(), "{run}");
        places
            .heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A clock that gives the time it is asked at, from 1.
#[derive(Debug, Default)]
pub(super) struct Ticks(std::sync::atomic::AtomicU64);

impl Clock for Ticks {
    fn now(&self) -> Time {
        Time(1 + self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
    }
}

/// Places in memory, each named apart from the others and from every other test's, and each telling
/// `heard` the statements it runs, which the suite runs on.
#[derive(Default)]
pub(super) struct Places {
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
        let named = crate::scratch::own(&format!("plans {made}"));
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

/// Returns a store of five spaces, each of [`ROWS`] entries, facts, parties, counts and amounts.
fn filled() -> Connection {
    filled_with(ROWS)
}

/// Returns a store of five spaces, each of `rows` entries, facts, parties, counts and amounts.
fn filled_with(rows: u32) -> Connection {
    let mut connection = Connection::open_in_memory().unwrap();
    crate::schema::make(&mut connection).unwrap();
    connection
        .execute_batch(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ROWS),
                  s(space) AS (VALUES ('a'), ('b'), ('c'), ('d'), ('e'))
             INSERT INTO entry (space, revision, generation, time, author, id, written)
                 SELECT space, i, 1, i, 'p', 'act ' || i, x'00' FROM s, n;
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ROWS),
                  s(space) AS (VALUES ('a'), ('b'), ('c'), ('d'), ('e'))
             INSERT INTO fact (space, id, written, revision) SELECT space, 'fact ' || i, x'00', i FROM s, n;
             INSERT INTO fact_party (space, party, fact) SELECT space, 'party ' || (revision % 7), id FROM fact;
             INSERT INTO counted (space, measure, grouped, fact, once, since)
                 SELECT space, 'm', 'g ' || (revision % 9), id, id, revision FROM fact;
             INSERT INTO appended (space, revision, place, measure, grouped, time, amount)
                 SELECT space, revision, 1, 'm', 'g ' || (revision % 9), revision, 1 FROM fact;"
                .replace("ROWS", &rows.to_string())
                .as_str(),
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

/// Returns the plan of `text` on `store`, each line as SQLite writes it, its parameters unbound;
/// none where it cannot be prepared there.
fn plan(store: &Connection, text: &str) -> Option<Vec<String>> {
    let mut explained = store.prepare(&format!("EXPLAIN QUERY PLAN {text}")).ok()?;
    let unbound = vec![rusqlite::types::Null; explained.parameter_count()];
    let lines = explained
        .query_map(rusqlite::params_from_iter(unbound), |row| {
            row.get::<_, String>(3)
        })
        .ok()?;
    lines.collect::<Result<_, _>>().ok()
}

/// Records `part`, and returns what it finds of the statements it ran: each that reaches a table
/// whole, each it cannot plan and does not list, each entry of the lists for its group that it
/// no longer runs, and each whose plan differs on a store of one row a table; and how many it
/// planned.
fn judged(part: Part) -> (Vec<String>, usize) {
    let ran = part.heard();
    let (store, one) = (filled(), filled_with(1));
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
    let listed = (UNPLANNED.iter().map(|(group, naming, _)| (*group, *naming)))
        .chain(WHOLE.iter().map(|(group, whole, _)| (*group, *whole)));
    for (listed_for, naming) in listed {
        if listed_for == part && !ran.iter().any(|text| text.contains(naming)) {
            found.push(format!(
                "{naming}\n    is listed for {part:?}, which runs it no more"
            ));
        }
    }
    for text in &ran {
        let verb = text.split_whitespace().next().unwrap_or("").to_uppercase();
        if !["SELECT", "INSERT", "UPDATE", "DELETE", "WITH", "REPLACE"].contains(&verb.as_str()) {
            continue;
        }
        let exempt =
            exports.contains(text.as_str()) || WHOLE.iter().any(|(_, whole, _)| text == whole);
        let Some(lines) = plan(&store, text) else {
            if !UNPLANNED.iter().any(|(_, naming, _)| text.contains(naming)) {
                found.push(format!(
                    "{text}\n    cannot be planned, and is not listed in `UNPLANNED`"
                ));
            }
            continue;
        };
        if plan(&one, text).as_ref() != Some(&lines) {
            found.push(format!(
                "{text}\n    is planned otherwise on one row a table"
            ));
        }
        if exempt {
            continue;
        }
        planned += 1;
        for line in &lines {
            if let Some(why) = whole(&store, line, &tables) {
                found.push(format!("{text}\n    {why}"));
            }
        }
    }
    (found, planned)
}

/// Every group of the suite a store of the ledger's ports runs is recorded by a test of this file,
/// so that a group added to the suite is planned too.
///
/// Scenario: the parts the tests record, against the suite's groups.
///
/// Expected behavior:
/// - each group is a part, but the ledger, which is its four quarters.
#[test]
fn every_group_of_the_suite_is_recorded_by_a_test() {
    let recorded: Vec<Group> = PARTS.iter().map(|part| part.group()).collect();

    for group in Group::ALL {
        let due = if *group == Group::Ledger { 4 } else { 1 };
        let times = recorded.iter().filter(|kept| *kept == group).count();
        assert_eq!(times, due, "{group:?}");
    }
    assert_eq!(recorded.len(), Group::ALL.len() + 3);
}

/// Every statement the first quarter of the ledger's clauses runs seeks a key or an index by more than the space.
///
/// Scenario: the first quarter of the ledger's clauses of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_ledger_s_first_quarter_of_clauses_seeks() {
    let (found, planned) = judged(Part::Ledger(Quarter::First));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the second quarter of the ledger's clauses runs seeks a key or an index by more than the space.
///
/// Scenario: the second quarter of the ledger's clauses of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_ledger_s_second_quarter_of_clauses_seeks() {
    let (found, planned) = judged(Part::Ledger(Quarter::Second));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the third quarter of the ledger's clauses runs seeks a key or an index by more than the space.
///
/// Scenario: the third quarter of the ledger's clauses of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_ledger_s_third_quarter_of_clauses_seeks() {
    let (found, planned) = judged(Part::Ledger(Quarter::Third));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the fourth quarter of the ledger's clauses runs seeks a key or an index by more than the space.
///
/// Scenario: the fourth quarter of the ledger's clauses of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_ledger_s_fourth_quarter_of_clauses_seeks() {
    let (found, planned) = judged(Part::Ledger(Quarter::Fourth));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the group of what a step carries runs seeks a key or an index by more than the space.
///
/// Scenario: the group of what a step carries of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn what_a_step_carries_seeks() {
    let (found, planned) = judged(Part::Group(Group::Carried));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the group of a measure over live facts runs seeks a key or an index by more than the space.
///
/// Scenario: the group of a measure over live facts of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn a_measure_over_live_facts_seeks() {
    let (found, planned) = judged(Part::Group(Group::Counted));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the group of the turns runs seeks a key or an index by more than the space.
///
/// Scenario: the group of the turns of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_turns_seek() {
    let (found, planned) = judged(Part::Group(Group::Turns));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the group of what takes no revision runs seeks a key or an index by more than the space.
///
/// Scenario: the group of what takes no revision of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn what_takes_no_revision_seeks() {
    let (found, planned) = judged(Part::Group(Group::Beside));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the courier's group runs seeks a key or an index by more than the space.
///
/// Scenario: the courier's group of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_courier_seeks() {
    let (found, planned) = judged(Part::Group(Group::Courier));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the followers' group runs seeks a key or an index by more than the space.
///
/// Scenario: the followers' group of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn followers_seek() {
    let (found, planned) = judged(Part::Group(Group::Followers));

    assert!(planned > 0, "no statement was planned");
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// Every statement the operator's group runs seeks a key or an index by more than the space.
///
/// Scenario: the operator's group of the storage suite runs on stores in memory, each statement any connection
/// runs gathered by SQLite's trace; each planned with its parameters unbound on the store of five
/// spaces and [`ROWS`] rows in each of `entry`, `fact`, `fact_party`, `counted` and `appended`, with
/// the store's statistics, and again on one of one row a table.
///
/// Expected behavior:
/// - its clauses held, so that the statements are those of its calls of the port;
/// - no statement but an export's read and those [`WHOLE`] lists reaches a table but one of
///   [`ONE_ROW`] by a scan, a skip-scan, an automatic index, or the space alone where its key or
///   index names more; every statement but those [`UNPLANNED`] lists is planned; each entry of the
///   two lists for its part is one it runs;
/// - each plan is the same on one row a table;
/// - each failure names the statement, the table and how it is reached.
#[test]
fn the_operator_seeks() {
    let (found, planned) = judged(Part::Group(Group::Operator));

    assert!(planned > 0, "no statement was planned");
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
