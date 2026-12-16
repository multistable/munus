// SPDX-License-Identifier: Apache-2.0
//! A connection the server or a pooler ended, as a restart of the server or a dropped network
//! does: one found closed as a call takes it, or whose session a call's statement found ended, its
//! `COMMIT` among them, by whichever field of the answer says so, is opened again first, so that a
//! call fails only where it met the loss itself; and a commit cut in flight is never sent again by
//! the store, so that its caller's retry under the act's id lands it once.

use std::sync::Arc;
use std::time::Duration;

use kernel::shape::ledger::Id;
use store::{By, Commit, Error, Ledger, Moved};
use tokio_postgres::types::Type;

use crate::factory::{connected, named, opened, quoted, runtime, waiting};
use crate::fixture::{head, home, step};
use crate::relay::{Frame, POOLER, Relay};

/// Error frames that each say the session ended by one field alone: the severity in the field
/// never translated, beside one in another language; the severity in its translated field alone;
/// and, beside a severity in another language, a SQLSTATE of a connection's failure, then one of the
/// server shutting down. The first two's code, too many connections, says nothing of the end.
const ALONE: [Frame; 4] = [
    &[
        (b'S', "FATALE"),
        (b'V', "FATAL"),
        (b'C', "53300"),
        (b'M', "ended"),
    ],
    &[(b'S', "FATAL"), (b'C', "53300"), (b'M', "ended")],
    &[(b'S', "FATALE"), (b'C', "08006"), (b'M', "ended")],
    &[(b'S', "FATALE"), (b'C', "57P01"), (b'M', "ended")],
];

/// How many times a test reads whether the server still holds the connections it ended.
const LOOKS: u32 = 20_000;

/// How many times a caller makes a commit again where it was answered unavailable, as a client
/// retries an act under its id.
const RETRIES: usize = 3;

/// How many times a test ends the handle's connection and reads at once after it.
const ROUNDS: usize = 12;

/// How many times a test looks for the handle's connection idle on the server, a pause apart.
const SOUGHT: u32 = 200;

/// Ends on the server each connection whose last statement names the schema `name` and that meets
/// `which`, a condition on the server's view of it, as an administrator or a restart does; waits
/// until the server holds none of them, then reads once more, so that the store's connection task
/// has read the end; and returns how many it ended.
async fn ended(name: &str, which: &str) -> i64 {
    let client = connected().await;
    let theirs = format!(
        "FROM pg_catalog.pg_stat_activity
         WHERE strpos(query, $1) > 0 AND pid <> pg_backend_pid() AND {which}"
    );
    let count = |text: String| {
        let client = &client;
        async move {
            let row = client
                .query_typed_one(&text, &[(&name, Type::TEXT)])
                .await
                .unwrap();
            row.get::<_, i64>(0)
        }
    };
    let ended = count(format!("SELECT count(pg_terminate_backend(pid)) {theirs}")).await;
    for _ in 0..LOOKS {
        if count(format!("SELECT count(*) {theirs}")).await == 0 {
            count(format!("SELECT count(*) {theirs}")).await;
            return ended;
        }
        tokio::task::yield_now().await;
    }
    panic!("the server still holds a connection on `{name}` it was told to end")
}

/// A connection the server ended while no call held it is opened again by the next call that takes
/// it, which answers as it would have: no call fails.
///
/// Scenario: a store whose space has one step, served through a relay, which its handle then reads;
/// the tests' own connection ends the handle's connection on the server (`pg_terminate_backend`),
/// as a restart of the server or a dropped network does, and waits until the server holds it no
/// more and no connection through the relay is open, the handle's task having read the end. The
/// handle reads the step's entry, then commits a second step.
///
/// Expected behavior:
/// - the tests ended one connection;
/// - the read answers the entry at the head of revision 1, through a fresh connection;
/// - the second step lands at revision 2.
#[test]
fn a_connection_the_server_ended_while_no_call_held_it_is_opened_again_and_no_call_fails() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = relay.opened("reopened").await;
        store.commit(step(0, &["first"])).await.unwrap();
        let first = || By::Entries(vec![Id("first".to_owned())]);
        store.read(&home(), first()).await.unwrap();

        let ended = ended(&named("reopened", 0), "true").await;
        relay.drained().await;
        let after = store.read(&home(), first()).await;
        let landed = store.commit(step(1, &["second"])).await;

        assert_eq!(ended, 1);
        assert_eq!(
            after.map(|read| (read.head, read.rows.len())),
            Ok((head(1), 1))
        );
        assert_eq!(landed, Ok(Commit::Landed(head(2))));
    });
}

/// A call whose answer is its connection's end, as a pooler in front of the server sends it, is
/// the one call that fails: the call after it, at once, opens a fresh connection, though the
/// pooler still holds the ended one open and would answer nothing on it.
///
/// Scenario: a store whose space has one step, served through a relay that stands for a pooler;
/// the relay answers the next statement sent, the handle's read of the step's entry, with the
/// frame `PgBouncer` ends a connection with, `FATAL` in `S` and no `V`, SQLSTATE `08P01`, in place
/// of the server's answer, and keeps the connection open past it, carrying nothing more. At once,
/// the handle reads the entry again, then commits a second step.
///
/// Expected behavior:
/// - the first read answers `unavailable`;
/// - the second reads the entry at the head of revision 1, through a fresh connection;
/// - the second step lands at revision 2.
#[test]
fn a_call_answered_by_its_connection_s_end_is_the_one_call_that_fails() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = relay.opened("pooled").await;
        store.commit(step(0, &["first"])).await.unwrap();
        let first = || By::Entries(vec![Id("first".to_owned())]);

        relay.end_next(POOLER);
        let lost = store.read(&home(), first()).await;
        let after = store.read(&home(), first()).await;
        let landed = store.commit(step(1, &["second"])).await;
        relay.close();

        assert_eq!(lost.err(), Some(Error::Unavailable));
        assert_eq!(
            after.map(|read| (read.head, read.rows.len())),
            Ok((head(1), 1))
        );
        assert_eq!(landed, Ok(Commit::Landed(head(2))));
    });
}

/// Each field that says a session ended marks the connection alone: a call answered by a frame
/// that says so by one field only is the one call that fails.
///
/// Scenario: a store whose space has one step, served through a relay that stands for a pooler;
/// for each of four frames, the relay answers the next statement sent, the handle's read of the
/// step's entry, with the frame in place of the server's answer, keeping the connection open, and
/// at once the handle reads the entry again. The frames: `FATAL` in `V` alone; `FATAL` in `S` with
/// no `V`; and, their severity in another language, SQLSTATE `08006`, then `57P01`.
///
/// Expected behavior:
/// - each first read answers `unavailable`;
/// - each second reads the entry at the head of revision 1, through a fresh connection.
#[test]
fn each_field_that_says_a_session_ended_makes_its_call_the_one_that_fails() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = relay.opened("alone").await;
        store.commit(step(0, &["first"])).await.unwrap();
        let first = || By::Entries(vec![Id("first".to_owned())]);

        let mut answered = Vec::new();
        for frame in ALONE {
            relay.end_next(frame);
            let lost = store.read(&home(), first()).await;
            let after = store.read(&home(), first()).await;
            answered.push((lost.err(), after.map(|read| (read.head, read.rows.len()))));
        }
        relay.close();

        let each = (Some(Error::Unavailable), Ok((head(1), 1)));
        assert_eq!(answered, vec![each; ALONE.len()]);
    });
}

/// A commit whose `COMMIT` is answered by its session's end is the one call that fails: the call
/// after it, at once, opens a fresh connection, though the ended one stays open to the client, as
/// a pooler keeps it until it reads the server's end.
///
/// Scenario: a store whose space has one step, served through a relay that holds open to the
/// client each connection the server ends; the tests' own connection adds to the store's schema a
/// trigger deferred to the commit of each entry, which ends its own session
/// (`pg_terminate_backend` of its own process), as a server that ends a session at its commit
/// does. The handle commits a second step, whose `COMMIT` meets the end; at once, it reads the
/// first step's entry.
///
/// Expected behavior:
/// - the commit answers `unavailable`;
/// - the read answers the entry at the head of revision 1, through a fresh connection: the second
///   step never landed.
#[test]
fn a_commit_whose_commit_met_its_session_s_end_is_the_one_call_that_fails() {
    runtime().block_on(async {
        let admin = connected().await;
        let relay = Relay::new().await;
        let (_place, store) = relay.opened("at-commit").await;
        store.commit(step(0, &["first"])).await.unwrap();
        let schema = quoted(&named("at-commit", 0));
        let ends = format!(
            "CREATE FUNCTION {schema}.ends() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN
                 PERFORM pg_terminate_backend(pg_backend_pid());
                 PERFORM pg_sleep(5);
                 RETURN NULL;
             END $$;
             CREATE CONSTRAINT TRIGGER ends AFTER INSERT ON {schema}.entry
                 DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION {schema}.ends()"
        );
        admin.batch_execute(&ends).await.unwrap();
        relay.hold();

        let cut = store.commit(step(1, &["second"])).await;
        let after = store
            .read(&home(), By::Entries(vec![Id("first".to_owned())]))
            .await;
        relay.close();

        assert_eq!(cut, Err(Error::Unavailable));
        assert_eq!(
            after.map(|read| (read.head, read.rows.len())),
            Ok((head(1), 1))
        );
    });
}

/// A call made at once after the server ended the handle's connection fails only where it met the
/// end itself: the call after one that took the end as its answer opens a fresh connection, though
/// the connection's task may not have read the close yet.
///
/// Scenario: a store whose space has one step, which its handle reads; then twelve times, the
/// tests' own connection ends the handle's connection on the server, found idle, as a restart of
/// the server does (`pg_terminate_backend`), and at once the handle reads the step's entry three
/// times, one after another, waiting for neither the server nor the handle's task.
///
/// Expected behavior:
/// - each round ended one connection;
/// - in each, one read at most fails, and the last reads the entry: a read that met the end is the
///   one that fails, and the read after it never sends on the connection that ended.
#[test]
fn a_call_after_one_that_met_the_server_s_end_opens_a_fresh_connection() {
    runtime().block_on(async {
        let admin = connected().await;
        let name = named("ended-at-once", 0);
        let (_place, store) = opened("ended-at-once").await;
        store.commit(step(0, &["first"])).await.unwrap();
        let idle = "SELECT pg_terminate_backend(pid) FROM pg_catalog.pg_stat_activity
            WHERE pid <> pg_backend_pid() AND state = 'idle' AND strpos(query, $1) > 0";

        let mut rounds = Vec::new();
        for _ in 0..ROUNDS {
            store
                .read(&home(), By::Entries(vec![Id("first".to_owned())]))
                .await
                .ok();
            let mut ended = 0;
            for _ in 0..SOUGHT {
                ended = admin
                    .query_typed(idle, &[(&name, Type::TEXT)])
                    .await
                    .unwrap()
                    .len();
                if ended > 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let mut read = Vec::new();
            for _ in 0..3 {
                let answered = store
                    .read(&home(), By::Entries(vec![Id("first".to_owned())]))
                    .await;
                read.push(answered.is_ok());
            }
            rounds.push((ended, read));
        }

        let lost: Vec<&(usize, Vec<bool>)> = (rounds.iter())
            .filter(|(ended, read)| {
                *ended != 1
                    || read.iter().filter(|ok| !**ok).count() > 1
                    || read.last() != Some(&true)
            })
            .collect();
        assert_eq!(lost, Vec::<&(usize, Vec<bool>)>::new(), "{rounds:?}");
    });
}

/// A commit cut in flight answers unavailable, and is never applied twice: the store sends it no
/// more, and its caller's retry of the same step lands it once.
///
/// Scenario: a store whose space has one step; the tests' own connection holds the head's row, so
/// that the handle's commit of a second step waits on it; once it waits, the tests end the
/// handle's connection on the server, as a crash of the server mid-commit does, and let the row
/// go. The caller commits the same step again, as a client retries an act under its id, while it
/// is answered `unavailable`, at most three times; then once more.
///
/// Expected behavior:
/// - the commit waited on the row, and the tests ended the one connection waiting;
/// - the cut commit answers `unavailable`: whether it landed is not the store's to know, so it
///   never sends it again itself;
/// - the retry lands the step at revision 2, on a fresh connection, at its first attempt;
/// - the step made once more is told the head moved to revision 2, and the ledger holds its entry
///   once.
#[test]
fn a_commit_cut_in_flight_answers_unavailable_and_its_retry_lands_it_once() {
    runtime().block_on(async {
        let admin = connected().await;
        let name = named("cut", 0);
        let (_place, store) = opened("cut").await;
        store.commit(step(0, &["first"])).await.unwrap();
        admin.batch_execute("BEGIN").await.unwrap();
        let held = format!("SELECT 1 FROM {}.head FOR UPDATE", quoted(&name));
        admin.query_typed(&held, &[]).await.unwrap();
        let store = Arc::new(store);
        let behind = Arc::clone(&store);
        let committing = tokio::spawn(async move { behind.commit(step(1, &["second"])).await });

        let waited = waiting(&name, 1).await;
        let ended = ended(&name, "wait_event_type = 'Lock'").await;
        admin.batch_execute("ROLLBACK").await.unwrap();
        let cut = committing.await.unwrap();
        let mut retries = Vec::new();
        while retries.len() < RETRIES {
            let answer = store.commit(step(1, &["second"])).await;
            let unavailable = answer == Err(Error::Unavailable);
            retries.push(answer);
            if !unavailable {
                break;
            }
        }
        let again = store.commit(step(1, &["second"])).await;
        let read = store
            .read(&home(), By::Entries(vec![Id("second".to_owned())]))
            .await
            .unwrap();

        assert!(waited);
        assert_eq!(ended, 1);
        assert_eq!(cut, Err(Error::Unavailable));
        assert_eq!(retries, [Ok(Commit::Landed(head(2)))]);
        assert_eq!(again, Ok(Commit::Moved(Moved::Head { now: head(2) })));
        assert_eq!((read.head, read.rows.len()), (head(2), 1));
    });
}
