// SPDX-License-Identifier: Apache-2.0
//! What the program's composition migrates a store on Postgres through ([`Migrating`]), which the
//! world a leaf runs in holds where the program gave it one, and the values it takes and gives: the
//! store as its settings name it ([`Postgres`]), with where its password is given ([`Password`]);
//! what the migration is asked ([`Asked`]); and what it did ([`Migrated`]). They are the command
//! tree's own, apart from the leaf `serve`'s, so that the world names none of the leaves.

use std::path::PathBuf;

use crate::Error;

/// The variable that gives a store on Postgres its password, where `store.password` is set.
pub const PASSWORD: &str = "MUNUS_STORE_PASSWORD";

/// Where a store on Postgres's password is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Password {
    /// In this file, read again at each new connection.
    File(PathBuf),
    /// In the environment's [`PASSWORD`], read once the start begins.
    Environment,
}

/// A store on Postgres, as its settings name it: the database's address, with its TLS, and the
/// one `munus migrate` uses; where its password is given; its schema; how many connections the
/// server holds and how long one is waited for; and the directory of its anchor and the start's
/// lock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Postgres {
    /// The database's address, its TLS in its query: `store.url`, with `store.ca`'s bundle
    /// written in as `verify-full` where it names one. It holds no password.
    pub url: String,
    /// The address `munus migrate` uses: `store.migrate_url`, or `url` where it names none, the
    /// same bundle written in.
    pub migrate_url: String,
    /// Where its password is given, where it is given apart from the address.
    pub password: Option<Password>,
    /// The schema it is kept in.
    pub schema: String,
    /// How many connections the server holds for its calls.
    pub pool: u64,
    /// How many seconds a connection is waited for.
    pub timeout: u64,
    /// The directory of its anchor and the start's lock.
    pub data: PathBuf,
}

/// What migrates a store on Postgres: the program's composition, as its world holds it.
pub trait Migrating: Send + Sync {
    /// Makes or moves forward the store on Postgres that `postgres` names, through its address for
    /// migrations, under a lock of the session's, where `asked` applies it; or says what that
    /// would do and changes nothing, where `asked` plans it.
    ///
    /// # Errors
    ///
    /// [`Error::Database`] where the store refuses, for what it found; any other [`Error`] for a
    /// fault of the program.
    fn migrate(&self, postgres: &Postgres, asked: Asked) -> Result<Migrated, Error>;
}

/// What `munus migrate` is asked: to apply the migration, or to plan it alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Make or move the store forward.
    Apply,
    /// Say what that would do, and change nothing: `--plan`.
    Plan,
}

/// What a migration of a store on Postgres did, or would do: the version its schema held, none
/// where it held no store, the version it reaches, and how.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Migrated, Moved};
///
/// let made = Migrated { held: None, reaches: 6, moved: Moved::Made };
/// assert_eq!(made.moved.word(), "made");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Migrated {
    /// The version the schema held, none where it held no store.
    pub held: Option<i64>,
    /// The version it reaches, the one the program reads.
    pub reaches: i64,
    /// How it reaches it.
    pub moved: Moved,
}

/// How a migration reaches the version the program reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    /// The store's tables are made in a schema that held nothing.
    Made,
    /// A store at the version before is moved forward.
    Forward,
    /// The store is at the version already: nothing is done.
    Current,
}

impl Moved {
    /// Every word, in the order of the sum.
    pub const WORDS: [&'static str; 3] = [
        Self::Made.word(),
        Self::Forward.word(),
        Self::Current.word(),
    ];

    /// Every word, with what it says, in the order of the sum.
    pub const TOLD: [(&'static str, &'static str); 3] = [
        (
            Self::Made.word(),
            "The store's tables are made in a schema that held nothing.",
        ),
        (
            Self::Forward.word(),
            "A store at the version before is moved forward.",
        ),
        (
            Self::Current.word(),
            "The store is at the version already: nothing is done.",
        ),
    ];

    /// Returns its word, as `munus migrate` says it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Made => "made",
            Self::Forward => "forward",
            Self::Current => "current",
        }
    }
}
