// SPDX-License-Identifier: Apache-2.0
//! The place: a schema of a database the store is given, the opening of a store in it, and the
//! handles opened on it, each through a connection `handle` opens.
//!
//! [`Schema::new`] makes the store in a schema that holds nothing but, at most, the store's own
//! table `version`. It makes that table where it is not there, by a statement of its own; where
//! another opening makes it at the same moment, the second's `CREATE TABLE IF NOT EXISTS` answers a
//! unique violation (23505) once the first's commits, and is made again, once. Then, in one
//! transaction, it takes `ACCESS EXCLUSIVE` on the table, reads it, and applies every migration and
//! writes the version only where it holds none, so that of two openings at once the second waits
//! on the lock and then finds the store made. It makes no schema, database, role or extension.
//! [`Schema::at`] opens a store made before, at the version the store reads. [`Schema::served`]
//! opens one only at that version, moving nothing, once the user the address names holds every
//! right serving needs; [`Schema::migrate`] makes or moves it forward under a lock of the
//! session's, and [`Schema::planned`] says what that would do (`migrate`).
//!
//! Every connection, the opening's and each handle's, reads back the settings a commit's
//! durability rests on before it is used (`unopened`), and a handle's reads the schema's version
//! too. Each connection's task runs on the Tokio runtime the place was opened in. A connection
//! takes no setting of its own and prepares no statement, so a transaction pooler may stand
//! between the store and the server.

use std::num::NonZeroUsize;
use std::sync::Arc;

use store::Error;
use tokio::runtime::Handle;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Row};

use crate::Postgres;
use crate::fault::fault;
use crate::flight::{Open, Sent, all};
use crate::handle::connect::Connect;
use crate::handle::{HELD, READ_VERSION, Reached, Shared, connection, opening};
use crate::migration::{MIGRATIONS, VERSION, quoted, version, written};
use crate::unopened::{Unopened, opened};

mod forward;
mod migrate;
mod rights;
mod within;

pub use migrate::Migration;

/// The opening of the migration's transaction: fixed text, no value in it.
const BEGIN: &str = "BEGIN ISOLATION LEVEL READ COMMITTED";

/// Takes the table `version` for the migration's transaction alone.
const LOCK: &str = "LOCK TABLE {s}.version IN ACCESS EXCLUSIVE MODE";

/// Writes the version the migrations reached.
const WRITE_VERSION: &str = "INSERT INTO {s}.version (one, version) VALUES (1, $1)";

/// How many times the table `version` is made where another opening made it at the same
/// moment.
const ATTEMPTS: u32 = 2;

/// Holds a store kept in a schema of a database, which handles are opened on.
///
/// # Examples
///
/// ```no_run
/// use munus_store_postgres::Schema;
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let url = "postgresql://munus@127.0.0.1:5432/munus";
/// let made = Schema::new(url, "ledger").await?;
/// let store = made.open().await?;
/// let again = Schema::at(url, "ledger").await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Schema {
    /// What the place shares with its handles.
    shared: Arc<Shared>,
    /// How many connections a pooled handle holds.
    pooled: NonZeroUsize,
}

impl Schema {
    /// Returns a new store in the schema `schema` of the database `url` names, which holds
    /// nothing: it makes the store's tables there.
    ///
    /// # Errors
    ///
    /// [`Unopened::Runtime`] outside a Tokio runtime; [`Unopened::Store`] when the server is not
    /// reached or a statement fails, `url` included where it names no database; a setting's own
    /// member when one is not what the store needs; [`Unopened::Missing`] when the database holds
    /// no such schema; [`Unopened::Holds`] when the schema holds anything, a store among them.
    pub async fn new(url: &str, schema: &str) -> Result<Self, Unopened> {
        let shared = shared(&Connect::new(url), schema)?;
        let client = opening(&shared).await?;
        let held = client
            .query_typed_one(HELD, &[(&schema, Type::TEXT)])
            .await
            .map_err(|failure| Unopened::Store(fault(failure)))?;
        client.disarm();
        let (exists, found): (bool, Option<String>) = (opened(&held, 0)?, opened(&held, 1)?);
        if !exists {
            return Err(Unopened::Missing {
                schema: schema.to_owned(),
            });
        }
        if let Some(found) = found {
            return Err(Unopened::Holds {
                schema: schema.to_owned(),
                found,
            });
        }
        made(&client, &shared).await?;
        Ok(Self {
            shared: Arc::new(shared),
            pooled: NonZeroUsize::MIN,
        })
    }

    /// Returns a store made before in the schema `schema` of the database `url` names, which
    /// handles of other processes may hold at once: a store at an older version the store moves is
    /// moved forward first, on the migration's path (`forward`).
    ///
    /// # Errors
    ///
    /// [`Unopened::Runtime`] outside a Tokio runtime; [`Unopened::Store`] when the server is not
    /// reached or a statement fails; a setting's own member when one is not what the store needs;
    /// [`Unopened::Missing`] when the database holds no such schema; [`Unopened::Unmade`] when the
    /// schema holds no store; [`Unopened::Version`] when it holds one at another version.
    pub async fn at(url: &str, schema: &str) -> Result<Self, Unopened> {
        let shared = shared(&Connect::new(url), schema)?;
        match connection(&shared).await {
            Err(Unopened::Version { holds, .. }) if forward::movable(holds) => {
                forward::forward(&shared).await?;
                drop(connection(&shared).await?);
            }
            opened => drop(opened?),
        }
        Ok(Self {
            shared: Arc::new(shared),
            pooled: NonZeroUsize::MIN,
        })
    }

    /// Returns a store made before in the schema `schema` of the database `to` names, at the
    /// version the store reads and no other, moving nothing: what a server opens, once `munus
    /// migrate` made or moved the store; and only where the user the address names holds `USAGE`
    /// on the schema and `SELECT`, `INSERT`, `UPDATE` and `DELETE` on each table there.
    ///
    /// # Errors
    ///
    /// As [`Schema::at`], but a store at the version before the store's is refused as
    /// [`Unopened::Version`], not moved; [`Unopened::Password`] where the password's file gives
    /// none; [`Unopened::Rights`] where the user lacks a right serving needs.
    pub async fn served(to: &Connect, schema: &str) -> Result<Self, Unopened> {
        Self::serving(to, schema, Reached::Pooled).await
    }

    /// Returns a store opened as [`Schema::served`] opens it, at the database's own address, which
    /// `to` names where no transaction pooler stands, so that a setting of a connection's session
    /// stays with it: each of its connections, one opened again in a lost one's place among them,
    /// waits for a lock as a commit does, for each of its statements, inside a transaction or not.
    /// What `munus restore` opens, through `store.migrate_url`.
    ///
    /// # Errors
    ///
    /// As [`Schema::served`].
    pub async fn direct(to: &Connect, schema: &str) -> Result<Self, Unopened> {
        Self::serving(to, schema, Reached::Direct).await
    }

    /// Returns a store opened as [`Schema::served`] says, reaching the database as `reached` says,
    /// each connection's session waiting for a lock as a commit does where it is direct
    /// ([`Schema::direct`]).
    async fn serving(to: &Connect, schema: &str, reached: Reached) -> Result<Self, Unopened> {
        let shared = Shared {
            reached,
            ..shared(to, schema)?
        };
        // The rights are read within the opening's timeout, as its settings are.
        let checking = opening(&shared).await?;
        rights::serving(&checking, &shared).await?;
        drop(checking);
        drop(connection(&shared).await?);
        Ok(Self {
            shared: Arc::new(shared),
            pooled: to.pooled(),
        })
    }

    /// Returns a handle on the store, a connection of its own, its settings and the schema's
    /// version read back.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the server is not reached or a setting is not what the store
    /// needs; [`Error::Unreadable`] when the schema holds no store, or one at another version.
    pub async fn open(&self) -> Result<Postgres, Error> {
        let client = connection(&self.shared).await?;
        Ok(Postgres::on(Arc::clone(&self.shared), vec![client]))
    }

    /// Returns a handle on the store that holds as many connections as its [`Connect`] pools,
    /// each opened, its settings and the schema's version read back; a call takes whichever is
    /// free.
    ///
    /// # Errors
    ///
    /// As [`Schema::open`], for the first connection not opened.
    pub async fn pooled(&self) -> Result<Postgres, Error> {
        let mut clients = Vec::with_capacity(self.pooled.get());
        for _ in 0..self.pooled.get() {
            clients.push(connection(&self.shared).await?);
        }
        Ok(Postgres::on(Arc::clone(&self.shared), clients))
    }

    /// Returns a handle on a store made before, as [`Schema::at`] and then [`Schema::open`] give
    /// one, through the one connection that opens it: the opening of a child of the kill harness,
    /// which starts again at every kill.
    #[cfg(test)]
    pub(crate) async fn opened(url: &str, schema: &str) -> Result<Postgres, Unopened> {
        let shared = Arc::new(shared(&Connect::new(url), schema)?);
        let client = connection(&shared).await?;
        Ok(Postgres::on(shared, vec![client]))
    }
}

/// Returns what a place shares, for the database `connect` names and the schema given, on the
/// runtime the caller runs on.
fn shared(connect: &Connect, schema: &str) -> Result<Shared, Unopened> {
    let runtime = Handle::try_current().map_err(|_| Unopened::Runtime)?;
    let (config, transport) = crate::handle::tls::read(&connect.url)?;
    Ok(Shared {
        config,
        transport,
        password: connect.password.clone(),
        timeout: connect.timeout,
        answered: connect.answered,
        reached: Reached::Pooled,
        name: schema.to_owned(),
        quoted: quoted(schema),
        runtime,
    })
}

/// Makes the store's tables in a schema that holds nothing but the table `version`: makes that
/// table where it is not there, once more where another opening made it at the same moment, then
/// migrates under its lock.
async fn made(client: &Client, shared: &Shared) -> Result<(), Unopened> {
    let table = written(VERSION, &shared.quoted);
    let mut attempt = 1;
    loop {
        match client.execute_typed(&table, &[]).await {
            Ok(_) => break,
            Err(failure)
                if attempt < ATTEMPTS && failure.code() == Some(&SqlState::UNIQUE_VIOLATION) =>
            {
                attempt += 1;
            }
            Err(failure) => return Err(Unopened::Store(fault(failure))),
        }
    }
    migrated(client, shared).await
}

/// Makes the store's tables in one transaction of two flights: the table `version` locked and
/// read; then, where it holds no version, every migration and the version, and `COMMIT`. Of two
/// openings at once, the second waits on the lock, and then finds the store made.
async fn migrated(client: &Client, shared: &Shared) -> Result<(), Unopened> {
    let refused = |failure| Unopened::Store(fault(failure));
    let mut open = Open::on(client);
    let lock = written(LOCK, &shared.quoted);
    let read = written(READ_VERSION, &shared.quoted);
    let begun: Vec<Sent<'_, Result<Vec<Row>, tokio_postgres::Error>>> = vec![
        Box::pin(async { client.batch_execute(BEGIN).await.map(|()| Vec::new()) }),
        Box::pin(client.query_typed(&lock, &[])),
        Box::pin(client.query_typed(&read, &[])),
    ];
    let mut answers: Vec<Vec<Row>> = all(begun)
        .await
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(refused)?;
    let versions = answers.pop().unwrap_or_default();
    if let Some(row) = versions.first() {
        let holds: i64 = opened(row, 0)?;
        client.batch_execute("ROLLBACK").await.map_err(refused)?;
        open.ended();
        return Err(Unopened::Holds {
            schema: shared.name.clone(),
            found: format!("a store at version {holds}"),
        });
    }
    let statements: Vec<String> = MIGRATIONS
        .iter()
        .flat_map(|migration| migration.iter())
        .map(|statement| written(statement, &shared.quoted))
        .collect();
    let at = version();
    let versioned = written(WRITE_VERSION, &shared.quoted);
    let reached: [(&(dyn ToSql + Sync), Type); 1] = [(&at, Type::INT8)];
    let mut flight: Vec<Sent<'_, Result<u64, tokio_postgres::Error>>> = statements
        .iter()
        .map(|statement| -> Sent<'_, _> { Box::pin(client.execute_typed(statement, &[])) })
        .collect();
    flight.push(Box::pin(client.execute_typed(&versioned, &reached)));
    flight.push(Box::pin(async {
        client.batch_execute("COMMIT").await.map(|()| 0)
    }));
    let answers = all(flight).await;
    open.ended();
    answers
        .into_iter()
        .find_map(Result::err)
        .map_or(Ok(()), |failure| Err(refused(failure)))
}
