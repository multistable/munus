// SPDX-License-Identifier: Apache-2.0
//! Each custody a task has had, as the wire carries it (`wire::CustodySeen`; §4.5, §13): what the
//! task keeps of each, and when each was first shown, which the kernel works out
//! (`saying::custody::had`) of the turns that ever fetched the task and of the ledger's entries at the
//! revisions their pulls saw, read from the space's feed. When a pull was made is the turn's own to
//! keep; which custody it is under is stored nowhere, and is worked out here at each read.
//!
//! The turns, the entries and the task itself are read at one head. The task as its reader was shown
//! it may be of an earlier one, and then has the first of the same custodies: a task's custodies are
//! only ever added to.

use kernel::saying::custody::had::{self, Kept, Pull, Seen};
use kernel::saying::task;
use kernel::shape::ledger::{Bookmark, Entry, Generation, Revision, Time};
use kernel::shape::parties::Principal;
use kernel::shape::task::{Changed, Task};
use store::{Anchor, Beside, Fed, Feed, Followers, Ledger};
use wire::{CustodyEnd, CustodySeen, Natural, Open};

use crate::converse::{AGAIN, Asking, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::speak::message::{spelled, text};
use crate::spell;

/// How many entries of the feed are read at a time, of the rest of one second.
const PAGE: usize = 100;

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Returns each custody `found` has had, oldest first, read as `acting`.
    ///
    /// # Errors
    ///
    /// A fault, where a pull saw a revision at which the ledger holds no entry; and the store's
    /// error, where a call fails, its `unavailable` where the head moves under 64 reads in a row.
    pub(super) async fn custodies_of(
        &self,
        acting: &Principal,
        found: &Task,
    ) -> Result<Vec<CustodySeen>, Failed> {
        if had::custodies(found, &[]).is_empty() {
            return Ok(Vec::new());
        }
        for _ in 0..AGAIN {
            match self.custodies_once(acting, found).await {
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
                Ok(custodies) => return Ok(custodies),
            }
        }
        Err(overtaken())
    }

    /// Returns each custody `found` has had, in a conversation of its own.
    async fn custodies_once(
        &self,
        acting: &Principal,
        found: &Task,
    ) -> Result<Vec<CustodySeen>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        self.custodies_in(&mut asking, found).await
    }

    /// Returns each custody `found` has had, oldest first, read in the conversation `asking` reads
    /// at.
    pub(super) async fn custodies_in(
        &self,
        asking: &mut Asking<'_>,
        found: &Task,
    ) -> Result<Vec<CustodySeen>, Halt> {
        let id = task::id(found);
        let turns = self.ever_fetched(asking, id).await?;
        let mut shown = Vec::new();
        if !turns.is_empty()
            && let Some(stands) = self.fact(asking, id).await?.as_ref().and_then(task::of)
        {
            let mut pulls = Vec::new();
            for pull in had::pulls(stands, &turns) {
                let seen = self.seen_by(asking, stands, pull).await?;
                pulls.push((pull, seen));
                if had::settled(stands, seen) {
                    break;
                }
            }
            shown = had::shown(stands, &pulls);
        }
        let custodies = had::custodies(found, &shown);
        Ok((custodies.iter().map(custody_seen)).collect::<Result<_, _>>()?)
    }

    /// Returns what the ledger says of the entry that `pull`, a pull of `found`, saw: when it was
    /// made, and how many custodies back it steps. Where the task was taken in that entry's second,
    /// the ledger is read on to the end of that second, and each later take that began a custody of
    /// the task steps one custody back.
    async fn seen_by(
        &self,
        asking: &mut Asking<'_>,
        found: &Task,
        pull: Pull,
    ) -> Result<Seen, Halt> {
        let (_, head) = self.pinned(asking).await?;
        let (at, entry) = self.entry_at(pull.revision, head).await?;
        let mut seen = Seen {
            made: entry.time,
            later: 0,
        };
        if had::shared(found, entry.time) {
            seen.later = self.taken_later(found, (at, entry.time), head).await?;
        }
        Ok(seen)
    }

    /// Returns the entry at the `revision` a pull saw, with its place. The feed starts after an
    /// entry it is given, and gives none after a place that names none: here the one before, which is
    /// of the same generation, since a pull is made under a registration taken in its own, and a
    /// restore's entry, a generation's first, ends every one before it (§9, clause 4). A restore
    /// jumps past every revision made, so a revision names one entry, whose generation is looked for
    /// from that of `head` down.
    async fn entry_at(
        &self,
        revision: Revision,
        head: Bookmark,
    ) -> Result<(Bookmark, Entry), Halt> {
        for generation in (0..=head.generation.0).rev().map(Generation) {
            let before = Bookmark {
                generation,
                revision: Revision(revision.0.saturating_sub(1)),
            };
            if let Feed::Entries(fed) = (self.store).feed(&self.setting.space, before, 1).await?
                && let Some(one) = fed.first().filter(|one| one.at.revision == revision)
            {
                return Ok((one.at, entry(one)?));
            }
        }
        Err(Halt::fault(format!(
            "a pull saw the revision {}, and the ledger holds no entry there",
            revision.0
        )))
    }

    /// Returns how many takes that began a custody of `found` the ledger holds after `at` and
    /// through `head`, in the second `at` was made in.
    async fn taken_later(
        &self,
        found: &Task,
        (mut at, second): (Bookmark, Time),
        head: Bookmark,
    ) -> Result<usize, Halt> {
        let mut later: usize = 0;
        loop {
            let Feed::Entries(page) = (self.store).feed(&self.setting.space, at, PAGE).await?
            else {
                return Err(Halt::Moved);
            };
            for one in &page {
                let entry = entry(one)?;
                if one.at > head || entry.time != second {
                    return Ok(later);
                }
                later = later.saturating_add(usize::from(had::began(found, &entry)));
                at = one.at;
            }
            if page.is_empty() {
                return Ok(later);
            }
        }
    }
}

/// Returns the entry the feed gave as `one`.
fn entry(one: &Fed) -> Result<Entry, Halt> {
    spell::read_entry(&one.written).map_err(|unread| Halt::fault(unread.0))
}

/// Returns a custody in the wire's words.
fn custody_seen(kept: &Kept) -> Result<CustodySeen, Failed> {
    let at = |at: Time| Natural::from(at.0);
    let taken = (kept.taken)
        .ok_or_else(|| Failed::Fault("a custody that keeps no time of its take".to_owned()))?;
    let mut seen = CustodySeen::new(text(&spelled(&kept.seat))?, at(taken));
    seen.handed_at = kept.handed.map(at);
    seen.shown_at = kept.shown.map(at);
    if let Some((how, ended)) = kept.ended {
        seen.ended = Some(Open::Known(match how {
            Changed::Released => CustodyEnd::Released,
            Changed::Transferred => CustodyEnd::Transferred,
            Changed::Returned => CustodyEnd::Returned,
            Changed::TakenBack => CustodyEnd::TakenBack,
            Changed::Ended => CustodyEnd::Ended,
        }));
        seen.ended_at = Some(at(ended));
    }
    Ok(seen)
}
