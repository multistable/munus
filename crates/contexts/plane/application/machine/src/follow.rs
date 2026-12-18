// SPDX-License-Identifier: Apache-2.0
//! Following a space's ledger as it is committed, for the waits held on it in this process
//! ([`Machine::wait`]); and the one seam by which a host nudges what follows and the courier's
//! loop and keeps their time, [`Nudge`], so that the machine holds no runtime.
//!
//! The machine nudges its space once for each step it lands, after the store answers the commit.
//! Each nudge reaches two listeners, each with its own last look: the space's follower, and the
//! courier's loop across the spaces ([`crate::courier::run`]); neither takes the other's.
//! [`follow`] is the loop of the space's one follower: it waits for a nudge, or for the
//! time it gives, which is at most [`EVERY`] after it began to wait, or a wait's deadline if that
//! comes first, a wait held while it waits among them; then it reads the space's feed on from the
//! last entry it read through ([`store::Followers::feed`]) until a page is empty, and wakes only
//! the waits on a fact that an entry names among its effects, those on a seat within whose region
//! a task the entry names now waits (one read of the facts it names, while any wait on a seat is
//! held), and those whose deadline has come.
//! So a lost nudge, or a step another process landed, is found by the next read at the interval,
//! an ending is late by at most one interval, and a deadline by no more than the seam's wake.
//!
//! The follower keeps its place in memory alone and saves none: it starts at the space's head, at
//! its first read and after a failure or a feed whose place is too old, as after a restore, and it
//! then wakes every wait it holds, each to read once again. A follower that fails wakes them too,
//! so that a wait whose store does not answer answers that failure, never "not ended" on a
//! position it cannot read, and is never held past its deadline.
//!
//! [`tell`] is another follower of the same feed, for a host's log, on a place of its own.

mod landed;

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;

use kernel::shape::ledger::{Bookmark, Entry, Id, Space, Time};
use store::{Anchor, Beside, By, Fed, Feed, Followers, Ledger};

use crate::machine::{Failed, Machine, Nudger};
use crate::spell;

pub use landed::{Through, tell};

/// The longest a follower waits without reading its feed: the bound of the periodic read that
/// finds what a lost nudge would have told, in the store's seconds. A host may end each wait
/// sooner, by a jitter of its own, and never later.
pub const EVERY: Time = Time(10);

/// The most entries one read of the feed asks for.
const PAGE: usize = 64;

/// The seam by which a host nudges the follower of a space and the courier's loop, and keeps their
/// time, so that the machine holds no runtime: the host implements it, and the tests a fake with a
/// clock they move. A machine is given it by [`Machine::nudging`], and [`follow`] and
/// [`crate::courier::run`] the same seam.
///
/// It keeps one last look for each listener: the follower of each space, and the loop across the
/// spaces. A nudge is kept for each until it looks, so that the one taking it leaves it for the
/// other. A host that tells its log what lands ([`tell`]) nudges that loop with the space's
/// follower, by a listener of its own.
pub trait Nudge {
    /// Nudges the follower of `space` and the courier's loop: the machine landed a step there. It
    /// returns at once; a nudge given while a listener does not wait is kept for its next wait.
    fn nudge(&self, space: &Space);

    /// Returns once the follower of `space` has been nudged since the last return for it, or once
    /// the store's time has reached `by`, whichever comes first; it may return sooner, never later.
    fn nudged(&self, space: &Space, by: Time) -> impl Future<Output = ()> + Send;

    /// Returns once any space has been nudged since the last return of this call, or once the
    /// store's time has reached `by`, whichever comes first; it may return sooner, never later.
    /// It is the courier's loop's ([`crate::courier::run`]), and takes no nudge from a follower:
    /// a nudge it returns for is still the follower's of its space, and the other way round.
    fn nudged_any(&self, by: Time) -> impl Future<Output = ()> + Send;
}

impl<S, A> Machine<S, A> {
    /// Returns the same machine, which nudges its space through `nudge` for each step it lands,
    /// so that [`follow`] over the same seam wakes the waits on it.
    #[must_use]
    pub fn nudging<N: Nudge + Send + Sync + 'static>(mut self, nudge: N) -> Self {
        self.nudger = Nudger(Some(Arc::new(move |space: &Space| nudge.nudge(space))));
        self
    }
}

/// Follows the ledger of the space `machine` serves, for the waits held on it, for as long as its
/// caller polls it: at each nudge of `nudge`, and at least every [`EVERY`], it wakes the waits
/// whose deadline has come and reads the feed on, waking each wait on a fact an entry names. It
/// writes nothing.
///
/// # Errors
///
/// It returns only where a call of the store fails, or an entry of the feed does not read back or
/// is not after the one read before it, with that failure. Its place is then forgotten, so that a
/// call again starts at the head, and every wait held is woken to read again: one whose store
/// does not answer answers that failure then, and is never held past its deadline for want of a
/// follower.
pub async fn follow<S: Ledger + Beside + Followers, A: Anchor, N: Nudge>(
    machine: &Machine<S, A>,
    nudge: &N,
) -> Failed {
    loop {
        if let Err(failed) = machine.followed(nudge).await {
            machine.follower.forget();
            return failed;
        }
    }
}

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Wakes the waits whose deadline has come, waits once for a nudge, the time, or a wait held
    /// meanwhile whose deadline comes before that time, then wakes those whose deadline came
    /// meanwhile, and reads the feed on: a deadline that comes while it reads is woken at the start
    /// of the next round, never left out of the time it waits for.
    async fn followed(&self, nudge: &impl Nudge) -> Result<(), Failed> {
        let now = self.store.time().await.map_err(Failed::Store)?;
        self.follower.reached(now);
        let by = (self.follower).waiting(now, Time(now.0.saturating_add(EVERY.0)));
        let mut nudged = pin!(nudge.nudged(&self.setting.space, by));
        let mut sooner = pin!(self.follower.sooner());
        poll_fn(|context| {
            if nudged.as_mut().poll(context).is_ready() || sooner.as_mut().poll(context).is_ready()
            {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
        self.follower.waited();
        let now = self.store.time().await.map_err(Failed::Store)?;
        self.follower.reached(now);
        self.read_on().await
    }

    /// Reads the space's feed on from the last entry read through, page by page until a page is
    /// empty, since the port promises no page full, waking the waits on each fact an entry names;
    /// or starts at the head where it has read nothing or its place is too old.
    async fn read_on(&self) -> Result<(), Failed> {
        let Some(mut through) = self.follower.through() else {
            return self.at_the_head().await;
        };
        loop {
            let Some(fed) = self.fed(through).await? else {
                return self.at_the_head().await;
            };
            if fed.is_empty() {
                return Ok(());
            }
            for one in &fed {
                let entry = after(through, one)?;
                let named: Vec<&Id> = entry.effects.iter().map(|effect| &effect.fact).collect();
                self.follower.named(&named);
                let seats = self.follower.seats();
                if !seats.is_empty() {
                    let named = named.into_iter().cloned().collect();
                    self.follower
                        .seated(&self.seats_waited_at(named, &seats).await?);
                }
                through = one.at;
                self.follower.read_through(through);
            }
        }
    }

    /// Starts at the space's head and wakes every wait held.
    async fn at_the_head(&self) -> Result<(), Failed> {
        self.follower.started(self.newest().await?);
        Ok(())
    }

    /// Returns the next page of the space's feed after `through`; none where that place is too old
    /// for it.
    async fn fed(&self, through: Bookmark) -> Result<Option<Vec<Fed>>, Failed> {
        match self.store.feed(&self.setting.space, through, PAGE).await {
            Ok(Feed::Entries(fed)) => Ok(Some(fed)),
            Ok(Feed::TooOld) => Ok(None),
            Err(error) => Err(Failed::Store(error)),
        }
    }

    /// Returns the space's head, as its read of no fact says it.
    async fn newest(&self) -> Result<Bookmark, Failed> {
        let read = (self.store)
            .read(&self.setting.space, By::Facts(Vec::new()))
            .await
            .map_err(Failed::Store)?;
        Ok(read.head)
    }
}

/// Returns the entry the feed gave as `one` after `through`.
///
/// # Errors
///
/// A fault, where it is not after `through` or does not read back.
fn after(through: Bookmark, one: &Fed) -> Result<Entry, Failed> {
    if one.at <= through {
        return Err(Failed::Fault(format!(
            "the feed gave the entry at {} of generation {} after {} of {}, which is not after it",
            one.at.revision.0, one.at.generation.0, through.revision.0, through.generation.0
        )));
    }
    spell::read_entry(&one.written).map_err(|unread| Failed::Fault(unread.0))
}
