// SPDX-License-Identifier: Apache-2.0
//! A server that hangs, behind a relay of the tests' own in front of the tests' Postgres, which
//! falls silent on demand, or once a connection sends a given text: a start is refused within its
//! timeout, whether the handshake or a statement after it goes unanswered, and so is a connection
//! opened again in a lost one's place; a call is cut within the place's bound on an answer, and
//! the next opens a fresh connection; a commit whose answer never comes is cut too, though it
//! landed, and its retry finds it there once; and so are a keep over a value and a step resting on
//! one, past the lock keyed by their fact. Neither keepalives nor `tcp_user_timeout` would find any
//! of these, since the relay's host answers both. A restore cut on either side of its commit says
//! which (`restored`); a backup behind another's lock is cut by a short bound, and waits a long
//! one out (`backed`).

mod backed;
mod restored;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use kernel::shape::ledger::Id;
use munus_store_postgres::{Connect, Postgres, Schema, Unopened};
use store::{By, Commit, Error, Ledger, Moved};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Instant;

use crate::carried::{ending, found, kept_over};
use crate::factory::{connected, emptied, named, runtime, url};
use crate::fixture::{head, home, step};
use crate::tls::upstream;

/// How long a test's place waits for a connection.
const TIMEOUT: Duration = Duration::from_millis(500);

/// How long a test's place waits for a call's answer.
const BOUND: Duration = Duration::from_millis(500);

/// How long a test waits for what it asks before it finds it hung: past either bound by three
/// seconds, the margin a test run beside others under load may need, and within what a test may
/// take.
const LIMIT: Duration = Duration::from_millis(3_500);

/// What a relay and the connections it carries share: whether it carries nothing, the text after
/// which a connection is answered nothing more, and how many connections it took.
#[derive(Default)]
struct Carrying {
    /// How many connections it took.
    taken: AtomicUsize,
    /// Whether nothing is carried, either way, on any connection.
    silent: AtomicBool,
    /// The text that, once a connection sends it, ends what it is answered.
    muting: Mutex<Option<Vec<u8>>>,
}

/// A relay on `127.0.0.1` in front of the tests' Postgres: each connection it takes is carried to
/// that Postgres and back, as a task of the runtime it was made on, which ends with it.
struct Relay {
    /// The port it listens on.
    port: u16,
    /// What its connections share.
    carrying: Arc<Carrying>,
}

impl Relay {
    /// Returns a relay listening on a port the system chose, carrying everything.
    async fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let carrying = Arc::new(Carrying::default());
        let server = upstream(&url().parse().unwrap());
        let shared = Arc::clone(&carrying);
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                shared.taken.fetch_add(1, Ordering::SeqCst);
                let Ok(to) = TcpStream::connect(server).await else {
                    continue;
                };
                tokio::spawn(carried(socket, to, Arc::clone(&shared)));
            }
        });
        Self { port, carrying }
    }

    /// Returns the address of the tests' database through the relay.
    fn address(&self) -> String {
        let address: tokio_postgres::Config = url().parse().unwrap();
        let user = address.get_user().unwrap_or_default();
        let database = address.get_dbname().unwrap_or_default();
        format!("postgresql://{user}@127.0.0.1:{}/{database}", self.port)
    }

    /// Returns how many connections it took.
    fn taken(&self) -> usize {
        self.carrying.taken.load(Ordering::SeqCst)
    }

    /// Carries nothing more, on any connection, which each stays open.
    fn silence(&self) {
        self.carrying.silent.store(true, Ordering::SeqCst);
    }

    /// Answers each connection nothing more once it sends `text`.
    fn mute_at(&self, text: &[u8]) {
        *self
            .carrying
            .muting
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(text.to_vec());
    }

    /// Carries everything again, on each connection opened from now.
    fn carry(&self) {
        self.carrying.silent.store(false, Ordering::SeqCst);
        *self
            .carrying
            .muting
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Carries one connection, `from` the client `to` the server and back, as `carrying` says.
async fn carried(from: TcpStream, to: TcpStream, carrying: Arc<Carrying>) {
    let ((from_client, to_client), (from_server, to_server)) = (from.into_split(), to.into_split());
    let muted = Arc::new(AtomicBool::new(false));
    let (sent, answers) = (Arc::clone(&carrying), Arc::clone(&muted));
    let mut seen = Vec::new();
    tokio::spawn(pumped(from_client, to_server, move |bytes| {
        let text = sent
            .muting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(text) = text {
            seen.extend_from_slice(bytes);
            if seen.windows(text.len()).any(|window| window == text) {
                answers.store(true, Ordering::SeqCst);
            }
            seen.drain(..seen.len().saturating_sub(text.len()));
        }
        !sent.silent.load(Ordering::SeqCst)
    }));
    pumped(from_server, to_client, move |_| {
        !carrying.silent.load(Ordering::SeqCst) && !muted.load(Ordering::SeqCst)
    })
    .await;
}

/// Reads `from` until it ends, writing to `to` what `passes` lets through, then ends `to`.
async fn pumped(
    mut from: OwnedReadHalf,
    mut to: OwnedWriteHalf,
    mut passes: impl FnMut(&[u8]) -> bool + Send,
) {
    let mut chunk = vec![0; 16 * 1024];
    while let Ok(read) = from.read(&mut chunk).await {
        let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        if passes(bytes) && to.write_all(bytes).await.is_err() {
            break;
        }
    }
    drop(to.shutdown().await);
}

/// Returns how a place through `relay` connects: within the tests' timeout and bound.
fn bounded(relay: &Relay) -> Connect {
    Connect::new(relay.address())
        .timeout(TIMEOUT)
        .answered(BOUND)
}

/// Returns a new store in a schema of its own under the test's word, made through the tests' own
/// address, then served through `relay`, and a handle on it opened there.
async fn through(word: &str, relay: &Relay) -> (Schema, Postgres) {
    let name = named(word, 0);
    emptied(&connected().await, &name).await;
    drop(Schema::new(&url(), &name).await.unwrap());
    let place = Schema::served(&bounded(relay), &name).await.unwrap();
    let store = place.open().await.unwrap();
    (place, store)
}

/// Returns what `asked` answered within the test's limit, none where it did not, and how long it
/// took.
async fn timed<T>(asked: impl Future<Output = T>) -> (Option<T>, Duration) {
    let started = Instant::now();
    let answered = tokio::time::timeout(LIMIT, asked).await.ok();
    (answered, started.elapsed())
}

/// Returns what `asked` answered, failing the test where it did not within the test's limit, so
/// that a call left waiting on a connection that hangs fails the test and never holds it.
async fn within<T>(asked: impl Future<Output = T>) -> T {
    let (answered, _) = timed(asked).await;
    answered.unwrap_or_else(|| panic!("no answer within {LIMIT:?}"))
}

/// A start on a server that never answers is refused within its timeout, whether the server takes
/// no handshake or answers it and then nothing more: not the server's settings, not the user's
/// rights, not the store's version.
///
/// Scenario: a relay that carries nothing; then three that stop answering a connection once it
/// asks, after its handshake, the server's settings, the user's rights on the schema, or the
/// store's version. A server's start, `Schema::served`, through each at once, with a timeout of
/// half a second.
///
/// Expected behavior:
/// - each start answers within the test's limit, 3.5 s, and not before its timeout;
/// - each is refused as the store unavailable.
#[test]
fn a_start_on_a_server_that_stops_answering_is_refused_within_its_timeout() {
    runtime().block_on(async {
        let silent = Relay::new().await;
        silent.silence();
        let (settings, rights, version) =
            (Relay::new().await, Relay::new().await, Relay::new().await);
        settings.mute_at(b"server_version_num");
        rights.mute_at(b"has_schema_privilege");
        version.mute_at(b"SELECT version FROM");
        let schema = named("unanswered", 0);
        let start = |relay: &Relay| {
            let (to, schema) = (bounded(relay), schema.clone());
            tokio::spawn(async move { timed(Schema::served(&to, &schema)).await })
        };

        let starts = [&silent, &settings, &rights, &version].map(start);
        let mut answered = Vec::new();
        for started in starts {
            let (answer, took) = started.await.unwrap();
            answered.push((answer.map(Result::err), took >= TIMEOUT));
        }

        let unavailable = Some(Some(Unopened::Store(Error::Unavailable)));
        assert_eq!(answered, vec![(unavailable, true); 4]);
    });
}

/// A migration, applied or planned, on a server that stops answering at the user's rights is
/// refused within its timeout, as a start is.
///
/// Scenario: a relay that stops answering a connection once it asks the user's rights on the
/// schema, after its handshake and the server's settings; `Schema::migrate` and
/// `Schema::planned` through it at once, with a timeout of half a second.
///
/// Expected behavior:
/// - each answers within the test's limit, 3.5 s, and not before its timeout;
/// - each is refused as the store unavailable.
#[test]
fn a_migration_on_a_server_that_stops_answering_at_the_rights_is_refused_within_its_timeout() {
    runtime().block_on(async {
        let muted = Relay::new().await;
        muted.mute_at(b"has_schema_privilege");
        let (schema, to) = (named("unchecked", 0), bounded(&muted));

        let planning = {
            let (to, schema) = (to.clone(), schema.clone());
            tokio::spawn(async move { timed(Schema::planned(&to, &schema)).await })
        };
        let (applied, applying) = timed(Schema::migrate(&to, &schema)).await;
        let (planned, planning) = planning.await.unwrap();

        let unavailable = Some(Some(Unopened::Store(Error::Unavailable)));
        assert_eq!(applied.map(Result::err), unavailable);
        assert_eq!(planned.map(Result::err), unavailable);
        assert!(applying >= TIMEOUT && planning >= TIMEOUT);
    });
}

/// A connection idle past the place's bound on an answer is not cut: a call takes its deadline
/// off as it lets the connection go, and the next sets its own.
///
/// Scenario: a store served through a relay that carries everything, with a bound on an answer of
/// half a second, which commits one step; the handle idles for twice the bound; it reads the
/// step's entry, then reads it again.
///
/// Expected behavior:
/// - each read finds the entry, once;
/// - the relay takes no connection more after the commit: none was cut and opened again, which a
///   call would not see.
#[test]
fn a_connection_idle_past_the_bound_on_an_answer_is_not_cut() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = through("idle", &relay).await;
        Box::pin(within(store.commit(step(0, &["first"]))))
            .await
            .unwrap();
        let taken = relay.taken();
        tokio::time::sleep(BOUND * 2).await;

        let first = || By::Entries(vec![Id("first".to_owned())]);
        let read = within(store.read(&home(), first())).await;
        let again = within(store.read(&home(), first())).await;

        let rows = (
            read.map(|read| read.rows.len()),
            again.map(|read| read.rows.len()),
        );
        assert_eq!(rows, (Ok(1), Ok(1)));
        assert_eq!(relay.taken(), taken);
    });
}

/// A connection opened again in a lost one's place, on a server that never answers, is refused
/// within the place's timeout, and the call after it, on a server that answers again, opens one.
///
/// Scenario: a store served through a relay, with a timeout and a bound on an answer of half a
/// second each, which holds one step; the relay carries nothing; the handle reads the step's
/// entry, which is cut and loses its connection; it reads it again, which opens one in the lost
/// one's place; the relay carries again; it reads once more.
///
/// Expected behavior:
/// - the first read answers `unavailable`, its connection cut;
/// - the second answers `unavailable` within the test's limit, 3.5 s, and not before the
///   timeout;
/// - the third reads the entry at revision 1, on a fresh connection.
#[test]
fn a_connection_opened_again_on_a_server_that_never_answers_is_refused_within_its_timeout() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = through("reopening", &relay).await;
        store.commit(step(0, &["first"])).await.unwrap();
        let first = || By::Entries(vec![Id("first".to_owned())]);

        relay.silence();
        let lost = within(store.read(&home(), first())).await;
        let (reopened, took) = timed(store.read(&home(), first())).await;
        relay.carry();
        let after = within(store.read(&home(), first())).await.unwrap();

        assert_eq!(lost.err(), Some(Error::Unavailable));
        assert_eq!(reopened.map(Result::err), Some(Some(Error::Unavailable)));
        assert!(took >= TIMEOUT);
        assert_eq!((after.head, after.rows.len()), (head(1), 1));
    });
}

/// A call on a server that stops answering is cut within the place's bound on an answer, and the
/// call after it opens a fresh connection.
///
/// Scenario: a store served through a relay, with a bound on an answer of half a second, which
/// holds one step; the relay carries nothing; the handle reads the step's entry; the relay carries
/// again; the handle reads it again.
///
/// Expected behavior:
/// - the first read answers `unavailable` within the test's limit, 3.5 s, and not before
///   the bound;
/// - the second reads the entry at revision 1, on a fresh connection.
#[test]
fn a_call_on_a_server_that_stops_answering_is_cut_within_its_bound() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = through("cut", &relay).await;
        store.commit(step(0, &["first"])).await.unwrap();
        let first = || By::Entries(vec![Id("first".to_owned())]);

        relay.silence();
        let (cut, took) = timed(store.read(&home(), first())).await;
        relay.carry();
        let after = within(store.read(&home(), first())).await.unwrap();

        assert_eq!(cut.map(Result::err), Some(Some(Error::Unavailable)));
        assert!(took >= BOUND);
        assert_eq!((after.head, after.rows.len()), (head(1), 1));
    });
}

/// A commit whose answer never comes is cut, though it landed; made again, under the same id, it
/// is told the head moved, or that its entry is recorded, and the ledger holds it once.
///
/// Scenario: a store served through a relay, with a bound on an answer of half a second, which
/// holds one step; the relay carries a connection's statements, but answers it nothing more once
/// it sends `COMMIT`; the handle commits a second step. The relay carries again; the caller makes
/// the same step again, as a client retries an act under its id; then a step of the same entry
/// after the head it reads, as a retry read again does.
///
/// Expected behavior:
/// - the cut commit answers `unavailable` within the test's limit, 3.5 s, and not before
///   the bound;
/// - the same step is told the head moved to revision 2, where the cut commit landed it;
/// - the step after it is refused, its entry's id recorded;
/// - the ledger holds the entry once, at revision 2.
#[test]
fn a_commit_whose_answer_never_comes_is_cut_and_found_landed_once() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = through("landed", &relay).await;
        store.commit(step(0, &["first"])).await.unwrap();

        relay.mute_at(b"COMMIT\0");
        let (cut, took) = timed(store.commit(step(1, &["second"]))).await;
        relay.carry();
        let again = Box::pin(within(store.commit(step(1, &["second"])))).await;
        let anew = Box::pin(within(store.commit(step(2, &["second"])))).await;
        let second = By::Entries(vec![Id("second".to_owned())]);
        let read = within(store.read(&home(), second)).await.unwrap();

        assert_eq!(cut, Some(Err(Error::Unavailable)));
        assert!(took >= BOUND);
        assert_eq!(again, Ok(Commit::Moved(Moved::Head { now: head(2) })));
        assert_eq!(anew, Err(Error::IdRecorded));
        assert_eq!((read.head, read.rows.len()), (head(2), 1));
    });
}

/// A keep over a value and a step resting on one, each unanswered once it asks for the lock keyed
/// by their fact, are cut within the place's bound on an answer, as any call is: the keep landed,
/// as a cut call may, and the step, whose first answers never came, did not.
///
/// Scenario: a store served through a relay, with a bound on an answer of half a second, which
/// makes the hold `h`, due at 100; the relay answers a connection nothing more once it sends the
/// fact's lock. The handle keeps a heartbeat about `h` over none, then commits a step that ends `h`
/// resting on none; the relay carries again; the handle reads the heartbeat and `h`.
///
/// Expected behavior:
/// - the keep and the step each answer `unavailable` within the test's limit, 3.5 s, and
///   not before the bound;
/// - the heartbeat stands at 20, which the keep's one flight wrote and committed before its
///   answers were lost;
/// - `h` stays live: the step never had its first answers, so its transaction ended uncommitted.
#[test]
fn a_keep_and_a_step_unanswered_at_their_fact_s_lock_are_cut_within_their_bound() {
    runtime().block_on(async {
        let relay = Relay::new().await;
        let (_place, store) = through("fact-lock", &relay).await;
        let ends = ending(&store, None).await;

        relay.mute_at(b"pg_advisory_xact_lock");
        let (kept, kept_took) = timed(kept_over(&store, None)).await;
        let (stepped, stepped_took) = timed(store.commit(ends)).await;
        relay.carry();
        let (heartbeat, rows) = within(found(&store)).await;

        assert_eq!(kept, Some(Err(Error::Unavailable)));
        assert_eq!(stepped, Some(Err(Error::Unavailable)));
        assert!(kept_took >= BOUND && stepped_took >= BOUND);
        assert_eq!(heartbeat, Some(b"t20".to_vec()));
        assert_eq!(rows, vec![b"live".to_vec()]);
    });
}
