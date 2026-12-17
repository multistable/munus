// SPDX-License-Identifier: Apache-2.0
//! Whether a later release has written the space's store in a spelling this build does not read
//! ([`spell::SPELLING`]), told at a start before anything is written or served, so that a build
//! put back on a store a later one served refuses to start rather than start and fail every read
//! of what it cannot read.
//!
//! It reads what a later release leaves wherever it acts, and nothing that grows with the ledger:
//! the newest entry of the space, which every commit writes in its build's spelling, so that a
//! later release that committed anything leaves its spelling there; every hold, which a take or a
//! release writes; and, for each hold, its open turns, its heartbeat, its door and its card, which
//! a later release keeps beside the ledger, taking no revision, where its runtimes only pulled,
//! beat or opened a door. A cursor is reported only in a turn a pull opened, and a door kept for a
//! task only at a pass that follows a step on that task, so a later release that kept one has left
//! its spelling in an open turn or in the newest entry too. The cost is one read of every hold and
//! four of each: no more as the ledger grows. The newest entry is found by the one before it, at
//! the revision before the head's; the first entry of a generation after a restore has none
//! before it there, and is left to the holds and what is kept beside them.

use kernel::shape::ledger::{Bookmark, Generation, Revision, Signal};
use store::{Anchor, Beside, By, Feed, Followers, Ledger, TurnBy};

use crate::machine::{Failed, Machine};
use crate::spell;

/// The start of every hold's id: the plane makes a hold's id of its kind's word, `hold`, and its
/// number (`answer::made`).
const HELD: &str = "hold-";

/// The cursor before every entry: a feed after it gives the first.
const EMPTY: Bookmark = Bookmark {
    generation: Generation(0),
    revision: Revision(0),
};

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Returns the newest spelling that the space's store holds where it is a later release's,
    /// one this build does not read; none where every one it reads is this build's or an earlier
    /// one's. It writes nothing.
    ///
    /// # Errors
    ///
    /// The store's error where a read fails.
    pub async fn ahead(&self) -> Result<Option<u64>, Failed> {
        let space = &self.setting.space;
        let mut newest = 0;
        let mut seen = |bytes: &[u8]| newest = newest.max(spell::spelled(bytes).unwrap_or(0));
        let holds = (self.store)
            .read(space, By::Begins(HELD.to_owned()))
            .await
            .map_err(Failed::Store)?;
        let head = holds.head;
        let after = match head.revision.0 {
            1 if head.generation.0 <= 1 => Some(EMPTY),
            0 | 1 => None,
            revision => Some(Bookmark {
                generation: head.generation,
                revision: Revision(revision - 1),
            }),
        };
        if let Some(after) = after
            && let Feed::Entries(fed) =
                (self.store.feed(space, after, 1).await).map_err(Failed::Store)?
        {
            for one in &fed {
                seen(&one.written);
            }
        }
        for hold in &holds.rows {
            seen(&hold.written);
            let open = (self.store)
                .turns(space, TurnBy::Open(hold.id.clone()))
                .await
                .map_err(Failed::Store)?;
            for turn in &open.turns {
                seen(&turn.written);
            }
            for signal in [Signal::Heartbeat, Signal::Door, Signal::Card] {
                let kept =
                    (self.store.signal(space, signal, &hold.id).await).map_err(Failed::Store)?;
                if let Some(kept) = &kept {
                    seen(&kept.value);
                }
            }
        }
        Ok((newest > spell::SPELLING).then_some(newest))
    }
}
