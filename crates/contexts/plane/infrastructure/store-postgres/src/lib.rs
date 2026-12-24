// SPDX-License-Identifier: Apache-2.0
//! The store on Postgres: the store's port kept in a schema of a database, the one crate that reaches Postgres.
//!
//! A store is kept at a place, and served through handles opened on it, each a connection of its
//! own. [`Schema`] is a place: a schema of a database, which [`Schema::new`] makes the store's
//! tables in where it holds nothing, and [`Schema::at`] opens again, in this process or another;
//! a server opens it through [`Schema::served`], at the store's version alone, once
//! [`Schema::migrate`] made or moved it, under the one session lock the store takes. [`Connect`]
//! says how a place connects: its address, a password apart from it ([`Password`]), a file's read
//! again at each connection, a pooled handle's connections and the wait for one.
//! [`Postgres`] is a handle, and implements every group of the port: a step, [`store::Ledger`];
//! what takes no revision, [`store::Beside`]; the courier, [`store::Courier`]; followers,
//! [`store::Followers`]; and the operator, [`store::Operator`]. It lacks failover alone. [`Unopened`]
//! says why a place was not opened.
//!
//! Every call is asynchronous, and runs on the Tokio runtime the place was opened in, which each
//! connection's task is spawned on; a handle holds its connection under an asynchronous lock for
//! the length of a call, and opens a fresh one at the call after one that found it closed. A call's
//! statements go to the server in flights, sent one after another and answered together; each is
//! the driver's typed call on the unnamed statement, so no statement is prepared and no setting of
//! the session is taken, and a transaction pooler may stand between the store and the server; but
//! by a place opened at the database's own address ([`Schema::direct`], what `munus restore` opens
//! through `store.migrate_url`, which the settings hold to that address), whose sessions wait for a
//! lock as a commit does, where no pooler can carry the setting to another's session. No
//! lock of the session and no `LISTEN` is taken, but by a migration, on its own connection; a step
//! and a keep over a value take a lock of their transaction's keyed by a fact, which ends with it.
//! A place connects over TLS where its address names `sslmode=verify-full`, the server verified
//! against the certificates of the CA bundle `sslrootcert` names alone, and its name against the
//! address's host; with no `sslmode`, or `disable`, it connects without (`handle::tls`).
//!
//! | Module | What it holds |
//! |---|---|
//! | `schema` | the place, its opening, the handles opened on it, its migration and the rights each needs |
//! | `unopened` | why a place was not opened, and the settings every connection is held to |
//! | `migration` | the migrations, the schema's version, and a schema's name in a statement |
//! | `handle` | a handle and its connections, how one is opened (`handle::connect`), over TLS or not (`handle::tls`), and again once lost, what a store lacks, and the store's time |
//! | `ledger` | the group of a step: the reads, the read of a measure and the store's time |
//! | `commit` | the one write, in two flights |
//! | `beside` | what takes no revision: a signal's last value, which may move a fact's due time, a refusal's count, the last time the plane could admit |
//! | `courier` | what is due by a time, in every space |
//! | `followers` | the feed from a cursor, and a follower's cursor |
//! | `operator` | a backup, a restore, an export and an import, and the records each reads and writes |
//! | `cover` | the index by overlap of regions: the statements that write what each fact covers and find what overlaps a region |
//! | `flight` | statements sent together, and a transaction never left open |
//! | `fault` | what a failure of Postgres answers |
//!
//! A number of the kernel is kept as Postgres's `bigint`, so a call that names a generation, a
//! revision, a time, an era, or an interval of seats whose first or last point is not below 2^63
//! is refused whole with [`store::Error::TooLarge`], before any statement.

mod beside;
mod commit;
mod courier;
mod cover;
mod fault;
mod flight;
mod followers;
mod handle;
#[cfg(test)]
mod kills;
mod ledger;
mod migration;
mod operator;
mod schema;
#[cfg(test)]
mod scratch;
mod unopened;

pub use handle::Postgres;
pub use handle::connect::{Connect, Password};
pub use migration::version;
pub use operator::Stopped;
pub use schema::{Migration, Schema};
pub use unopened::Unopened;
