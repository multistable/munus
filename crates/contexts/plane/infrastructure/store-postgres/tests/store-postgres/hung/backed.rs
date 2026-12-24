// SPDX-License-Identifier: Apache-2.0
//! A backup behind another's lock on the store's entries: with a short bound on an answer it is
//! cut before the lock lets go, and gives its sink nothing; with a bound as long as a command's,
//! it waits the lock out, within the store's own lock wait, and the store's restore takes its
//! bytes whole.

use std::time::Duration;

use munus_store_postgres::{Connect, Postgres, Schema};
use store::{Era, Error, Ledger as _, Operator as _};
use tokio::time::Instant;
use tokio_postgres::Client;

use super::{BOUND, TIMEOUT};
use crate::factory::{connected, emptied, named, quoted, url};
use crate::fixture::{head, home, step};
use crate::operating::{Bytes, supply};

/// How long the test's own connection holds its lock on the store's entries: past the short bound
/// on an answer, and within the store's lock wait of ten seconds.
const HELD: Duration = Duration::from_millis(1_500);

/// A bound on an answer as long as a backup's command may take.
const LONG: Duration = Duration::from_secs(300);

/// Returns a store in a schema of its own under the test's word, whose space holds two entries,
/// served through a place whose calls wait `answered` for their answers, and a handle on it.
async fn filled(word: &str, answered: Duration) -> (String, Postgres) {
    let name = named(word, 0);
    emptied(&connected().await, &name).await;
    drop(Schema::new(&url(), &name).await.unwrap());
    let to = Connect::new(url()).timeout(TIMEOUT).answered(answered);
    let store = Schema::served(&to, &name)
        .await
        .unwrap()
        .open()
        .await
        .unwrap();
    store.commit(step(0, &["first", "second"])).await.unwrap();
    (name, store)
}

/// Takes `ACCESS EXCLUSIVE` on the entries of the store in the schema `name` on a connection of
/// the test's own, once the server grants it, and lets it go after [`HELD`] on a task of its own.
async fn locked(name: &str) {
    let holder: Client = connected().await;
    (holder.batch_execute(&format!(
        "BEGIN; LOCK TABLE {}.entry IN ACCESS EXCLUSIVE MODE",
        quoted(name)
    )))
    .await
    .unwrap();
    tokio::spawn(async move {
        tokio::time::sleep(HELD).await;
        drop(holder.batch_execute("COMMIT").await);
    });
}

/// A backup whose read outlasts its bound on an answer, behind another's lock, is cut, and gives
/// its sink nothing.
///
/// Scenario: a store on a real Postgres whose space holds two entries, its place's bound on an
/// answer half a second; a connection of the test's own holds `ACCESS EXCLUSIVE` on its entries
/// for 1.5 s; meanwhile the store is backed up into a sink in memory.
///
/// Expected behavior:
/// - the backup answers that the store is unavailable, not before the bound and before the lock
///   lets go;
/// - the sink holds nothing.
#[test]
fn a_backup_whose_read_outlasts_its_bound_behind_a_lock_is_cut_and_writes_nothing() {
    crate::factory::runtime().block_on(async {
        let (name, store) = filled("backup_cut", BOUND).await;
        locked(&name).await;
        let mut sink = Bytes::default();

        let started = Instant::now();
        let cut = store.backup(&mut sink).await;
        let took = started.elapsed();

        assert_eq!(cut, Err(Error::Unavailable));
        assert!(took >= BOUND && took < HELD, "{took:?}");
        assert!(sink.0.is_empty(), "{}", sink.0.len());
    });
}

/// With a bound as long as a command's, a backup behind another's lock waits it out within the
/// store's lock wait, and the store's own restore takes the copy whole.
///
/// Scenario: a store on a real Postgres whose space holds two entries, its place's bound on an
/// answer 300 seconds; a connection of the test's own holds `ACCESS EXCLUSIVE` on its entries for
/// 1.5 s; meanwhile the store is backed up into a sink in memory; then the copy is restored
/// through the same handle at the era 1.
///
/// Expected behavior:
/// - the backup is taken once the lock lets go, and gives the space's head at revision 2;
/// - the restore takes the copy and puts back that head.
#[test]
fn with_a_long_bound_a_backup_waits_out_a_lock_and_reads_back_whole() {
    crate::factory::runtime().block_on(async {
        let (name, store) = filled("backup_taken", LONG).await;
        locked(&name).await;
        let mut sink = Bytes::default();

        let started = Instant::now();
        let heads = store.backup(&mut sink).await.unwrap();
        let took = started.elapsed();
        let back = store.restore(&mut supply(&sink.0), Era(1)).await.unwrap();

        assert!(took >= HELD.saturating_sub(BOUND), "{took:?}");
        assert_eq!(heads, [(home(), head(2))]);
        assert_eq!(back, heads);
    });
}
