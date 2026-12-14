// SPDX-License-Identifier: Apache-2.0
//! What the tests hand the suite and use themselves: the database `MUNUS_TEST_POSTGRES_URL` names,
//! a schema of its own for each place, work run at once as a task of the runtime, and a
//! connection of the tests' own beside the store's, which reads and writes the store's tables as
//! no call of the port can.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use munus_store_postgres::{Postgres, Schema};
use store::Error;
use store_suite::Factory;
use tokio::runtime::Runtime;
use tokio::sync::OnceCell;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, NoTls};

use crate::tls::Fixture;

/// The variable that names the database the tests make their schemas in.
pub const VARIABLE: &str = "MUNUS_TEST_POSTGRES_URL";

/// The variable that, set to anything but empty, opens every place of the suite over TLS
/// ([`Schemas::named`]): the whole suite over TLS, on demand. CI leaves it unset, since TLS
/// doubles the time of the clauses that race connections, past what a test may take there; the
/// TLS tests run a step's clauses over TLS in every run ([`Schemas::over_tls`]).
pub const TLS: &str = "MUNUS_TEST_POSTGRES_TLS";

/// How many looks a clause gives work beside it, thirty times the most a writer waited on a
/// loaded machine.
pub const PATIENCE: u64 = 1_000_000_000;

/// Returns the address of the database the tests make their schemas in, or fails the test in
/// words that say what to set or install.
pub fn url() -> String {
    std::env::var(VARIABLE).unwrap_or_else(|_| {
        panic!(
            "the store's tests found no Postgres: `{VARIABLE}` is unset. Set it to the address of \
             a database the tests may make schemas in, or install Docker and run `cargo xtask \
             verify`, which starts one"
        )
    })
}

/// Returns a runtime of one thread, with its input and its time, for one test: the store runs on
/// whatever runtime opens it, and the suite's work beside a writer runs as tasks of it, which the
/// server serves at once.
pub fn runtime() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns the tests' own connection to the database, its task on the runtime the caller runs on.
pub async fn connected() -> Client {
    let (client, connection) = tokio_postgres::connect(&url(), NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

/// Returns a schema's name as an identifier in a statement's text.
pub fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Makes a schema that holds nothing under the name given, dropping one a run before left.
pub async fn emptied(client: &Client, name: &str) {
    let schema = quoted(name);
    client
        .query_typed(&format!("DROP SCHEMA IF EXISTS {schema} CASCADE"), &[])
        .await
        .unwrap();
    client
        .query_typed(&format!("CREATE SCHEMA {schema}"), &[])
        .await
        .unwrap();
}

/// Returns a name for a schema of the tests: the test's word, the process and a count, so that
/// tests at once never meet.
pub fn named(word: &str, count: u64) -> String {
    format!("munus_{word}_{}_{count}", std::process::id())
}

/// Returns a new store in a schema of its own under the test's word, and a handle on it.
pub async fn opened(word: &str) -> (Schema, Postgres) {
    let name = named(word, 0);
    emptied(&connected().await, &name).await;
    let place = Schema::new(&url(), &name).await.unwrap();
    let store = place.open().await.unwrap();
    (place, store)
}

/// The tables the seventh migration makes, which a store made at an older version lacks.
const SEVENTH: [&str; 6] = [
    "served",
    "worked",
    "begun",
    "counted",
    "turn",
    "turn_fetched",
];

/// Sets the store in the schema `name` back to the version `version`, 5 or 6, as a release that
/// made it at that version left it, through the tests' own connection: the tables of the later
/// migrations dropped, and the version written. The sixth migration made no table.
pub async fn behind(client: &Client, name: &str, version: i64) {
    let schema = quoted(name);
    for table in SEVENTH {
        let dropped = format!("DROP TABLE {schema}.{table}");
        client.query_typed(&dropped, &[]).await.unwrap();
    }
    let set = format!("UPDATE {schema}.version SET version = $1");
    client
        .query_typed(&set, &[(&version, Type::INT8)])
        .await
        .unwrap();
}

/// How many times a test reads whether connections wait on a lock before it stops waiting.
const LOOKS: u32 = 20_000;

/// Waits until `count` connections wait on a lock where their last statement names the schema
/// `name`, or where one that holds what they wait on has a last statement that names it, as a lock
/// keyed by a fact of the schema's is waited on by a statement that names no table; it reads the
/// server's own view of them again and again, and says whether they came to. It reads on a
/// connection of its own, outside any transaction, since the server keeps one view of its
/// connections for the whole of a transaction.
pub async fn waiting(name: &str, count: i64) -> bool {
    let client = connected().await;
    for _ in 0..LOOKS {
        let row = client
            .query_typed_one(
                "SELECT count(*) FROM pg_catalog.pg_stat_activity AS waiter
                 WHERE waiter.wait_event_type = 'Lock' AND (strpos(waiter.query, $1) > 0
                     OR EXISTS (SELECT 1 FROM pg_catalog.pg_stat_activity AS holder
                         WHERE holder.pid = ANY (pg_catalog.pg_blocking_pids(waiter.pid))
                             AND strpos(holder.query, $1) > 0))",
                &[(&name, Type::TEXT)],
            )
            .await
            .unwrap();
        if row.get::<_, i64>(0) >= count {
            return true;
        }
        tokio::task::yield_now().await;
    }
    false
}

/// A factory of places, each a schema of the database named by the factory's word and a count:
/// a new one, or one a place before gave back, its tables emptied and its era and clock set back,
/// so that a place taken after another was given back does not pay for a schema's making. Its
/// places are opened without TLS, or over TLS through the tests' own server whose certificate the
/// fixture's CA signed (`tls::Fixture::verified`).
pub struct Schemas {
    /// The word that opens each schema's name, one for each test.
    word: String,
    /// How many places it made.
    made: AtomicU64,
    /// The schemas whose places were dropped, which the next places take again.
    returned: Arc<Mutex<Vec<String>>>,
    /// The tests' own connection, made at the first place, which makes and empties the schemas.
    admin: OnceCell<Client>,
    /// Whether its places are opened over TLS.
    over: Over,
    /// The TLS that each place is opened over, where it is, made at the first place.
    tls: std::sync::OnceLock<Fixture>,
}

/// What a factory's places are opened over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    /// No TLS: the address that [`VARIABLE`] names.
    Plain,
    /// TLS, as `verify-full`, through a server of the tests' own.
    Tls,
}

impl Schemas {
    /// Returns a factory whose schemas' names open with `word`, its places opened over TLS where
    /// [`TLS`] is set to anything but empty, and without it otherwise.
    pub fn named(word: String) -> Self {
        let over = match std::env::var_os(TLS) {
            Some(set) if !set.is_empty() => Over::Tls,
            Some(_) | None => Over::Plain,
        };
        Self::over(word, over)
    }

    /// Returns a factory whose schemas' names open with `word`, its places opened over TLS.
    pub fn over_tls(word: String) -> Self {
        Self::over(word, Over::Tls)
    }

    /// Returns a factory whose schemas' names open with `word`, its places opened over `over`.
    fn over(word: String, over: Over) -> Self {
        Self {
            word,
            made: AtomicU64::new(0),
            returned: Arc::default(),
            admin: OnceCell::new(),
            over,
            tls: std::sync::OnceLock::new(),
        }
    }
}

/// Holds a place of the factory: a store in a schema, given back to the factory when dropped.
pub struct Pooled {
    /// The place.
    schema: Schema,
    /// The schema's name.
    name: String,
    /// Where the schema is given back to.
    returned: Arc<Mutex<Vec<String>>>,
}

impl Drop for Pooled {
    fn drop(&mut self) {
        let mut returned = self.returned.lock().unwrap_or_else(PoisonError::into_inner);
        returned.push(std::mem::take(&mut self.name));
    }
}

/// Empties a store's schema as no store was ever made there but the tables: every table but its
/// version emptied, the era at 0 and the latest time at 0.
async fn truncated(client: &Client, name: &str) {
    let tables = client
        .query_typed(
            "SELECT tablename::text FROM pg_catalog.pg_tables WHERE schemaname = $1 \
             AND tablename NOT IN ('version', 'era', 'clock')",
            &[(&name, Type::TEXT)],
        )
        .await
        .unwrap();
    let schema = quoted(name);
    let listed: Vec<String> = tables
        .iter()
        .map(|row| format!("{schema}.{}", quoted(row.get::<_, &str>(0))))
        .collect();
    client
        .query_typed(&format!("TRUNCATE {}", listed.join(", ")), &[])
        .await
        .unwrap();
    for reset in [
        "UPDATE {s}.era SET era = 0",
        "UPDATE {s}.clock SET latest = 0",
    ] {
        client
            .query_typed(&reset.replace("{s}", &schema), &[])
            .await
            .unwrap();
    }
}

impl Factory for Schemas {
    type Place = Pooled;
    type Opened = Postgres;

    fn place(&self) -> impl Future<Output = Result<Self::Place, Error>> + Send {
        let again = self
            .returned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        let name = again
            .clone()
            .unwrap_or_else(|| named(&self.word, self.made.fetch_add(1, Ordering::SeqCst)));
        let returned = Arc::clone(&self.returned);
        let address = match self.over {
            Over::Plain => url(),
            Over::Tls => self.tls.get_or_init(Fixture::new).verified(),
        };
        async move {
            let client = self.admin.get_or_init(connected).await;
            let schema = if again.is_some() {
                truncated(client, &name).await;
                Schema::at(&address, &name).await
            } else {
                emptied(client, &name).await;
                Schema::new(&address, &name).await
            };
            Ok(Pooled {
                schema: schema.map_err(Error::from)?,
                name,
                returned,
            })
        }
    }

    fn open(
        &self,
        place: &Self::Place,
    ) -> impl Future<Output = Result<Self::Opened, Error>> + Send {
        place.schema.open()
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        let task = tokio::spawn(work);
        async move { task.await.unwrap() }
    }

    fn patience(&self) -> u64 {
        PATIENCE
    }
}
