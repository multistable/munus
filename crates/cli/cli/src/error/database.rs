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
///
/// let locked = Error::Database(Database::Locked("another migration holds its lock".to_owned()));
/// let refusal = locked.refusal().ok_or("a refusal")?;
/// assert_eq!(refusal.reason(), &wire::Open::Known(wire::Reason::Unavailable));
/// assert_eq!(refusal.code(), wire::Code::Transient);
/// # Ok::<(), Box<dyn std::error::Error>>(())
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
    /// Another migration held the schema's lock past the time a migration waits for it, which
    /// the same migration made again may pass.
    Locked(String),
    /// The anchor in the data directory holds nothing of a space the store has served.
    Unanchored {
        /// The space.
        space: String,
        /// The data directory that keeps the anchor.
        data: String,
    },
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
            Self::Locked(cause) => {
                write!(
                    formatter,
                    "the store's database did not let the migration in: {cause}"
                )
            }
            Self::Unanchored { space, data } => write!(
                formatter,
                "the anchor in `{data}` holds nothing of the space `{space}`, which the store on Postgres has served: name in `store.data` the directory that kept its anchor, or restore it from its backup"
            ),
        }
    }
}

impl Database {
    /// Returns its refusal: `store_untrusted`, `schema_unmigrated` or `database_refused`, with
    /// what the store found; or `unavailable`, whose code says that the same call may pass later,
    /// and which carries nothing.
    pub(super) fn refusal(&self) -> Option<Refusal> {
        let text = |text: &str| Text::new(text).ok();
        Some(match self {
            Self::Untrusted(cause) => Refusal::store_untrusted(&text(cause)?),
            Self::Unmigrated { holds, reads } => {
                let holds = holds.map_or_else(|| "none".to_owned(), |holds| holds.to_string());
                Refusal::schema_unmigrated(&text(&holds)?, &text(&reads.to_string())?)
            }
            Self::Refused(cause) => Refusal::database_refused(&text(cause)?),
            Self::Locked(_) => Refusal::unavailable(),
            Self::Unanchored { space, data } => {
                Refusal::anchor_unmatched(&text(space)?, &text(data)?)
            }
        })
    }
}
