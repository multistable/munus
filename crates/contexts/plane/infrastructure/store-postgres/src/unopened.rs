// SPDX-License-Identifier: Apache-2.0
//! Why a store on Postgres was not opened: what the opening found, and what the store needs.
//!
//! Every connection the store opens reads back what a commit's durability rests on before it is
//! used, and is refused on any other value, since a commit answered before it is flushed is shown
//! by no test of behaviour: the server's version, at the store's floor of PostgreSQL 16 or later;
//! `fsync` on; `synchronous_commit` at a level that flushes a commit before it is answered; and
//! `full_page_writes` on, so that a page a power cut tears is written again whole. Each refusal
//! is a member of its own, and its words name the value found and the value needed.

use std::fmt;
use std::time::Duration;

use store::Error;

/// The least `server_version_num` the store opens on: PostgreSQL 16.
pub(crate) const FLOOR: i64 = 160_000;

/// The levels of `synchronous_commit` that flush a commit on the server before it is answered.
const FLUSHED: [&str; 4] = ["on", "remote_apply", "remote_write", "local"];

/// Names why a store on Postgres was not opened.
///
/// # Examples
///
/// ```
/// use munus_store_postgres::Unopened;
///
/// let older = Unopened::Version { holds: 1, reads: 2 };
/// assert_eq!(
///     older.to_string(),
///     "the schema holds the store's tables at version 1, and the store reads version 2"
/// );
/// assert_eq!(store::Error::from(older), store::Error::Unreadable);
///
/// let fsync = Unopened::Fsync { found: "off".to_owned() };
/// assert_eq!(store::Error::from(fsync), store::Error::Unavailable);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unopened {
    /// What the store answers in place of an opening: the server was not reached, or a statement
    /// failed.
    Store(Error),
    /// The opening was asked outside a Tokio runtime, which the store runs each connection on.
    Runtime,
    /// The server is older than the store's floor, PostgreSQL 16.
    Server {
        /// The server's `server_version_num`.
        found: i64,
    },
    /// The server does not flush what it writes.
    Fsync {
        /// What the server answers `fsync` as.
        found: String,
    },
    /// A commit is answered before it is flushed.
    SynchronousCommit {
        /// What the server answers `synchronous_commit` as.
        found: String,
    },
    /// A page that a power cut tears is not written again whole.
    FullPageWrites {
        /// What the server answers `full_page_writes` as.
        found: String,
    },
    /// The database holds no schema of the name given: the store never makes one.
    Missing {
        /// The schema's name.
        schema: String,
    },
    /// A new store was asked of a schema that holds something.
    Holds {
        /// The schema's name.
        schema: String,
        /// The first thing it holds, by its kind and name.
        found: String,
    },
    /// A store was asked of a schema that holds none.
    Unmade {
        /// The schema's name.
        schema: String,
    },
    /// The schema holds the store's tables at another version than the one the store reads.
    Version {
        /// The version the schema holds.
        holds: i64,
        /// The version the store reads: the number of its migrations.
        reads: i64,
    },
    /// The address names TLS that the store does not speak: it speaks `verify-full` alone, or
    /// none.
    Address {
        /// Why, as a sentence that names the change.
        why: String,
    },
    /// The CA bundle the address names cannot be read, or holds no certificate.
    Roots {
        /// The bundle's path, as the address names it.
        bundle: String,
        /// Why it cannot be read.
        why: String,
    },
    /// The server could not be trusted: it speaks no TLS, or its certificate does not verify
    /// against the bundle's roots for the host the address names.
    Untrusted {
        /// The bundle's path, as the address names it.
        bundle: String,
        /// What the handshake found.
        cause: String,
    },
    /// The address does not read: it gives a key twice, names one the store does not read, holds a
    /// password, or is in neither form.
    Unread {
        /// Why, as a sentence that names the key, and no value.
        why: String,
    },
    /// The file of the password given apart from the address cannot be read, or holds none.
    Password {
        /// The file's path.
        file: String,
        /// Why it gives no password.
        why: String,
    },
    /// The user the address names lacks a right on the schema, or on a table of the store's
    /// there, that the store needs to serve it or to migrate it.
    Rights {
        /// The schema's name.
        schema: String,
        /// What it lacks, as a phrase that names the right and where.
        lacks: String,
    },
    /// Another migration of the schema held its lock past the time a migration waits for it.
    Locked {
        /// The schema's name.
        schema: String,
        /// How long the migration waited.
        waited: Duration,
    },
}

impl Unopened {
    /// Returns what the opening found and what the store needs, in full sentences.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Store(error) => error.to_string(),
            Self::Runtime => String::from(
                "the store was opened outside a Tokio runtime, and it runs each connection on the \
                 runtime it is opened in",
            ),
            Self::Server { found } => format!(
                "the server answers `server_version_num` as `{found}`, and the store needs \
                 PostgreSQL 16 or later, `{FLOOR}` or more"
            ),
            Self::Fsync { found } => format!(
                "the server answers `fsync` as `{found}`, and the store needs `on`, so that what \
                 a commit wrote is flushed"
            ),
            Self::SynchronousCommit { found } => format!(
                "the server answers `synchronous_commit` as `{found}`, and the store needs a \
                 commit flushed before it is answered: `on`, `remote_apply`, `remote_write` or \
                 `local`"
            ),
            Self::FullPageWrites { found } => format!(
                "the server answers `full_page_writes` as `{found}`, and the store needs `on`, so \
                 that a page a power cut tears is written again whole"
            ),
            Self::Missing { schema } => format!(
                "the database holds no schema `{schema}`, and the store is kept in a schema it is \
                 given, which it never makes"
            ),
            Self::Holds { schema, found } => format!(
                "the schema `{schema}` holds {found}, which is not the store's, and the store is \
                 made only in a schema that holds nothing"
            ),
            Self::Unmade { schema } => {
                format!("the schema `{schema}` holds no store yet, which a migration makes there")
            }
            Self::Version { holds, reads } => format!(
                "the schema holds the store's tables at version {holds}, and the store reads \
                 version {reads}"
            ),
            Self::Address { why } | Self::Unread { why } => why.clone(),
            Self::Roots { bundle, why } => format!(
                "the CA bundle `{bundle}` that `sslrootcert` names cannot be read: {why}; the \
                 store verifies its server against that bundle's certificates alone"
            ),
            Self::Untrusted { bundle, cause } => format!(
                "the server could not be trusted: {cause}; the store verifies the server's \
                 certificate chain against the CA bundle `{bundle}` alone, and its name against \
                 the host the address names"
            ),
            Self::Password { file, why } => format!(
                "the password file `{file}` gives no password: {why}; it is read at each new \
                 connection"
            ),
            Self::Rights { schema, lacks } => format!(
                "the user the address names lacks {lacks} on the schema `{schema}`, which the \
                 store needs; the store never grants itself a right: ask whoever runs the \
                 database to grant it"
            ),
            Self::Locked { schema, waited } => format!(
                "another migration of the schema `{schema}` holds its lock; this one waited {} \
                 seconds for it and changed nothing: run it again once that one ends, and a \
                 killed migration's lock is let go when the statement it had in flight ends",
                waited.as_secs_f64()
            ),
        }
    }
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.words())
    }
}

impl std::error::Error for Unopened {}

impl From<Unopened> for Error {
    /// Returns what the port answers for a store not opened: what the store answered, a schema
    /// that holds no store or one of another version as unreadable, and every other refusal as
    /// unavailable.
    fn from(unopened: Unopened) -> Self {
        match unopened {
            Unopened::Store(error) => error,
            Unopened::Unmade { .. } | Unopened::Version { .. } => Self::Unreadable,
            Unopened::Runtime
            | Unopened::Server { .. }
            | Unopened::Fsync { .. }
            | Unopened::SynchronousCommit { .. }
            | Unopened::FullPageWrites { .. }
            | Unopened::Missing { .. }
            | Unopened::Holds { .. }
            | Unopened::Address { .. }
            | Unopened::Roots { .. }
            | Unopened::Untrusted { .. }
            | Unopened::Password { .. }
            | Unopened::Unread { .. }
            | Unopened::Rights { .. }
            | Unopened::Locked { .. } => Self::Unavailable,
        }
    }
}

/// Holds what a connection answers for each setting a commit's durability rests on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    /// `server_version_num`.
    pub(crate) server: i64,
    /// `fsync`.
    pub(crate) fsync: String,
    /// `synchronous_commit`.
    pub(crate) synchronous_commit: String,
    /// `full_page_writes`.
    pub(crate) full_page_writes: String,
}

/// Holds each setting a connection answered to what the store needs, in the order of the
/// members: the server's version, then `fsync`, `synchronous_commit` and `full_page_writes`.
///
/// # Errors
///
/// The member of [`Unopened`] for the first setting that is not what the store needs.
pub(crate) fn settled(settings: Settings) -> Result<(), Unopened> {
    let Settings {
        server,
        fsync,
        synchronous_commit,
        full_page_writes,
    } = settings;
    if server < FLOOR {
        return Err(Unopened::Server { found: server });
    }
    if fsync != "on" {
        return Err(Unopened::Fsync { found: fsync });
    }
    if !FLUSHED.contains(&synchronous_commit.as_str()) {
        return Err(Unopened::SynchronousCommit {
            found: synchronous_commit,
        });
    }
    if full_page_writes != "on" {
        return Err(Unopened::FullPageWrites {
            found: full_page_writes,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// Returns the value of a row's column the opening reads, or the store's answer where it does
/// not read back.
pub(crate) fn opened<'a, T: tokio_postgres::types::FromSql<'a>>(
    row: &'a tokio_postgres::Row,
    at: usize,
) -> Result<T, Unopened> {
    crate::fault::column(row, at).map_err(Unopened::Store)
}
