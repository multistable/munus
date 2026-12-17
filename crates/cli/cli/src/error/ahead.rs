// SPDX-License-Identifier: Apache-2.0
//! A store that a later release wrote: what is ahead, the version or the spelling it is at, and
//! the newest this release reads, refused `store_ahead` wherever a store is opened, so that a
//! release put back on a store a later one served neither starts nor writes there.

use std::fmt;

use wire::{Refusal, Text};

/// What a later release wrote ahead of this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AheadOf {
    /// The store's tables: the embedded store's `user_version`, or the version Postgres keeps.
    Schema,
    /// The data directory's anchor.
    Anchor,
    /// What the plane wrote in the store, an entry, a fact, a turn or a value kept beside them.
    Spelling,
}

impl AheadOf {
    /// Returns its name, as the refusal's `of` says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Schema => "schema",
            Self::Anchor => "anchor",
            Self::Spelling => "spelling",
        }
    }
}

/// A store that a later release wrote: what is ahead, the version or the spelling the store is at,
/// and the newest this release reads.
///
/// # Examples
///
/// ```
/// use munus_cli::{Ahead, AheadOf};
///
/// let ahead = Ahead { of: AheadOf::Spelling, holds: 7, reads: 6 };
/// assert!(ahead.to_string().contains("spelling 7"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ahead {
    /// What is ahead.
    pub of: AheadOf,
    /// The version or the spelling the store is at.
    pub holds: u64,
    /// The newest this release reads.
    pub reads: u64,
}

impl fmt::Display for Ahead {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a later release of munus wrote this store, its {} {}, where this release reads {} and before: leave the store as it is, and start that release again or restore a copy taken before the upgrade",
            self.of.name(),
            self.holds,
            self.reads
        )
    }
}

impl Ahead {
    /// Returns its refusal, `store_ahead`, naming what is ahead and the two numbers.
    ///
    /// # Errors
    ///
    /// Never in practice: each text it gives is a name or a number, which the wire takes.
    pub fn refusal(&self) -> Result<Refusal, wire::Error> {
        Ok(Refusal::store_ahead(
            &Text::new(self.of.name())?,
            &Text::new(&self.holds.to_string())?,
            &Text::new(&self.reads.to_string())?,
        ))
    }
}
