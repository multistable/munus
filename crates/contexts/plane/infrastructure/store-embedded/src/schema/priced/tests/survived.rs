// SPDX-License-Identifier: Apache-2.0
//! The statistics survive what a person or an operator does to a store: a person's `ANALYZE` or
//! `PRAGMA optimize`, which the opening of the store replaces whatever it wrote, and a restore of a
//! backup taken by a build that kept no statistics, or by this one, which writes them again.

use rusqlite::Connection;

use super::super::{held, standing, statistics};
use crate::ledger::{ENTRIES_BY_ID, FACTS_BY_ID};
use crate::operator::{image, restored};
use crate::scratch::Scratch;
use crate::{Clock, File, schema};

/// A clock at noon of the first day.
struct Noon;

impl Clock for Noon {
    fn now(&self) -> kernel::shape::ledger::Time {
        kernel::shape::ledger::Time(43_200)
    }
}

/// Returns whether `connection` holds exactly the fixed statistics, and plans a read of facts and
/// of entries by ids by the key and the index the test over every statement asks.
fn priced_and_planned(connection: &Connection) -> bool {
    let mut wanted = statistics(connection).unwrap();
    wanted.sort();
    let planned = |query: &str| -> Vec<String> {
        let explained = format!("EXPLAIN QUERY PLAN {}", query.replace("{ids}", "?, ?"));
        let mut statement = connection.prepare(&explained).unwrap();
        (statement.query_map(["s", "a", "b"], |row| row.get::<_, String>(3)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    standing(&held(connection).unwrap(), &wanted)
        && planned(FACTS_BY_ID) == ["SEARCH fact USING PRIMARY KEY (space=? AND id=?)"]
        && planned(ENTRIES_BY_ID) == ["SEARCH entry USING INDEX entry_id (space=? AND id=?)"]
}

/// A person's `ANALYZE`, and their `PRAGMA optimize`, leave a store that opens with exactly the
/// fixed statistics.
///
/// Scenario: a store on a file, two of its tables with a row each and the era and the clock with
/// theirs; on a connection of the person's own, a full `ANALYZE`, which writes a row under no index
/// for a table with none and the samples of `sqlite_stat4`; the store opened again. Then, on
/// another file, the tables read and `PRAGMA optimize` run, and the store opened again.
///
/// Expected behavior:
/// - after the `ANALYZE`, the person's statistics are not the fixed ones;
/// - after each, the store opens, and holds exactly the fixed statistics and no sample, and plans
///   a read by ids by the key and the index the test over every statement asks.
#[test]
fn a_store_a_person_analysed_opens_with_exactly_the_fixed_statistics() {
    let scratch = Scratch::new("priced-analysed");
    for (name, person) in [
        ("analyse", "ANALYZE;"),
        (
            "optimise",
            "SELECT count(*) FROM head; SELECT count(*) FROM fact; PRAGMA optimize;",
        ),
    ] {
        let path = scratch.path(name);
        drop(File::new(&path, Noon).unwrap());
        let theirs = Connection::open(&path).unwrap();
        theirs
            .execute_batch(
                "INSERT INTO head (space, generation, revision, time) VALUES ('s', 1, 1, 1);
                 INSERT INTO fact (space, id, written, revision) VALUES ('s', 'f', x'00', 1);",
            )
            .unwrap();
        theirs.execute_batch(person).unwrap();
        if name == "analyse" {
            assert!(!priced_and_planned(&theirs));
        }
        drop(theirs);

        drop(File::at(&path, Noon).unwrap());

        let reopened = Connection::open(&path).unwrap();
        assert!(priced_and_planned(&reopened), "after `{person}`");
    }
}

/// A backup a build that kept no statistics took restores into this build's store, and one this
/// build took carries no statistics and restores too; each restored store holds exactly the fixed
/// statistics.
///
/// Scenario: a store as a build with no statistics made it (this schema, its statistics' tables
/// dropped), holding a head and a fact, its image copied as that build copies one; and a store of
/// this build holding the same, its image taken by the backup's own read. Each restored, at era 1,
/// into a store of this build.
///
/// Expected behavior:
/// - this build's image holds no statistics' table;
/// - each restores, and the restored store reads the head and the fact, holds exactly the fixed
///   statistics, and plans a read by ids as the test over every statement asks.
#[test]
fn a_backup_restores_whichever_build_took_it() {
    let filled = |priced: bool| -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        schema::make(&mut connection).unwrap();
        if !priced {
            super::super::dropped(&connection).unwrap();
        }
        connection
            .execute_batch(
                "INSERT INTO head (space, generation, revision, time) VALUES ('s', 1, 1, 1);
                 INSERT INTO fact (space, id, written, revision) VALUES ('s', 'f', x'00', 1);",
            )
            .unwrap();
        connection
    };
    let older = filled(false).serialize("main").unwrap().to_vec();
    let (_, ours) = image(&mut filled(true), &mut |_| Ok(())).unwrap();
    let mut probe = Connection::open_in_memory().unwrap();
    probe
        .deserialize_read_exact("main", ours.as_slice(), ours.len(), true)
        .unwrap();
    let statistics_tables: i64 = probe
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'sqlite_stat%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(statistics_tables, 0);

    for backup in [older, ours] {
        let mut store = Connection::open_in_memory().unwrap();
        schema::make(&mut store).unwrap();
        restored(&mut store, backup, 1, &mut |_| Ok(())).unwrap();
        let kept: (String, String) = store
            .query_row("SELECT head.space, fact.id FROM head, fact", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .unwrap();
        assert_eq!(kept, ("s".to_owned(), "f".to_owned()));
        assert!(priced_and_planned(&store));
    }
}
