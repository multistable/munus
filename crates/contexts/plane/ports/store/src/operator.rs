// SPDX-License-Identifier: Apache-2.0
//! What the operator asks of a store, which is no act: a backup at one revision of every
//! space, a restore that begins an era, and an export and an import that keep revisions,
//! generations, heads and ids. Each streams its bytes through a [`Sink`] or a [`Supply`]. Before a
//! restore, two reads say what it would do: what a backup holds, read without putting it back
//! ([`Backed`]), and how many entries a space holds past a revision, which a restore of a backup
//! at that head would lose.
//!
//! A backup's bytes are its adapter's own, and come back only into a store of that adapter.
//! The format of an export is one for every adapter, so that one store's export is another's
//! import: [`kept::export`](crate::kept::export). A restore only begins the era
//! it is given: each space's generation then advances by the plane's own entries, committed
//! as steps (§9, clause 4), the first of them past the anchor's highest revision issued (§1.1).
//!
//! When a restore or an import answers an error, nothing is put back and the era does not
//! begin: the store holds what it held; but where it answers that it is unavailable because the
//! store did not answer, the copy may or may not have been put back and the era begun, as a step
//! may or may not have landed. A supply may cut the bytes at other places than the sink was given
//! them.
//!
//! A backup and an export each hold what takes no revision at the heads they give. A restore puts
//! back a signal's last value, the last time the plane could admit and a follower's saved cursor
//! as the backup holds them (§9, clause 4); an import takes them as the export holds them, in
//! place of any the store kept. A count of refusals never goes back: a restore and an import each
//! keep, for every count, the larger of the store's and the one they bring, as the plane's counts
//! of ids are kept, so that no restore makes one twice (§9, clause 3). The era is the one given,
//! and the store's time never goes back across either (§1.1). After a restore each fact falls due
//! as the backup holds it.

use kernel::shape::ledger::{Bookmark, Revision, Space, Time};

use crate::{Count, Era, Error};

/// What a backup holds, read without putting it back: what a restore of it would bring.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Backed {
    /// The head of each space that holds an entry, by space.
    pub heads: Vec<(Space, Bookmark)>,
    /// For each space and each word of `kernel::admit::MADE`, the highest count among the ids of
    /// that kind its facts hold, by space and then in the list's order; none for a kind it holds
    /// no id of. It is the least count an anchor must hold for the plane to make no id twice
    /// after the restore (§9, clause 3).
    pub made: Vec<Count>,
    /// The latest time the store gave, which a restore keeps where it is after the store's own:
    /// on a directory's store, the image's clock, which every image a restore takes holds; on
    /// Postgres, the latest of the backup's records of the time, and 0 where it holds none.
    pub latest: Time,
}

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
    /// supply answers; [`Error::Unavailable`] when the store does not answer, in which case the
    /// backup may or may not have been put back and `era` begun; [`Error::NotBuilt`] when the store
    /// has not built the call.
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
    /// answer, in which case the export may or may not have been taken and `era` begun;
    /// [`Error::NotBuilt`] when the store has not built the call.
    fn import<S: Supply + Send>(
        &self,
        from: &mut S,
        era: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send;

    /// Reads what a backup holds without putting it back, and holds it to what a restore of this
    /// store takes; it changes nothing in the store.
    ///
    /// # Errors
    ///
    /// [`Error::OtherFormat`] when the supply holds this adapter's backup of a store at another
    /// version of its own, with that version's number, which a restore does not take;
    /// [`Error::Unreadable`] when it holds no backup of this adapter, one a restore refuses as
    /// unreadable, or a made id whose count is not below 2^63, which no anchor holds;
    /// [`Error::Incomplete`] as a restore answers it; what the supply answers;
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the store
    /// has not built the call.
    fn backed<S: Supply + Send>(
        &self,
        from: &mut S,
    ) -> impl Future<Output = Result<Backed, Error>> + Send;

    /// Returns how many entries a space holds past the revision `after`: every entry it holds at
    /// revision 0, and none where it holds none. A restore of a backup whose head in the space is
    /// at `after` loses them, as one of a backup that lacks the space loses them all.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when `after` is not below 2^63; [`Error::Unavailable`] when the store
    /// does not answer; [`Error::NotBuilt`] when the store has not built the call.
    fn past(
        &self,
        space: &Space,
        after: Revision,
    ) -> impl Future<Output = Result<u64, Error>> + Send;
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
