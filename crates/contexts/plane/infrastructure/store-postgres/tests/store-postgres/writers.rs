// SPDX-License-Identifier: Apache-2.0
//! What the store does beside another connection that no call of the port makes: an era moved
//! while a step waits on the head, a keep under way while a step rests on its signal, a call
//! dropped while it waits, and the time kept ahead of the database's clock, as a clock that ran
//! back; and a step a server takes no writes for.

use std::sync::Arc;

use kernel::shape::ledger::{Id, Signal, Time};
use munus_store_postgres::Schema;
use store::{Beside, By, Cause, Code, Commit, Era, Error, Guard, Kept, Ledger, Moved};

use crate::factory::{connected, named, opened, quoted, runtime, url, waiting};
use crate::fixture::{head, home, step};

/// A step begun while the era moves is refused for the era it then reads.
///
/// Scenario: a store whose space has one step; a connection of the tests takes the table of heads
/// in `EXCLUSIVE` mode and moves the era to 1, as a restore does, and holds it; a step of era 0 on
/// the space's head is committed meanwhile, and the era's move is then committed.
///
/// Expected behavior:
/// - the step waits on the table of heads;
/// - once the move is committed, it is refused as `stale_era`: the era is read after the head's
///   move;
/// - a read then gives era 1, the head as before, and no entry of the step.
#[test]
fn a_step_begun_while_the_era_moves_is_refused_for_the_era_it_then_reads() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("era").await;
        let schema = quoted(&named("era", 0));
        store.commit(step(0, &["first"])).await.unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        for moving in [
            format!("LOCK TABLE {schema}.head IN EXCLUSIVE MODE"),
            format!("UPDATE {schema}.era SET era = 1"),
        ] {
            admin.query_typed(&moving, &[]).await.unwrap();
        }
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let committing = tokio::spawn(async move { behind.commit(step(1, &["second"])).await });

        let waited = waiting(&named("era", 0), 1).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let answer = committing.await.unwrap();
        let read = store
            .read(&home(), By::Entries(vec![Id("second".to_owned())]))
            .await
            .unwrap();

        assert!(waited);
        assert_eq!(answer, Err(Error::StaleEra));
        assert_eq!(
            (read.era, read.head, read.rows),
            (Era(1), head(1), Vec::new())
        );
    });
}

/// A step that rests on a signal waits for a keep under way, and is then told the signal changed.
///
/// Scenario: a heartbeat about `t` is kept at 5; a connection of the tests changes its value to
/// one at 6, as a keep does, and holds its transaction open; a step on the empty head, resting on
/// the heartbeat at 5, is committed meanwhile, and the change is then committed (§1.3).
///
/// Expected behavior:
/// - the step waits on the signal's row, which it reads `FOR SHARE`;
/// - once the change is committed, the step is told the heartbeat about `t` changed;
/// - nothing of the step is written.
#[test]
fn a_step_that_rests_on_a_signal_waits_for_a_keep_under_way_and_is_then_told_it_changed() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("guard").await;
        let t = Id("t".to_owned());
        let kept = Kept {
            at: Time(5),
            value: b"five".to_vec(),
            due: None,
        };
        store
            .keep(&home(), Signal::Heartbeat, &t, kept, head(0))
            .await
            .unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        let changed = format!("UPDATE {}.signal SET at = 6", quoted(&named("guard", 0)));
        admin.query_typed(&changed, &[]).await.unwrap();
        let mut resting = step(0, &["rests"]);
        resting.signals = vec![Guard {
            signal: Signal::Heartbeat,
            about: t.clone(),
            at: Time(5),
        }];
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let committing = tokio::spawn(async move { behind.commit(resting).await });

        let waited = waiting(&named("guard", 0), 1).await;
        admin.batch_execute("COMMIT").await.unwrap();
        let answer = committing.await.unwrap();
        let read = store
            .read(&home(), By::Entries(vec![Id("rests".to_owned())]))
            .await
            .unwrap();

        assert!(waited);
        assert_eq!(
            answer,
            Ok(Commit::Moved(Moved::Signal {
                changed: vec![(Signal::Heartbeat, t)]
            }))
        );
        assert_eq!((read.head, read.rows), (head(0), Vec::new()));
    });
}

/// A call dropped while it waits leaves no transaction open.
///
/// Scenario: a store whose space has one step; a connection of the tests holds the head's row; a
/// step on that head is committed through one handle and, once it waits on the row, its call is
/// dropped, as a caller that gives up does; the row is then let go, and another handle commits a
/// step on the same head, and the first handle another after it.
///
/// Expected behavior:
/// - the dropped step waited on the row;
/// - the other handle's step lands at revision 2, and the first handle's at revision 3: the
///   dropped call's transaction was rolled back, and no lock of it stood;
/// - nothing of the dropped step is written, and no connection on the schema is left in a
///   transaction.
#[test]
fn a_call_dropped_while_it_waits_leaves_no_transaction_open() {
    runtime().block_on(async {
        let admin = connected().await;
        let name = named("dropped", 0);
        let (place, store) = opened("dropped").await;
        store.commit(step(0, &["first"])).await.unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        let held = format!("SELECT 1 FROM {}.head FOR UPDATE", quoted(&name));
        admin.query_typed(&held, &[]).await.unwrap();
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let dropped = tokio::spawn(async move { behind.commit(step(1, &["dropped"])).await });

        let waited = waiting(&name, 1).await;
        dropped.abort();
        let cancelled = dropped.await.is_err();
        admin.batch_execute("ROLLBACK").await.unwrap();
        let other = place.open().await.unwrap();
        let landed = [
            other.commit(step(1, &["after"])).await,
            store.commit(step(2, &["again"])).await,
        ];
        let read = other
            .read(&home(), By::Entries(vec![Id("dropped".to_owned())]))
            .await
            .unwrap();
        let open: i64 = admin
            .query_typed_one(
                "SELECT count(*) FROM pg_catalog.pg_stat_activity
                 WHERE state LIKE 'idle in transaction%' AND strpos(query, $1) > 0",
                &[(&name, tokio_postgres::types::Type::TEXT)],
            )
            .await
            .unwrap()
            .get(0);

        assert!(waited && cancelled);
        assert_eq!(
            landed,
            [Ok(Commit::Landed(head(2))), Ok(Commit::Landed(head(3)))]
        );
        assert_eq!((read.rows, open), (Vec::new(), 0));
    });
}

/// The store's time never runs back past the latest time it gave.
///
/// Scenario: a store's time is read; the latest time it gave is then put an hour ahead in SQL,
/// as the database's clock would stand after it ran back an hour; then set to 0.
///
/// Expected behavior:
/// - while the time kept is ahead, the store answers it, twice;
/// - once it is behind, the store answers the database's clock again, not before the first time
///   it gave.
#[test]
fn the_store_s_time_never_runs_back_past_the_latest_it_gave() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("clock").await;
        let schema = quoted(&named("clock", 0));
        let first = store.time().await.unwrap();
        let ahead: i64 = admin
            .query_typed_one(
                &format!("UPDATE {schema}.clock SET latest = latest + 3600 RETURNING latest"),
                &[],
            )
            .await
            .unwrap()
            .get(0);

        let kept = [store.time().await.unwrap(), store.time().await.unwrap()];
        let behind = format!("UPDATE {schema}.clock SET latest = 0");
        admin.query_typed(&behind, &[]).await.unwrap();
        let after = store.time().await.unwrap();

        let ahead = Time(u64::try_from(ahead).unwrap());
        assert_eq!(kept, [ahead, ahead]);
        assert!(after >= first && after < ahead, "{after:?} after {first:?}");
    });
}

/// A step on a server that takes no writes is unusable, read-only, named by its SQLSTATE: no call
/// made again lands it until the server takes writes.
///
/// Scenario: a store made in a schema of its own; a handle on it through an address whose
/// connections begin every transaction read-only (`default_transaction_read_only`), as a standby
/// does; a step of one entry on the empty head committed through it, then read through the first
/// handle.
///
/// Expected behavior:
/// - the step answers `unusable`, read-only, named `SQLSTATE 25006`;
/// - the first handle reads no entry of it.
#[test]
fn a_step_on_a_server_that_takes_no_writes_is_unusable_and_read_only() {
    runtime().block_on(async {
        let (_place, store) = opened("read only").await;
        let join = if url().contains('?') { '&' } else { '?' };
        let read_only = format!(
            "{}{join}options=-c%20default_transaction_read_only%3Don",
            url()
        );
        let at = Schema::at(&read_only, &named("read only", 0))
            .await
            .unwrap();
        let refusing = at.open().await.unwrap();

        let refused = refusing.commit(step(0, &["e1"])).await;
        let read = store
            .read(&home(), By::Entries(vec![Id("e1".to_owned())]))
            .await;

        let read_only = Cause::ReadOnly(Code::Sqlstate(*b"25006"));
        assert_eq!(refused, Err(Error::Unusable(read_only)));
        assert_eq!(read.map(|read| read.rows.len()), Ok(0));
    });
}
