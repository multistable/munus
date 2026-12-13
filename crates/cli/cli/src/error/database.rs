// SPDX-License-Identifier: Apache-2.0
//! Why a store on Postgres refused a start or a migration ([`Database`]), and its refusal.

use std::fmt;

use wire::{Refusal, Text};

/// Why a store on Postgres refused a start or a migration, each with what the store found, in its
/// own words, which name no password.
///
/// # Examples
///
/// ```
/// use munus_cli::{Database, Error};
///
/// let unmigrated = Error::Database(Database::Unmigrated { holds: None, reads: 6 });
/// assert!(unmigrated.to_string().contains("munus migrate"));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Database {
    /// The store cannot trust its server as its address asks: its TLS, its CA bundle, or the
    /// server's handshake.
    Untrusted(String),
    /// The schema holds no store, or one at an older version than this program reads, which a
    /// server never migrates.
    Unmigrated {
        /// The version the schema holds, none where it holds no store.
        holds: Option<i64>,
        /// The version this program reads.
        reads: i64,
    },
    /// The database refuses what the store needs of it, or holds what the store does not take.
    Refused(String),
}

impl fmt::Display for Database {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untrusted(cause) => write!(
                formatter,
                "the store on Postgres cannot trust its server as its address asks: {cause}"
            ),
            Self::Unmigrated { holds: None, reads } => write!(
                formatter,
                "the store's schema holds no store, and this `munus` reads version {reads}: run `munus migrate` with the same settings, then start again"
            ),
            Self::Unmigrated {
                holds: Some(holds),
                reads,
            } => write!(
                formatter,
                "the store's schema holds the store at version {holds}, and this `munus` reads version {reads}: run `munus migrate` with the same settings, then start again"
            ),
            Self::Refused(cause) => write!(
                formatter,
                "the store's database refused what the store needs of it: {cause}"
            ),
        }
    }
}

impl Database {
    /// Returns its refusal: `store_untrusted`, `schema_unmigrated` or `database_refused`, with
    /// what the store found.
    pub(super) fn refusal(&self) -> Option<Refusal> {
        let text = |text: &str| Text::new(text).ok();
        Some(match self {
            Self::Untrusted(cause) => Refusal::store_untrusted(&text(cause)?),
            Self::Unmigrated { holds, reads } => {
                let holds = holds.map_or_else(|| "none".to_owned(), |holds| holds.to_string());
                Refusal::schema_unmigrated(&text(&holds)?, &text(&reads.to_string())?)
            }
            Self::Refused(cause) => Refusal::database_refused(&text(cause)?),
        })
    }
}
