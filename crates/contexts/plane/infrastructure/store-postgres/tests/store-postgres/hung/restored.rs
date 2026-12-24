// SPDX-License-Identifier: Apache-2.0
//! A restore cut short on either side of its commit: before the commit is sent, by the bound on an
//! answer while a statement of the transaction still works, it is refused, and the server ends the
//! transaction without committing it once the statement is done, so the store stands as it was;
//! after the commit is sent and before its answer comes, it says that the commit was not answered,
//! and the store may hold the backup, as here it does.

use std::time::Duration;

use munus_store_postgres::{Connect, Schema, Stopped};
use store::{By, Era, Error, Ledger, Operator as _};
use tokio::time::Instant;
use tokio_postgres::types::Type;

use super::{BOUND, LIMIT, Relay, TIMEOUT, through, timed, within};
use crate::factory::{connected, emptied, named, quoted, runtime, url};
use crate::fixture::{head, home, step};
use crate::operating::{Bytes, supply};

/// How long the trigger of the first test sleeps as the restore sets the era: past the bound on an
/// answer, and within the test's limit.
const SLEEP: &str = "1.5";

/// Returns, once no statement of the schema `name` that sets the era runs on the tests' database,
/// whether that came within the test's limit.
async fn settled(name: &str) -> bool {
    let client = connected().await;
    let running = format!("%{}.era SET era%", quoted(name));
    let started = Instant::now();
    while started.elapsed() < LIMIT {
        let row = (client.query_typed_one(
            "SELECT count(*) FROM pg_stat_activity \
             WHERE query LIKE $1 AND pid <> pg_backend_pid()",
            &[(&running, Type::TEXT)],
        ))
        .await
        .unwrap();
        if row.get::<_, i64>(0) == 0 {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

/// A restore cut by the bound on an answer before its commit is sent is refused, and the store
/// stands as it was once the statement it cut has run out.
///
/// Scenario: a store on a real Postgres, its place's bound on an answer half a second, whose space
/// holds an entry when it is backed up and a second after; a trigger of the tests' own that sleeps
/// 1.5 s as a statement sets the store's era. The store is restored from the backup at era 1; the
/// test waits until no statement that sets the era runs, then reads the space.
///
/// Expected behavior:
/// - the restore is refused within the test's limit, 3.5 s, and not before the bound, as
///   unavailable before its commit was sent;
/// - once the sleep is done, the space reads at era 0 at revision 2, its second entry there.
#[test]
fn a_restore_cut_before_its_commit_is_sent_leaves_the_store_as_it_stood() {
    runtime().block_on(async {
        let name = named("slept", 0);
        emptied(&connected().await, &name).await;
        drop(Schema::new(&url(), &name).await.unwrap());
        let bounded = Connect::new(url()).timeout(TIMEOUT).answered(BOUND);
        let place = Schema::served(&bounded, &name).await.unwrap();
        let store = place.open().await.unwrap();
        store.commit(step(0, &["first"])).await.unwrap();
        let mut backup = Bytes::default();
        store.backup(&mut backup).await.unwrap();
        store.commit(step(1, &["second"])).await.unwrap();
        let schema = quoted(&name);
        (connected().await)
            .batch_execute(&format!(
                "CREATE FUNCTION {schema}.slept() RETURNS trigger LANGUAGE plpgsql AS \
                 $$ BEGIN PERFORM pg_sleep({SLEEP}); RETURN NEW; END $$; \
                 CREATE TRIGGER slept BEFORE UPDATE ON {schema}.era \
                 FOR EACH ROW EXECUTE FUNCTION {schema}.slept()"
            ))
            .await
            .unwrap();

        let (cut, took) = timed(store.restored(&mut supply(&backup.0), Era(1))).await;
        let done = settled(&name).await;
        let read = within(store.read(&home(), By::Entries(Vec::new()))).await;

        assert_eq!(cut, Some(Err(Stopped::BeforeCommit(Error::Unavailable))));
        assert!(took >= BOUND, "{took:?}");
        assert!(done, "a statement that sets the era still ran");
        let read = read.unwrap();
        assert_eq!((read.era, read.head), (Era(0), head(2)));
    });
}

/// A restore whose commit is sent and never answered says that the commit was not answered, and
/// the store may hold the backup: here it does.
///
/// Scenario: a store served through a relay, its place's bound on an answer half a second, whose
/// space holds an entry when it is backed up and a second after; the relay answers a connection
/// nothing more once it sends `COMMIT`. The store is restored from the backup at era 1; the relay
/// carries again; the handle reads the space.
///
/// Expected behavior:
/// - the restore answers within the test's limit, 3.5 s, and not before the bound, that its commit
///   was not answered;
/// - the space reads at era 1 at revision 1: the commit landed.
#[test]
fn a_restore_whose_commit_is_not_answered_says_so_and_may_have_landed() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = through("unanswered", &relay).await;
        store.commit(step(0, &["first"])).await.unwrap();
        let mut backup = Bytes::default();
        store.backup(&mut backup).await.unwrap();
        store.commit(step(1, &["second"])).await.unwrap();

        relay.mute_at(b"COMMIT\0");
        let (cut, took) = timed(store.restored(&mut supply(&backup.0), Era(1))).await;
        relay.carry();
        let read = within(store.read(&home(), By::Entries(Vec::new()))).await;

        assert_eq!(cut, Some(Err(Stopped::AtCommit)));
        assert!(took >= BOUND, "{took:?}");
        let read = read.unwrap();
        assert_eq!((read.era, read.head), (Era(1), head(1)));
    });
}
