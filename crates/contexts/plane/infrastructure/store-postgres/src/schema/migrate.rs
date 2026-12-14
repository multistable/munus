// SPDX-License-Identifier: Apache-2.0
//! `munus migrate`'s store: a schema made or moved forward to the version the store reads, under
//! an advisory lock of the session's ([`Schema::migrate`]), or what that would do, changing
//! nothing ([`Schema::planned`]).
//!
//! The lock is the one session lock the store takes, and only here, on a connection of the
//! migration's own to the address it is given: the direct one, never a pooler's, since a
//! transaction pooler hands a session to another client between statements. Of two migrations
//! at once, the second waits for the first's lock, then finds the store made, and does nothing.
//! It waits at most the place's bound on an answer ([`Connect::answered`]), as `lock_timeout` set
//! for the transaction it takes the lock in, which leaves no setting on the session; past it, it
//! is refused as [`Unopened::Locked`], having changed nothing. A migration that was killed lets its
//! lock go only once the statement it had in flight ends, since the server ends its session only
//! then.
//!
//! A migration, planned or applied, is bounded by the place's timeout up to its rights check, that
//! check included, as a server's start is: a server that hangs before then refuses it as the store
//! unavailable. Past it, it bounds only its wait for another migration's lock: a server that hangs
//! then, at the lock's own statements, or in what it reads and makes after, a plan's reads among
//! them, is waited for as long as it takes, since a change to a large store's tables takes as long
//! as it takes, and a migration is run by hand.
//! The store makes its own tables and nothing else: never a database, a schema, a role or an
//! extension; and it never moves a store back to an older version.

use tokio_postgres::Client;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{ToSql, Type};

use super::forward::{forward, movable};
use super::rights::{Asked, held, serving};
use super::{BEGIN, Schema, made};
use crate::fault::fault;
use crate::flight::Open;
use crate::handle::connect::Connect;
use crate::handle::{Connected, HELD, READ_VERSION, Shared, opening};
use crate::migration::{version, written};
use crate::unopened::{Unopened, opened};

/// Takes the migration's lock for the session: a key of the schema's name, which every migration
/// of that schema on that database waits on.
const LOCK: &str = "SELECT pg_advisory_lock(hashtextextended($1, 0))";

/// Gives the migration's lock back.
const UNLOCK: &str = "SELECT pg_advisory_unlock(hashtextextended($1, 0))";

/// Bounds a wait on a lock, in milliseconds, for the transaction alone.
const BOUND: &str = "SELECT set_config('lock_timeout', $1, true)";

/// The longest `lock_timeout` takes, in milliseconds: what an `int` holds.
const LONGEST: u128 = 2_147_483_647;

/// What a migration does, or would do, to a schema.
///
/// # Examples
///
/// ```
/// use munus_store_postgres::Migration;
///
/// assert_eq!(Migration::Made { to: 6 }.reached(), 6);
/// assert_eq!(Migration::Current { at: 6 }.held(), Some(6));
/// assert_eq!(Migration::Made { to: 6 }.held(), None);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Migration {
    /// The schema held nothing: the store's tables are made there, at the version `to`.
    Made {
        /// The version the store is made at, the one it reads.
        to: i64,
    },
    /// The schema held a store at the version `from`, moved forward to `to`.
    Moved {
        /// The version it held.
        from: i64,
        /// The version it is moved to, the one the store reads.
        to: i64,
    },
    /// The schema holds a store at the version the store reads: nothing is done.
    Current {
        /// That version.
        at: i64,
    },
}

impl Migration {
    /// Returns the version the schema held before, where it held a store.
    #[must_use]
    pub const fn held(self) -> Option<i64> {
        match self {
            Self::Made { .. } => None,
            Self::Moved { from, .. } => Some(from),
            Self::Current { at } => Some(at),
        }
    }

    /// Returns the version the schema holds after it.
    #[must_use]
    pub const fn reached(self) -> i64 {
        match self {
            Self::Made { to } | Self::Moved { to, .. } => to,
            Self::Current { at } => at,
        }
    }
}

/// What a schema holds, as a migration finds it.
enum Found {
    /// Nothing, or the store's table `version` with no version in it.
    Empty,
    /// A store at a version.
    At(i64),
}

impl Schema {
    /// Makes the store in the schema `schema` of the database `to` names where it holds
    /// nothing, or moves a store at an older version the store moves forward, or does nothing where
    /// it is at the store's version; and says which. It runs under an advisory lock of the
    /// session's, on a connection of its own to `to`'s address, which must be the database's
    /// own and not a pooler's.
    ///
    /// # Errors
    ///
    /// [`Unopened::Missing`] where the database holds no such schema, which the store never
    /// makes; [`Unopened::Holds`] where the schema holds what is not the store's;
    /// [`Unopened::Version`] where it holds a store at a version this store cannot move forward,
    /// a newer one among them, which it never moves back; [`Unopened::Rights`] where the user
    /// lacks a right the migration needs; [`Unopened::Locked`] where another migration held the
    /// lock past the place's bound on an answer; and as [`Schema::served`] for the server, its TLS
    /// and its settings.
    pub async fn migrate(to: &Connect, schema: &str) -> Result<Migration, Unopened> {
        let (shared, client) = checked(to, schema).await?;
        let key = key(schema);
        let named: [(&(dyn ToSql + Sync), Type); 1] = [(&key, Type::TEXT)];
        locked(&client, &shared, &named).await?;
        let migrated = migrated(&client, &shared).await;
        // The lock ends with the session where the unlock is lost; the connection ends here.
        drop(client.query_typed(UNLOCK, &named).await);
        migrated
    }

    /// Returns what [`Schema::migrate`] would do to the schema `schema` of the database `to`
    /// names, changing nothing and taking no lock.
    ///
    /// # Errors
    ///
    /// As [`Schema::migrate`] would refuse.
    pub async fn planned(to: &Connect, schema: &str) -> Result<Migration, Unopened> {
        let (shared, client) = checked(to, schema).await?;
        let found = found(&client, &shared).await?;
        planned(&client, &shared, found).await
    }
}

/// Returns what a migration's place shares, for the schema `schema` of the database `to` names,
/// and its connection, once the user's rights are read within the opening's timeout, which is
/// then taken off.
///
/// # Errors
///
/// As [`Schema::served`] for the server, its TLS, its settings and the user's rights.
async fn checked(to: &Connect, schema: &str) -> Result<(Shared, Connected), Unopened> {
    let shared = super::shared(to, schema)?;
    let client = opening(&shared).await?;
    serving(&client, &shared).await?;
    client.disarm();
    Ok((shared, client))
}

/// Returns the lock's key for the schema `schema`.
fn key(schema: &str) -> String {
    format!("munus migrate {schema}")
}

/// Takes the migration's lock, a key of `named`, for the session, waiting for it at most the
/// place's bound on an answer, in a transaction of its own: the bound ends with the transaction,
/// and the lock outlives it, as a session's lock does.
///
/// # Errors
///
/// [`Unopened::Locked`] where another session held it past the bound, and [`Unopened::Store`]
/// where a statement failed otherwise.
async fn locked(
    client: &Client,
    shared: &Shared,
    named: &[(&(dyn ToSql + Sync), Type)],
) -> Result<(), Unopened> {
    let bound = shared.answered.as_millis().clamp(1, LONGEST).to_string();
    let mut open = Open::on(client);
    let taken = async {
        client.batch_execute(BEGIN).await?;
        client.query_typed(BOUND, &[(&bound, Type::TEXT)]).await?;
        client.query_typed(LOCK, named).await?;
        client.batch_execute("COMMIT").await
    };
    match taken.await {
        Ok(()) => {
            open.ended();
            Ok(())
        }
        Err(failure) if failure.code() == Some(&SqlState::LOCK_NOT_AVAILABLE) => {
            Err(Unopened::Locked {
                schema: shared.name.clone(),
                waited: shared.answered,
            })
        }
        Err(failure) => Err(Unopened::Store(fault(failure))),
    }
}

/// Does what the schema needs, under the lock: what [`planned`] says, made.
async fn migrated(client: &Client, shared: &Shared) -> Result<Migration, Unopened> {
    let found = found(client, shared).await?;
    let migration = planned(client, shared, found).await?;
    match migration {
        Migration::Made { .. } => made(client, shared).await?,
        Migration::Moved { .. } => forward(shared).await?,
        Migration::Current { .. } => {}
    }
    Ok(migration)
}

/// Returns what a migration does to a schema that holds `found`, once the user's rights for it
/// are found held.
async fn planned(client: &Client, shared: &Shared, found: Found) -> Result<Migration, Unopened> {
    let reads = version();
    let (migration, asked) = match found {
        Found::Empty => (Migration::Made { to: reads }, Asked::Making),
        Found::At(holds) if holds == reads => (Migration::Current { at: holds }, Asked::Serving),
        Found::At(holds) if movable(holds) => (
            Migration::Moved {
                from: holds,
                to: reads,
            },
            Asked::Making,
        ),
        Found::At(holds) => return Err(Unopened::Version { holds, reads }),
    };
    held(client, shared, asked).await?;
    Ok(migration)
}

/// Returns what the schema holds: a store at its version, or nothing.
///
/// # Errors
///
/// [`Unopened::Missing`] where the database holds no such schema; [`Unopened::Holds`] where the
/// schema holds what is not the store's.
async fn found(client: &Client, shared: &Shared) -> Result<Found, Unopened> {
    let read = client
        .query_typed_opt(&written(READ_VERSION, &shared.quoted), &[])
        .await;
    match read {
        Ok(Some(row)) => return Ok(Found::At(opened(&row, 0)?)),
        Ok(None) => {}
        Err(failure) if failure.code() == Some(&SqlState::UNDEFINED_TABLE) => {}
        Err(failure) => return Err(Unopened::Store(fault(failure))),
    }
    let named: [(&(dyn ToSql + Sync), Type); 1] = [(&shared.name, Type::TEXT)];
    let held = client
        .query_typed_one(HELD, &named)
        .await
        .map_err(|failure| Unopened::Store(fault(failure)))?;
    let (exists, holds): (bool, Option<String>) = (opened(&held, 0)?, opened(&held, 1)?);
    if !exists {
        return Err(Unopened::Missing {
            schema: shared.name.clone(),
        });
    }
    match holds {
        Some(found) => Err(Unopened::Holds {
            schema: shared.name.clone(),
            found,
        }),
        None => Ok(Found::Empty),
    }
}
