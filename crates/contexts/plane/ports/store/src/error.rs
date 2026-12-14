// SPDX-License-Identifier: Apache-2.0
//! The crate's one error: what stopped a call of a store or of an anchor.
//!
//! A head or a signal that moved since the read, and a cursor that is too old, are answers,
//! and no error: [`Commit::Moved`](crate::Commit::Moved) and
//! [`Feed::TooOld`](crate::Feed::TooOld) carry them. Each member here is a condition with a
//! stable code. A message names no value but three: the number of a format that is not the one
//! read, the kind of record a store does not keep, and why a store cannot be used, with its
//! database's own code (`cause`).
//!
//! A failure is [`Error::Unavailable`] only where the same call, made again unchanged after a
//! pause, can succeed with nobody acting: a lock held past its bound, a server not reached or that
//! did not answer, writers whose steps landed first. One that waits on someone changing the
//! store's place, its volume, its files or its server, is [`Error::Unusable`], with its cause.

mod cause;

use std::fmt;

pub use cause::{Cause, Code};

use crate::kind::Kind;

/// Names what stopped a call of the store or the anchor.
///
/// # Examples
///
/// ```
/// use munus_store::Error;
///
/// assert_eq!(Error::StaleEra.code(), "stale_era");
/// assert!(Error::ALL.contains(&Error::NotBuilt));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Error {
    /// The store has not built this call: what an implementation built in parts answers
    /// (§13).
    NotBuilt,
    /// The store or the anchor could not be reached, did not answer, or was busy: a call waited
    /// for a lock past its bound, or other writers' steps landed first each time it was decided.
    /// The same call, made again unchanged after a pause, may succeed.
    Unavailable,
    /// What is read does not hold what was written: a backup, an export, or the store's own
    /// data.
    Unreadable,
    /// The call names an era that is not the store's: a step written before a restore or a
    /// promotion, or a restore or an import whose era is not after the store's.
    StaleEra,
    /// The step holds no entry.
    EmptyStep,
    /// An entry of the step does not follow the one before it: in the same generation at the
    /// next revision, or at a later generation and any later revision, since the revision goes
    /// on past every revision issued before a restore (§1.1).
    NotNext,
    /// An entry of the step takes a time before that of the entry it follows (§1.1).
    TimeBehind,
    /// An entry of the step is recorded under an id that its author already has an entry
    /// under from an earlier step (§9, clause 3): the entries one step holds under one author and
    /// id are one act's, each kept at its place among them. Its author is the principal and the
    /// seat it named, the scope's owner, or the plane, and never the capacity or the chain of holds
    /// it named; the owner is an author apart from the same principal at a seat.
    IdRecorded,
    /// A fact the step makes is under an id that already names a fact of its space (§1.1; §9,
    /// clause 3): an id names one thing, so a count of made ids that went back, or any fault that
    /// makes an id twice, is refused, and the fact the id names stands as it was.
    MadeTwice,
    /// An import was asked of a store that already holds a ledger.
    NotEmpty,
    /// An advance or a record names a value of the anchor that is not after the one it holds.
    AdvanceBehind,
    /// The call names a generation, a revision, a time, an era, or an interval of seats whose
    /// first or last point is not below 2^63, past what a store's integer holds; or, to an anchor,
    /// a count of made ids or a checkpoint's number that is not. It is refused whole, before any
    /// other check, and does nothing; it is not unavailable, so a retry is refused again.
    TooLarge,
    /// What is imported is an export in this format, and not in the one this version reads.
    OtherFormat(u64),
    /// What is imported or restored holds fewer records of this kind than what else it holds says
    /// there were, as a seat's head advanced past the items served it holds: a kind the store it is
    /// of did not keep is none of it, and is taken so.
    Incomplete(Kind),
    /// The store cannot be used as it stands, for its cause: no call made again succeeds until
    /// someone changes its place, its volume, its files or its server.
    Unusable(Cause),
}

impl Error {
    /// Every member, in the order of the sum; one that carries a value stands once, with one.
    pub const ALL: &'static [Self] = &[
        Self::NotBuilt,
        Self::Unavailable,
        Self::Unreadable,
        Self::StaleEra,
        Self::EmptyStep,
        Self::NotNext,
        Self::TimeBehind,
        Self::IdRecorded,
        Self::MadeTwice,
        Self::NotEmpty,
        Self::AdvanceBehind,
        Self::TooLarge,
        Self::OtherFormat(1),
        Self::Incomplete(Kind::Begun),
        Self::Unusable(Cause::Full(Code::Sqlite("SQLITE_FULL"))),
    ];

    /// Returns the member's code, which is stable: a caller and a log name the condition by
    /// it.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_store::Error::IdRecorded.code(), "id_recorded");
    /// ```
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotBuilt => "not_built",
            Self::Unavailable => "unavailable",
            Self::Unreadable => "unreadable",
            Self::StaleEra => "stale_era",
            Self::EmptyStep => "empty_step",
            Self::NotNext => "not_next",
            Self::TimeBehind => "time_behind",
            Self::IdRecorded => "id_recorded",
            Self::MadeTwice => "made_twice",
            Self::NotEmpty => "not_empty",
            Self::AdvanceBehind => "advance_behind",
            Self::TooLarge => "too_large",
            Self::OtherFormat(_) => "other_format",
            Self::Incomplete(_) => "incomplete",
            Self::Unusable(_) => "unusable",
        }
    }

    /// Returns what happened, as a clause, without the value the member carries.
    const fn message(self) -> &'static str {
        match self {
            Self::NotBuilt => "the store has not built this call",
            Self::Unavailable => {
                "the store or the anchor could not be reached, did not answer, or was busy"
            }
            Self::Unreadable => "what was read does not hold what was written",
            Self::StaleEra => "the call names an era that is not the store's",
            Self::EmptyStep => "the step holds no entry",
            Self::NotNext => "an entry of the step does not follow the one before it",
            Self::TimeBehind => {
                "an entry of the step takes a time before that of the entry it follows"
            }
            Self::IdRecorded => {
                "an entry of the step is recorded under an id its author already has an entry under"
            }
            Self::MadeTwice => "a fact the step makes is under an id that already names a fact",
            Self::NotEmpty => "an import was asked of a store that already holds a ledger",
            Self::AdvanceBehind => "a value of the anchor would not move forward",
            Self::TooLarge => "the call names a number past what a store's integer holds",
            Self::OtherFormat(_) => "the export is not in the format this version reads",
            Self::Incomplete(_) => {
                "what is taken is of a store that kept less than the store it is taken into keeps"
            }
            Self::Unusable(_) => "the store cannot be used as it stands",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())?;
        match self {
            Self::OtherFormat(number) => write!(formatter, ": it is in format {number}"),
            Self::Incomplete(kind) => write!(formatter, ": not every record of `{}`", kind.word()),
            Self::Unusable(cause) => write!(formatter, ": {cause}"),
            Self::NotBuilt
            | Self::Unavailable
            | Self::Unreadable
            | Self::StaleEra
            | Self::EmptyStep
            | Self::NotNext
            | Self::TimeBehind
            | Self::IdRecorded
            | Self::MadeTwice
            | Self::NotEmpty
            | Self::AdvanceBehind
            | Self::TooLarge => Ok(()),
        }
    }
}

impl std::error::Error for Error {}
