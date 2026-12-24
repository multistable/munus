// SPDX-License-Identifier: Apache-2.0
//! A store on Postgres, as a start serves it and `munus migrate` migrates it: how to connect, from
//! the settings the start names; the place opened at the store's version alone, with a pooled
//! handle for the machine and a handle for the courier's loop; a migration, or its plan, through
//! the address for migrations; the operator's calls, a backup through `store.url` and a restore
//! through the address for migrations, each waiting for its answers as long as its command may
//! take ([`operated`]); and what the store refused, as the program's refusals say it:
//! `store_untrusted` for its TLS, `schema_unmigrated` for a schema `munus migrate` has not made or
//! moved, `unavailable` for a migration that waited past its bound on another's lock, which the
//! same migration made again may pass, and `database_refused` for the rest.
//!
//! The password is read where the start says it is given: its file, at each new connection, by
//! the store; or the environment's `MUNUS_STORE_PASSWORD`, once, here. No refusal says it.

use std::num::NonZeroUsize;
use std::path::Path;
use std::time::Duration;

use cli::serve::{Asked, Migrated, Moved, OPERATED, PASSWORD, Password as Given, Postgres};
use cli::{Ahead, AheadOf, Database, Error, Unstarted};
use kernel::shape::ledger::{Revision, Space};
use store::{Anchor, Ledger};
use store_postgres::{Connect, Migration, Password, Postgres as Handle, Schema, Unopened};

/// Returns how to connect to the database at `url`, as `postgres` says: its password, how many
/// connections a pooled handle holds, and how long one is waited for.
///
/// # Errors
///
/// [`Error::Database`] where the password is given in the environment, and `MUNUS_STORE_PASSWORD`
/// is not set there, or holds no text.
fn connect(postgres: &Postgres, url: &str) -> Result<Connect, Error> {
    let pooled = usize::try_from(postgres.pool)
        .ok()
        .and_then(NonZeroUsize::new)
        .unwrap_or(NonZeroUsize::MIN);
    let connect = Connect::new(url)
        .connections(pooled)
        .timeout(Duration::from_secs(postgres.timeout));
    Ok(match &postgres.password {
        Some(Given::File(file)) => connect.password(Password::File(file.clone())),
        Some(Given::Environment) => {
            let value = (std::env::var(PASSWORD).ok())
                .filter(|value| !value.is_empty())
                .ok_or_else(|| {
                    Error::Database(Database::Refused(format!(
                        "the settings give the password in `{PASSWORD}`, which holds none"
                    )))
                })?;
            connect.password(Password::Value(value))
        }
        None => connect,
    })
}

/// Returns the store on Postgres that `postgres` names, opened at the store's version alone once
/// the user holds every right serving needs, and two handles on it: a pooled one for the
/// machine's calls and one for the courier's loop.
///
/// # Errors
///
/// [`Error::Database`] where the store refused, as [`refused`] says it; [`Error::Unstarted`] with
/// [`Unstarted::Unrun`] outside a runtime, a fault of the program.
pub async fn served(postgres: &Postgres) -> Result<(Schema, Handle, Handle), Error> {
    let to = serving(postgres)?;
    let place = (Schema::served(&to, &postgres.schema).await)
        .map_err(|unopened| refused(&unopened, By::Server))?;
    let unopened = |error: store::Error| {
        Error::Database(Database::Refused(format!(
            "a connection to the store was not opened: {error}"
        )))
    };
    let store = place.pooled().await.map_err(unopened)?;
    let courier = place.open().await.map_err(unopened)?;
    Ok((place, store, courier))
}

/// Returns how a start connects to the store on Postgres that `postgres` names: through
/// `store.url`, each call's answer waited for as long as the store waits by default, thirty
/// seconds, past the ten a commit waits on a lock.
///
/// # Errors
///
/// As [`connect`] fails.
fn serving(postgres: &Postgres) -> Result<Connect, Error> {
    connect(postgres, &postgres.url)
}

/// Returns how long a call of the operator's waits for its answer: as long as the command that
/// makes it may take, `backup`'s or `restore`'s limit ([`OPERATED`]), which so ends it first: a
/// backup's read of the whole store, a restore's plan, which reads it so too, and its apply's one
/// transaction. A wait on another's lock is not held to it, but to the store's own ten seconds.
fn operated() -> Duration {
    Duration::from_secs(u64::from(OPERATED.get()))
}

/// Returns how a backup connects to the store on Postgres that `postgres` names: through
/// `store.url`, since it only reads, each call's answer waited for as long as [`operated`] says.
///
/// # Errors
///
/// As [`connect`] fails.
fn backing(postgres: &Postgres) -> Result<Connect, Error> {
    Ok(connect(postgres, &postgres.url)?.answered(operated()))
}

/// Returns how a restore connects to the store on Postgres that `postgres` names: through its
/// address for migrations, which names the tables' owner and is the database's own, each call's
/// answer waited for as long as [`operated`] says.
///
/// # Errors
///
/// As [`connect`] fails.
fn putting_back(postgres: &Postgres) -> Result<Connect, Error> {
    Ok(connect(postgres, &postgres.migrate_url)?.answered(operated()))
}

/// Returns a handle on `place`, a store on Postgres opened for one of the operator's calls at the
/// store's version alone, or its refusal as a start's opening is refused (`schema_unmigrated` for
/// a schema `munus migrate` has not made or moved).
async fn operating(place: Result<Schema, Unopened>) -> Result<Handle, Error> {
    let place = place.map_err(|unopened| refused(&unopened, By::Server))?;
    place.open().await.map_err(|error| {
        Error::Database(Database::Refused(format!(
            "a connection to the store was not opened: {error}"
        )))
    })
}

/// Returns the store on Postgres that `postgres` names, for a backup ([`backing`]).
///
/// # Errors
///
/// As [`served`] fails.
pub async fn backed(postgres: &Postgres) -> Result<Handle, Error> {
    operating(Schema::served(&backing(postgres)?, &postgres.schema).await).await
}

/// Returns the store on Postgres that `postgres` names, for a restore ([`putting_back`]): opened
/// at the database's own address, so that each of its statements waits for a lock as a commit
/// does, whether a transaction holds it or not.
///
/// # Errors
///
/// As [`served`] fails.
pub async fn restoring(postgres: &Postgres) -> Result<Handle, Error> {
    operating(Schema::direct(&putting_back(postgres)?, &postgres.schema).await).await
}

/// Returns whether the store `store` has served the space `space`: whether its ledger holds an
/// entry of it.
///
/// # Errors
///
/// [`Error::Database`] with [`Database::Refused`] where the store's ledger cannot be read.
pub async fn entered(store: &Handle, space: &Space) -> Result<bool, Error> {
    let read = (store.read(space, store::By::Facts(Vec::new())).await).map_err(|error| {
        Error::Database(Database::Refused(format!(
            "the store's ledger could not be read: {error}"
        )))
    })?;
    Ok(read.head.revision != Revision(0))
}

/// Returns the error of a start whose anchor, in the data directory `data`, holds nothing of the
/// space `space`, which its store has served: such an anchor, as one made again over a lost volume
/// is, cannot say which revisions the store has issued, and the start never serves from it.
#[must_use]
pub fn unanchored(space: &Space, data: &Path) -> Error {
    Error::Database(Database::Unanchored {
        space: space.0.0.clone(),
        data: data.display().to_string(),
    })
}

/// Holds that the anchor `anchor`, in the data directory `data`, holds the space `space`, which
/// its store has served.
///
/// # Errors
///
/// [`unanchored`]'s error where it holds nothing of the space; [`Unstarted::Unopened`] where it
/// cannot be read.
pub async fn anchored<A: Anchor>(anchor: &A, space: &Space, data: &Path) -> Result<(), Error> {
    let held = (anchor.read().await).map_err(|_| Error::Unstarted(Unstarted::Unopened))?;
    if held.generations.contains_key(space) {
        Ok(())
    } else {
        Err(unanchored(space, data))
    }
}

/// Makes or moves forward the store on Postgres that `postgres` names, through its address for
/// migrations, under the store's lock, where `asked` applies it; or says what that would do.
///
/// # Errors
///
/// [`Error::Database`] where the store refused, as [`refused`] says it; [`Error::Unstarted`] with
/// [`Unstarted::Unrun`] where no runtime could be started, a fault of the program.
pub fn migrated(postgres: &Postgres, asked: Asked) -> Result<Migrated, Error> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    let to = connect(postgres, &postgres.migrate_url)?;
    let migration = runtime
        .block_on(async {
            match asked {
                Asked::Plan => Schema::planned(&to, &postgres.schema).await,
                Asked::Apply => Schema::migrate(&to, &postgres.schema).await,
            }
        })
        .map_err(|unopened| refused(&unopened, By::Migration))?;
    match (asked, &migration) {
        (Asked::Apply, _) | (Asked::Plan, Migration::Current { .. }) => {
            marked(&runtime, &to, &postgres.schema, asked)?;
        }
        // A store not yet made holds no mark, and one at an earlier schema was last opened for
        // writing by an earlier release: neither can be ahead.
        (Asked::Plan, Migration::Made { .. } | Migration::Moved { .. }) => {}
    }
    Ok(match migration {
        Migration::Made { to } => Migrated {
            held: None,
            reaches: to,
            moved: Moved::Made,
        },
        Migration::Moved { from, to } => Migrated {
            held: Some(from),
            reaches: to,
            moved: Moved::Forward,
        },
        Migration::Current { at } => Migrated {
            held: Some(at),
            reaches: at,
            moved: Moved::Current,
        },
    })
}

/// Who opened a store on Postgres that refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// A server's start, which never migrates.
    Server,
    /// `munus migrate`.
    Migration,
}

/// Returns the error of a store on Postgres that refused with `unopened`, opened `by` a server or
/// a migration: its TLS untrusted; for a server, a schema with no store, or one at an older
/// version, unmigrated; a migration that waited past its bound on another's lock, locked; and the
/// rest refused by the database, in the store's words.
#[must_use]
pub fn refused(unopened: &Unopened, by: By) -> Error {
    let serving = by == By::Server;
    let database = match unopened {
        Unopened::Runtime => return Error::Unstarted(Unstarted::Unrun),
        Unopened::Address { .. } | Unopened::Roots { .. } | Unopened::Untrusted { .. } => {
            Database::Untrusted(unopened.words())
        }
        Unopened::Unmade { .. } if serving => Database::Unmigrated {
            holds: None,
            reads: store_postgres::version(),
        },
        Unopened::Version { holds, reads } if holds > reads => {
            return Error::Ahead(ahead(AheadOf::Schema, *holds, *reads));
        }
        Unopened::Version { holds, reads } if serving && holds < reads => Database::Unmigrated {
            holds: Some(*holds),
            reads: *reads,
        },
        // jscpd:ignore-start: each `match` names every refusal of the store's, so that the compiler asks for a new one's arm
        Unopened::Store(_)
        | Unopened::Server { .. }
        | Unopened::Fsync { .. }
        | Unopened::SynchronousCommit { .. }
        | Unopened::FullPageWrites { .. }
        | Unopened::Missing { .. }
        | Unopened::Holds { .. }
        | Unopened::Unmade { .. }
        | Unopened::Version { .. }
        | Unopened::Password { .. }
        | Unopened::Unread { .. }
        | Unopened::Rights { .. } => Database::Refused(unopened.words()),
        // jscpd:ignore-end
        Unopened::Locked { schema, waited } => Database::Locked {
            schema: schema.clone(),
            waited: *waited,
        },
    };
    Error::Database(database)
}

/// Returns a store that a later release wrote, `of` at `holds` where this release reads up to
/// `reads`; a version below zero, which no store holds, as zero.
pub fn ahead(of: AheadOf, holds: i64, reads: i64) -> Ahead {
    let whole = |version: i64| u64::try_from(version).unwrap_or(0);
    Ahead {
        of,
        holds: Some(whole(holds)),
        reads: whole(reads),
    }
}

/// Reads the mark of the store a migration made or moved, through `to` in `schema`, and, where
/// `asked` applies, raises it to this build's spelling, as a start does: a migration opens the
/// store for writing, so it marks it. Where `asked` plans, it judges the mark and writes nothing,
/// as a start does before its first write, so that a plan on a store a later release marked is
/// refused as the migration would be, not answered current.
///
/// # Errors
///
/// `store_ahead` where the mark says a later release served the store; the store's refusal where
/// it is not opened or the mark is not read or written.
fn marked(
    runtime: &tokio::runtime::Runtime,
    to: &Connect,
    schema: &str,
    asked: Asked,
) -> Result<(), Error> {
    let marked = runtime.block_on(async {
        let store = Schema::served(to, schema)
            .await
            .map_err(|unopened| refused(&unopened, By::Migration))?;
        let handle = store
            .open()
            .await
            .map_err(|error| Error::Database(Database::Refused(error.to_string())))?;
        let ahead = match asked {
            Asked::Apply => match machine::spell::mark::marked(&handle).await {
                Ok(machine::spell::mark::Marked::Ahead(holds)) => Ok(Some(holds)),
                Ok(machine::spell::mark::Marked::Served) => Ok(None),
                Err(error) => Err(error),
            },
            Asked::Plan => match machine::spell::mark::judged(&handle).await {
                Ok(machine::spell::mark::Judged::Ahead(holds)) => Ok(Some(holds)),
                Ok(_) => Ok(None),
                Err(error) => Err(error),
            },
        };
        ahead.map_err(|error| Error::Database(Database::Refused(error.to_string())))
    })?;
    match marked {
        None => Ok(()),
        Some(holds) => Err(Error::Ahead(Ahead {
            of: AheadOf::Spelling,
            holds,
            reads: machine::spell::SPELLING,
        })),
    }
}

#[cfg(test)]
mod tests;
