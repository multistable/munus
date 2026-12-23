// SPDX-License-Identifier: Apache-2.0
//! What the program's composition copies a store through ([`Backing`]), and the values it takes
//! and gives: the store as its settings name it ([`Stored`]), and what the copy held ([`Backed`],
//! a [`Head`] for each space). With [`Migrating`](super::Migrating) it is the whole of what the
//! world holds of the program's composition ([`Composition`]), apart from the leaf `serve`'s.

use std::io::Write;
use std::path::Path;

use super::migrating::{Migrating, Postgres};
use crate::Error;

/// A store kept past its process, which a backup copies: in a data directory, or on Postgres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stored<'a> {
    /// The store in this data directory, as a start keeps it there.
    Directory(&'a Path),
    /// The store on Postgres that these settings name.
    Postgres(&'a Postgres),
}

/// The head of a space in a backup's copy: its generation and the revision of its last entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    /// The space's name.
    pub space: String,
    /// The generation of the space's last entry.
    pub generation: u64,
    /// The revision of the space's last entry.
    pub revision: u64,
}

/// What a backup's copy holds: the head of each space that holds an entry, as the store read
/// them in the transaction it copied.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Backed, Head};
///
/// let backed = Backed { heads: vec![Head { space: "dev".to_owned(), generation: 1, revision: 4 }] };
/// assert_eq!(backed.heads[0].revision, 4);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backed {
    /// The head of each space that holds an entry.
    pub heads: Vec<Head>,
}

/// What copies a store: the program's composition, as its world holds it.
pub trait Backing: Send + Sync {
    /// Writes into `into` a backup of the store that `stored` names, through the store's own
    /// backup: one read transaction's copy, taken beside any server that serves it, which never
    /// writes the store, its anchor or anything else of the data directory.
    ///
    /// # Errors
    ///
    /// [`Error::Uncopied`] where the store cannot be opened as it stands, or `into` cannot be
    /// written; [`Error::Database`] and [`Error::Ahead`] where a store on Postgres refuses, as a
    /// start's opening does; any other [`Error`] for a fault of the program.
    fn backup(&self, stored: Stored<'_>, into: &mut (dyn Write + Send)) -> Result<Backed, Error>;
}

/// The program's composition as a world holds it: what migrates a store on Postgres, and what
/// copies a store.
pub trait Composition: Migrating + Backing {}

impl<T: Migrating + Backing> Composition for T {}
