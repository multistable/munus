// SPDX-License-Identifier: Apache-2.0
//! The errors a restore answers with where a step of it fails: each failure of a data directory's
//! store, the anchor or the disk, as `store_unrestored` by its `why`, `copy_unfit` or
//! `store_ahead` says it; and each failure of a store on Postgres as `database_refused`, since
//! there `store_unrestored` speaks of the anchor's directory alone, its cause saying whether the
//! store stands as it was or its commit went unanswered ([`Restorable`]).

use cli::{Database, Error, Unrestored, Unstarted};
use kernel::shape::ledger::{Bookmark, Space};
use store::{Era, Ledger, Operator};
use store_embedded::Embedded;
use store_postgres::{Postgres, Stopped};

use super::Bytes;

use super::super::clock::Hands;
use super::super::kept::Unopened;

/// A store that a restore reads and puts a copy back into, and what its failures say.
pub(super) trait Restorable: Operator + Ledger {
    /// Returns the error of a restore whose read of the store failed with `error`.
    fn unread(error: &store::Error) -> Error;

    /// Puts `copy` back in place of the store through its port, beginning `era`, and returns each
    /// space's head after it.
    ///
    /// # Errors
    ///
    /// What the store's failure to put it back says.
    fn put_back(
        &self,
        copy: &[u8],
        era: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>>;
}

impl Restorable for Embedded<Hands> {
    fn unread(error: &store::Error) -> Error {
        read(error)
    }

    async fn put_back(&self, copy: &[u8], era: Era) -> Result<Vec<(Space, Bookmark)>, Error> {
        (self.restore(&mut Bytes::of(copy), era).await).map_err(|error| wrote(&error))
    }
}

impl Restorable for Postgres {
    fn unread(error: &store::Error) -> Error {
        Error::Database(Database::Refused(format!(
            "the store could not be read: {error}"
        )))
    }

    async fn put_back(&self, copy: &[u8], era: Era) -> Result<Vec<(Space, Bookmark)>, Error> {
        let restored = self.restored(&mut Bytes::of(copy), era).await;
        restored.map_err(|stopped| Error::Database(Database::Refused(uncommitted(&stopped))))
    }
}

/// Returns the cause of a restore on Postgres that stopped as `stopped` says: before its commit, or
/// at one the database answered with an error, the store standing as it was; or at its commit, sent
/// and not answered, which a plan made again reads as the store stands.
fn uncommitted(stopped: &Stopped) -> String {
    match stopped {
        Stopped::BeforeCommit(error) => {
            format!("the store could not be restored, and stands as it was: {error}")
        }
        Stopped::AtCommit => UNANSWERED.to_owned(),
    }
}

/// The cause of a restore on Postgres whose commit was sent and not answered.
const UNANSWERED: &str = "the restore's commit was sent and not answered, so whether \
    the store holds the copy is not known: plan the restore again, which reads the store as it \
    stands";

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
