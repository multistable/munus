// SPDX-License-Identifier: Apache-2.0
//! What a store keeps beside the ledger, which takes no revision and is not in the hash chain
//! (§9, clause 7): a signal's last value (§1.3), a pull's turn (§4.6), a count of refusals, read
//! back by code for a space, and the last time the plane could admit anything for a space (§5).
//!
//! A signal's value carries the next time the kernel decided its thing falls due, so that a
//! heartbeat moves its registration's due time without a call of its own. It only moves a due
//! time that stands, and only where nothing has moved the fact since the signal was decided: a
//! signal never makes or removes a fact's due time, so a late one cannot bring back what a step
//! ended.

use kernel::shape::ledger::{Bookmark, Id, Name, Signal, Space, Time};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;

use crate::{Error, Turn, ValueOver};

/// Names what a store keeps beside the ledger, which takes no revision.
pub trait Beside {
    /// Keeps a signal's last value, for what it names, in place of the one before, whatever
    /// its time: a store keeps what it is given, and decides nothing. `decided` is the place in
    /// the order its decider read at.
    ///
    /// Where the value states a due time, the fact it names has a due time, and that fact's last
    /// step is at or before `decided` in the order of bookmarks, the fact's due time becomes the
    /// value's, earlier or later, in the same write. Otherwise no due time moves: where the value
    /// states none, where the fact has no due time or there is no such fact, where a step moved
    /// the fact after `decided`, where the entry of the fact's last step cannot be found, and where
    /// `decided` names no entry the space holds, its generation and revision both, as a place a
    /// restore lost.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the value's time, its due time, or the generation or revision
    /// of `decided` is not below 2^63; [`Error::Unavailable`] when the store does not answer;
    /// [`Error::NotBuilt`] when the store has not built the call.
    fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// Keeps a pull's turn at its new value, in place of the one before under its key, only where
    /// the turn under that key is still the one `read` holds the bytes of, or there is none where
    /// `read` is none: a pull takes no revision, so what it rests on is the turn it read, which a
    /// step, an `attend`'s among them, or another pull may have moved since (§1.3, §4.6). The turn
    /// is the pull's value, and no signal's value is kept beside it. It says whether the turn was
    /// kept; one moved since is not written.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the turn's incarnation or a revision it fetched at is not below
    /// 2^63; [`Error::Unavailable`] when the store does not answer, in which case the turn may or
    /// may not have been kept; [`Error::NotBuilt`] when the store has not built the call, which is
    /// what a store answers that does not build it.
    fn pull(
        &self,
        space: &Space,
        turn: Turn,
        read: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        let _ = (space, turn, read);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Keeps a signal's last value as [`Beside::keep`] does, only where the value kept for that
    /// signal and what it names is still the one whose bytes `read` holds, or there is none where
    /// `read` is none: a value that rests on the one before, as the furthest of a cursor does, is
    /// never kept over another that came between its read and its keep. And where the value states
    /// a due time, only where the fact it names, where the space holds one, has not moved after
    /// `decided` and `decided` names an entry the space holds: a value decided on a fact that a step
    /// has moved since, as a heartbeat on a hold whose end has since been recorded, rests on what is
    /// gone. It says whether the value was kept; where what stood was not what was read, or the
    /// fact moved since, nothing is written.
    ///
    /// # Errors
    ///
    /// As [`Beside::keep`]'s; [`Error::Unavailable`] where the value may or may not have been kept;
    /// [`Error::NotBuilt`] when the store has not built the call, which is what a store answers
    /// that does not build it.
    fn keep_over(
        &self,
        space: &Space,
        (signal, about): (Signal, &Id),
        kept: Kept,
        decided: Bookmark,
        read: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        let _ = (space, signal, about, kept, decided, read);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Keeps each of `kept`, a signal's last value over the value read, each as [`Beside::keep_over`]
    /// keeps one, all in one write, so that many cost one commit. Each stands apart: one that moved, or
    /// whose fact did, is not kept and keeps none of the rest out. It says whether every one was kept.
    ///
    /// # Errors
    ///
    /// As [`Beside::keep_over`]'s, of all of them: where it errs, none was kept, but for
    /// [`Error::Unavailable`], where they may have been.
    fn keep_each(
        &self,
        space: &Space,
        kept: Vec<(ValueOver, Kept)>,
        decided: Bookmark,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        let _ = (space, kept, decided);
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Returns a signal's last value, for what it names, or none where none was kept.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what
    /// it holds does not read back; [`Error::NotBuilt`] when the store has not built the call.
    fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send;

    /// Counts a refusal, by its code, its rule and its author, and returns the count after. Its
    /// author is the principal and the seat it named, the scope's owner, or the plane, and never
    /// the capacity or the chain of holds it named; the owner is an author apart from the same
    /// principal at a seat, and the nearest names are not counted by.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn count(
        &self,
        space: &Space,
        refusal: &Refusal,
        author: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send;

    /// Returns the refusals counted for the space, by code: each code that [`Beside::count`]
    /// counted any of, with its counts by every rule and author summed, in the order of the codes'
    /// bytes, a sum past what a `u64` holds held at its most; none where the space counted none.
    /// It writes nothing.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::Unreadable`] when what it
    /// holds does not read back; [`Error::NotBuilt`] when the store has not built the call, which
    /// is what a store answers that does not build it.
    fn refusals(
        &self,
        space: &Space,
    ) -> impl Future<Output = Result<Vec<(Name, u64)>, Error>> + Send {
        let _ = space;
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Keeps the last time the plane could admit anything for the space, in place of the one
    /// before, whatever its time.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] when the time is not below 2^63; [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn keep_last_able(
        &self,
        space: &Space,
        at: Time,
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// Returns the last time the plane could admit anything for the space, or none where none
    /// was kept.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the store does not answer; [`Error::NotBuilt`] when the
    /// store has not built the call.
    fn last_able(&self, space: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send;
}

/// Holds a signal's last value: when it came, what it says, and when what it names next falls
/// due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// When it came.
    pub at: Time,
    /// The bytes the plane wrote of its value.
    pub value: Vec<u8>,
    /// When what it names next falls due, as the kernel decided, or none: the whole next due
    /// time decided there, which moves the fact's own as [`Beside::keep`] says.
    pub due: Option<Time>,
}

/// Says what a keep over what it read did: a pull's turn, or a signal's last value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// It was kept.
    Kept,
    /// What stood was not what was read: nothing was written.
    Moved,
}
