// SPDX-License-Identifier: Apache-2.0
//! What the operator asks of a store, which is no act: a backup at one revision of every
//! space, a restore that begins an era, and an export and an import that keep revisions,
//! generations, heads and ids. Each streams its bytes through a [`Sink`] or a [`Supply`].
//!
//! A backup's bytes are its adapter's own, and come back only into a store of that adapter.
//! The format of an export is one for every adapter, so that one store's export is another's
//! import: [`kept::export`](crate::kept::export). A restore only begins the era
//! it is given: each space's generation then advances by the plane's own entries, committed
//! as steps (§9, clause 4), the first of them past the anchor's highest revision issued (§1.1).
//!
//! When a restore or an import answers any error, nothing is put back and the era does not
//! begin: the store holds what it held. A supply may cut the bytes at other places than the
//! sink was given them.
//!
//! A backup and an export each hold what takes no revision at the heads they give. A restore puts
//! back a signal's last value, the last time the plane could admit and a follower's saved cursor
//! as the backup holds them (§9, clause 4); an import takes them as the export holds them, in
//! place of any the store kept. A count of refusals never goes back: a restore and an import each
//! keep, for every count, the larger of the store's and the one they bring, as the plane's counts
//! of ids are kept, so that no restore makes one twice (§9, clause 3). The era is the one given,
//! and the store's time never goes back across either (§1.1). After a restore each fact falls due
//! as the backup holds it.

use kernel::shape::ledger::{Bookmark, Space};

use crate::{Era, Error};

/// Names what the operator asks of a store, which is no act: a backup, a restore, an export
/// and an import.
pub trait Operator {
    /// Writes a backup of every space, each at one revision, and returns the head in it of each
    /// space that holds an entry.
    ///
    /// # Errors
    ///
    /// What the sink answers; [`Error::Unavailable`] when the store does not answer;
    /// [`Error::NotBuilt`] when the store has not built the call.
    fn backup<S: Sink + Send>(
        &self,
        into: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send;

    /// Puts back what a backup holds in place of what the store holds, begins `era`, and
    /// returns each space's head after it.
    ///
    /// # Errors
    ///
    /// [`Error::StaleEra`] when `era` is not after the store's, and nothing is put back;
    /// [`Error::Unreadable`] when the supply holds no backup of this adapter;
    /// [`Error::Incomplete`] when it holds fewer records of a kind than what else it holds says
    /// there were, with the kind, a kind the store it is of did not keep taken as none; what the
    /// supply answers; [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`]
    /// when the store has not built the call.
    fn restore<S: Supply + Send>(
        &self,
        from: &mut S,
        era: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send;

    /// Writes an export of every space, and returns the head in it of each space that holds an
    /// entry.
    ///
    /// # Errors
    ///
    /// What the sink answers; [`Error::Unavailable`] when the store does not answer;
    /// [`Error::NotBuilt`] when the store has not built the call.
    fn export<S: Sink + Send>(
        &self,
        into: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send;

    /// Takes an export into a store that holds no ledger, with every revision, generation,
    /// head and id it holds, begins `era`, and returns each space's head after it.
    ///
    /// # Errors
    ///
    /// [`Error::NotEmpty`] when the store holds a ledger, which it does when any space of it
    /// holds an entry; [`Error::StaleEra`] when `era` is not
    /// after the store's; [`Error::OtherFormat`] when the supply holds an export in another
    /// format, with its number; [`Error::Incomplete`] when it holds fewer records of a kind than
    /// what else it holds says there were, with the kind, a kind the store it is of did not keep
    /// taken as none; [`Error::Unreadable`] when it holds no export, or one whose records do not
    /// fit together; what the supply answers; [`Error::Unavailable`] when the store does not
    /// answer; [`Error::NotBuilt`] when the store has not built the call.
    fn import<S: Supply + Send>(
        &self,
        from: &mut S,
        era: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send;
}

/// Takes bytes that a store writes out: a backup or an export.
pub trait Sink {
    /// Takes the next chunk.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the bytes cannot be kept.
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), Error>> + Send;
}

/// Gives bytes that a store reads in: a backup or an export, cut at any places, which need not
/// be those at which the sink was given them.
pub trait Supply {
    /// Gives the next chunk, or none at the end.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the bytes cannot be read.
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send;
}
