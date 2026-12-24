// SPDX-License-Identifier: Apache-2.0
//! The errors a restore answers with where a step of it fails: each failure of a data directory's
//! store, the anchor or the disk, as `store_unrestored` by its `why`, `copy_unfit` or
//! `store_ahead` says it; and each failure of a store on Postgres as `database_refused`, since
//! there `store_unrestored` speaks of the anchor's directory alone ([`Restorable`]).

use cli::{Database, Error, Unrestored, Unstarted};
use store::{Ledger, Operator};
use store_embedded::Embedded;
use store_postgres::Postgres;

use super::super::clock::Hands;
use super::super::kept::Unopened;

/// A store that a restore reads and puts a copy back into, and what its failures say.
pub(super) trait Restorable: Operator + Ledger {
    /// Returns the error of a restore whose read of the store failed with `error`.
    fn unread(error: &store::Error) -> Error;

    /// Returns the error of a restore whose write of the store failed with `error`.
    fn unwritten(error: &store::Error) -> Error;
}

impl Restorable for Embedded<Hands> {
    fn unread(error: &store::Error) -> Error {
        read(error)
    }

    fn unwritten(error: &store::Error) -> Error {
        wrote(error)
    }
}

impl Restorable for Postgres {
    fn unread(error: &store::Error) -> Error {
        Error::Database(Database::Refused(format!(
            "the store could not be read: {error}"
        )))
    }

    fn unwritten(error: &store::Error) -> Error {
        Error::Database(Database::Refused(format!(
            "the store could not be restored: {error}"
        )))
    }
}

/// Returns the error of a restore that did not finish, for `why`.
pub(super) const fn unrestored(why: Unrestored) -> Error {
    Error::Unrestored(Some(why))
}

/// Returns the error of a restore whose read of the store or the anchor failed with `error`.
pub(super) fn read(error: &store::Error) -> Error {
    unrestored(if full(error) {
        Unrestored::Full
    } else {
        Unrestored::Unreadable
    })
}

/// Returns the error of a restore whose write of the store or the anchor failed with `error`.
pub(super) fn wrote(error: &store::Error) -> Error {
    unrestored(if full(error) {
        Unrestored::Full
    } else {
        Unrestored::Unwritten
    })
}

/// Returns whether `error` says the volume has no room.
const fn full(error: &store::Error) -> bool {
    matches!(error, store::Error::Unusable(store::Cause::Full(_)))
}

/// Returns the error of a copy that the store `S`'s read of a backup refused with `error`: an image
/// of another version, of another release, which the embedded store alone tells apart; any other
/// backup it does not read, of another kind; and any other failure, as `S` says it.
pub(super) fn unfit<S: Restorable>(error: store::Error) -> Error {
    match error {
        store::Error::OtherFormat(holds) => unrestored(Unrestored::OtherRelease {
            holds,
            reads: store_embedded::schema(),
        }),
        store::Error::Unreadable | store::Error::Incomplete(_) => unrestored(Unrestored::OtherKind),
        error @ (store::Error::NotBuilt
        | store::Error::Unavailable
        | store::Error::StaleEra
        | store::Error::EmptyStep
        | store::Error::NotNext
        | store::Error::TimeBehind
        | store::Error::IdRecorded
        | store::Error::MadeTwice
        | store::Error::NotEmpty
        | store::Error::AdvanceBehind
        | store::Error::TooLarge
        | store::Error::Unusable(_)) => S::unread(&error),
    }
}

/// Returns the error of a restore whose opening of the anchor failed as `unopened` says.
pub(super) const fn opened(unopened: Unopened) -> Error {
    match unopened {
        Unopened::Full => unrestored(Unrestored::Full),
        Unopened::Ahead(ahead) => Error::Ahead(ahead),
        Unopened::Version | Unopened::Other => unrestored(Unrestored::Unreadable),
    }
}

/// Returns the error of a restore whose making of the anchor failed as `unopened` says.
pub(super) const fn unmade(unopened: Unopened) -> Error {
    match unopened {
        Unopened::Full => unrestored(Unrestored::Full),
        Unopened::Ahead(ahead) => Error::Ahead(ahead),
        Unopened::Version | Unopened::Other => unrestored(Unrestored::Unwritten),
    }
}

/// Returns the error of a restore whose drafting of a ledger failed with `error`, a start's.
pub(super) fn written(error: &Error) -> Error {
    unrestored(if *error == Error::Unstarted(Unstarted::Full) {
        Unrestored::Full
    } else {
        Unrestored::Unwritten
    })
}
