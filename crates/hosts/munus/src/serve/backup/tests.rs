// SPDX-License-Identifier: Apache-2.0
//! `munus backup`'s copy of a store on Postgres, in process, against the tests' database: a read
//! that outlasts a bound on an answer is cut, and gives the command's file nothing; with the
//! operator's bound the copy is taken, and the store's own restore takes it whole.

#[path = "../../../tests/munus/serve/postgres/sql.rs"]
mod sql;

use std::path::PathBuf;
use std::time::Duration;

use cli::serve::{Head, Postgres, Stored};
use cli::{Database as Refusal, Error};
use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Space, Time};
use kernel::shape::parties::{Author, Principal};
use store::{Commit, Era, Ledger as _, Operator as _, Recorded, Step, Supply};
use store_postgres::Schema;

use self::sql::Database;
use super::super::postgres;
use super::{copied, copied_through};

/// How long a call's answer is waited for in the test that cuts the read: far less than the lock
/// the test holds.
const SHORT: Duration = Duration::from_millis(300);

/// Returns a runtime of one thread.
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns the name of a schema of the test's own, `word`'s, which it empties before it makes a
/// store there: each run of the tests has a database of its own.
fn named(word: &str) -> String {
    format!("munus_unit_{word}")
}

/// Returns the settings of a store on Postgres in the schema `schema` of the tests' database.
fn settings(database: &Database, schema: &str) -> Postgres {
    let url = database.address(&database.user, "");
    Postgres {
        url: url.clone(),
        migrate_url: url,
        password: None,
        schema: schema.to_owned(),
        pool: 1,
        timeout: 10,
        data: PathBuf::from("data"),
    }
}

/// Returns a step of the owner's that makes the space `dev`'s first entry.
fn first() -> Step {
    let space = Space(Name("dev".to_owned()));
    let at = Bookmark {
        generation: Generation(1),
        revision: Revision(1),
    };
    let entry = Recorded {
        at,
        time: Time(1),
        author: Author::Owner(Principal(Name("owner".to_owned()))),
        id: Id("made".to_owned()),
        written: b"made".to_vec(),
        content: Vec::new(),
    };
    Step {
        entries: vec![entry],
        space,
        era: Era(0),
        expected: Bookmark {
            generation: Generation(0),
            revision: Revision(0),
        },
        heads: Vec::new(),
        facts: Vec::new(),
        signals: Vec::new(),
        measures: Vec::new(),
        turns: Vec::new(),
        values: Vec::new(),
        worked: None,
    }
}

/// Returns the settings of a store made in the schema `word` names, emptied first, holding
/// [`first`]'s entry.
fn made(database: &Database, word: &str) -> Postgres {
    let schema = named(word);
    database.ask(&format!(
        "DROP SCHEMA IF EXISTS {schema} CASCADE; CREATE SCHEMA {schema}"
    ));
    let settings = settings(database, &schema);
    runtime().block_on(async {
        let store = (Schema::new(&settings.url, &schema)
            .await
            .unwrap()
            .open()
            .await)
            .unwrap();
        let landed = store.commit(first()).await.unwrap();
        assert!(matches!(landed, Commit::Landed(_)), "{landed:?}");
    });
    settings
}

/// Holds `ACCESS EXCLUSIVE` on the entries of the store in `schema` for two seconds, on a thread
/// of its own, and returns once the server grants it: the test that holds it ends without waiting
/// for its end, and the server lets it go with the test's process.
fn locked(database: &Database, schema: &str) -> std::thread::JoinHandle<()> {
    let holding = database.clone();
    let lock = format!(
        "BEGIN; LOCK TABLE {schema}.entry IN ACCESS EXCLUSIVE MODE; SELECT pg_sleep(2); COMMIT"
    );
    let held = std::thread::spawn(move || holding.ask(&lock));
    database.ask(&format!(
        "DO $$ BEGIN WHILE NOT EXISTS (SELECT 1 FROM pg_locks l JOIN pg_class c ON c.oid = \
         l.relation JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = '{schema}' \
         AND c.relname = 'entry' AND l.mode = 'AccessExclusiveLock' AND l.granted) LOOP PERFORM \
         pg_sleep(0.01); END LOOP; END $$"
    ));
    held
}

/// A copy's bytes, given whole as a supply.
struct Given(Option<Vec<u8>>);

impl Supply for Given {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, store::Error>> + Send {
        std::future::ready(Ok(self.0.take()))
    }
}

/// A backup whose read outlasts its bound on an answer is refused, and gives the command's file
/// nothing.
///
/// Scenario: a store on Postgres holding one entry; a connection of the test's own holds
/// `ACCESS EXCLUSIVE` on its entries for two seconds; meanwhile a backup into a file in memory,
/// each of its calls' answers waited for 300 ms.
///
/// Expected behavior:
/// - it is refused `database_refused`, the store not copied for a store that did not answer;
/// - the file holds nothing.
#[test]
fn a_backup_whose_read_outlasts_its_bound_is_refused_and_writes_nothing() {
    let database = Database::tests();
    let settings = made(&database, "backup_cut");
    let _held = locked(&database, &settings.schema);
    let mut into = Vec::new();

    let copied = copied_through(Stored::Postgres(&settings), &mut into, |postgres| {
        Ok(postgres::backing(postgres)?.answered(SHORT))
    });

    assert_eq!(
        copied,
        Err(Error::Database(Refusal::Refused(
            "the store could not be copied: the store or the anchor could not be reached, did \
             not answer, or was busy"
                .to_owned()
        )))
    );
    assert!(into.is_empty(), "{}", into.len());
}

/// With the operator's bound, a backup is taken, and the store's own restore takes the copy whole.
///
/// Scenario: a store on Postgres holding one entry of `dev`; a backup into a file in memory, as
/// `munus backup` takes it; the copy then restored through the store's port into the same store,
/// at the era 1.
///
/// Expected behavior:
/// - the backup says `dev` at generation 1 and revision 1, and the restore puts back that head.
#[test]
fn with_the_operator_s_bound_a_backup_is_taken_and_reads_back_whole() {
    let database = Database::tests();
    let settings = made(&database, "backup_taken");
    let mut into = Vec::new();

    let backed = copied(Stored::Postgres(&settings), &mut into).unwrap();
    let restored = runtime().block_on(async {
        let place = Schema::at(&settings.url, &settings.schema).await.unwrap();
        let store = place.open().await.unwrap();
        store.restore(&mut Given(Some(into)), Era(1)).await.unwrap()
    });

    let head = Head {
        space: "dev".to_owned(),
        generation: 1,
        revision: 1,
    };
    assert_eq!(backed.heads, [head]);
    let space = Space(Name("dev".to_owned()));
    let at = Bookmark {
        generation: Generation(1),
        revision: Revision(1),
    };
    assert_eq!(restored, [(space, at)]);
}
