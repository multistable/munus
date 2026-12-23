// SPDX-License-Identifier: Apache-2.0
//! A start's reaction to a restore (§1.1; §9, clause 4): the store's era against its anchor's,
//! and the space's head against the anchor's generation and highest revision issued, read with
//! the space's place to write held, so that nothing of this machine writes between.
//!
//! A restore through the store's port begins an era of the whole store and writes nothing to the
//! anchor; the plane records it in each space at that space's next start, as the kernel's
//! `Restore` decides, one generation on and past every revision issued. The start finds one of
//! these:
//!
//! - The store at the anchor's era, the space's head at the anchor's generation and within what
//!   it issued: it serves.
//! - The store at an era past the anchor's: an era begun that the anchor has not taken. The
//!   anchor moves, in one write, to the store's era and each space it holds that has issued a
//!   revision to its next generation; then the start judges again. A space that has issued none
//!   has landed nothing a copy could hold: its generation stays, and it owes nothing.
//! - The store at the anchor's era, the space's head behind the anchor's generation
//!   (`converse::behind`): a restore owed its reaction in this space, whichever start moved the
//!   anchor, and wherever one ended. The reaction lands as one step at the anchor's generation,
//!   past its highest revision issued, which a block reserved ahead moves past the step before it
//!   lands, as for any step. A space with no entry is owed one only past its first generation: at
//!   the first, nothing it issued has landed.
//! - The store's head past the anchor's highest revision issued, or at a generation past the
//!   anchor's: an anchor older than its store ([`Found::AnchorBehind`]). Nothing is written.
//! - The store at an era before the anchor's ([`Found::EraBehind`]). Nothing is written.
//!
//! So a start ended at any point, or two at once, leave a state the next judgement takes again,
//! and each space's reaction is recorded once. A copy put back by hand at the anchor's era is none
//! of these: it is served, and what it lost is issued again (`docs/store.md`, "A store across
//! releases").

use kernel::react::restore::{Restore, Restored};
use kernel::shape::ask::Reacted;
use kernel::shape::ledger::{Bookmark, Generation, Revision};
use store::{Advance, Anchor, Beside, By, Era, Error, Ledger};

use crate::converse::{AGAIN, Conversed, Halt, UNASSERTED, behind, overtaken};
use crate::machine::{Failed, Machine, Writing};

/// What a start found of its store against its anchor, and did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The store stands as its anchor says, or the anchor holds no generation of the space, which
    /// its making then gives it: nothing was owed, and nothing was written.
    Standing,
    /// A restore was owed its reaction, which landed: the space's head after it, and what it
    /// recorded.
    Reacted {
        /// The space's head after the reaction.
        at: Bookmark,
        /// What the kernel's `Restore` recorded: the restore's own entry and the end of each live
        /// hold, with each fact they move.
        recorded: Box<Reacted>,
    },
    /// The store's head is past what its anchor holds: nothing was written.
    AnchorBehind {
        /// The space's head in the store.
        head: Bookmark,
        /// The anchor's generation of the space, and its highest revision issued.
        anchored: Bookmark,
    },
    /// The store is at an era before its anchor's: nothing was written.
    EraBehind {
        /// The store's era.
        store: Era,
        /// The anchor's era.
        anchor: Era,
    },
}

/// What a start owes its store, judged from the eras and the heads alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Judged {
    /// Nothing.
    Standing,
    /// The anchor's move to the store's era, and of each space it holds that has issued a
    /// revision to its next generation.
    Begun,
    /// A reaction, at the anchor's generation.
    Owed,
    /// The anchor is older than the store.
    AnchorBehind,
    /// The store is older than its anchor's era.
    EraBehind,
}

/// Judges a store at the era `store` whose space's head is `head`, beside an anchor at the era
/// `anchor` that holds the generation and the highest revision issued `anchored`.
fn judged(store: Era, head: Bookmark, anchor: Era, anchored: Bookmark) -> Judged {
    if store < anchor {
        return Judged::EraBehind;
    }
    if head.revision > anchored.revision || head.generation > anchored.generation {
        return Judged::AnchorBehind;
    }
    if store > anchor {
        return Judged::Begun;
    }
    if behind(head, anchored.generation) {
        Judged::Owed
    } else {
        Judged::Standing
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Compares its store with its anchor, as a start does before it serves, and records a restore
    /// owed its reaction: where the store's era is past the anchor's, the anchor moved to it and
    /// each space it holds that has issued a revision to its next generation; then, where the
    /// space's head is behind the anchor's generation, the kernel's `Restore` committed as one
    /// step. It holds the space's place to write throughout. Where the anchor moves, or another
    /// writer moves the head or the anchor first, it judges again.
    ///
    /// # Errors
    ///
    /// The store's error where the store or the anchor cannot be read or refuses a call, and
    /// unsure where the reaction's commit was made and not answered; not built where the kernel
    /// stops at what it has not built; a fault where its answers do not fit together. Each leaves
    /// a state the next start judges again.
    pub async fn restored(&self) -> Result<Found, Failed> {
        let writing = self.writing().await;
        for _ in 0..AGAIN {
            match self.judge(&writing).await {
                Ok(Some(found)) => return Ok(found),
                Ok(None) | Err(Halt::Moved | Halt::Failed(Failed::Store(Error::AdvanceBehind))) => {
                    self.forget(&writing);
                }
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Judges the store against its anchor once, and does what is owed: none where the anchor
    /// moved to the store's era, which is judged again.
    async fn judge(&self, writing: &Writing<'_>) -> Result<Option<Found>, Halt> {
        let space = &self.setting.space;
        let anchored = self.anchor.read().await?;
        let Some(generation) = anchored.generations.get(space).copied() else {
            return Ok(Some(Found::Standing));
        };
        let issued = (anchored.issued.get(space).copied()).unwrap_or(Revision(0));
        let read = self.store.read(space, By::Facts(Vec::new())).await?;
        let held = Bookmark {
            generation,
            revision: issued,
        };
        match judged(read.era, read.head, anchored.era, held) {
            Judged::Standing => Ok(Some(Found::Standing)),
            Judged::AnchorBehind => Ok(Some(Found::AnchorBehind {
                head: read.head,
                anchored: held,
            })),
            Judged::EraBehind => Ok(Some(Found::EraBehind {
                store: read.era,
                anchor: anchored.era,
            })),
            Judged::Begun => {
                // A space that issued no revision has landed nothing a copy could hold: its
                // generation stays, and its start records no restore.
                let begun = Advance {
                    era: Some(read.era),
                    generations: (anchored.generations.iter())
                        .filter(|(space, _)| anchored.issued.get(*space) > Some(&Revision(0)))
                        .map(|(space, at)| (space.clone(), Generation(at.0.saturating_add(1))))
                        .collect(),
                    ..Advance::default()
                };
                self.anchor.advance(begun).await?;
                Ok(None)
            }
            Judged::Owed => {
                self.forget(writing);
                let restored = Restored {
                    space: space.clone(),
                    issued: Bookmark {
                        generation: Generation(generation.0.saturating_sub(1)),
                        revision: issued,
                    },
                };
                let (at, recorded) = self.reaction(writing, &restored).await?;
                Ok(Some(Found::Reacted {
                    at,
                    recorded: Box::new(recorded),
                }))
            }
        }
    }

    /// Converses with the kernel's `Restore` over `restored` at the store's time, and lands what
    /// it records as one step: the head after it, and what it recorded.
    async fn reaction(
        &self,
        writing: &Writing<'_>,
        restored: &Restored,
    ) -> Result<(Bookmark, Reacted), Halt> {
        let now = self.store.time().await?;
        let owner = &self.setting.owner;
        let mut asking = self.asking(owner, &UNASSERTED, now).await?;
        // The reaction alone reads a head behind the anchor's generation: the one the restore left.
        asking.generation = None;
        match (self.converse_over::<Restore>(restored, asking)).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                let step = self.reacted(&output, &mut asking, &known).await?;
                let at = self.landing(writing, &asking, step).await?;
                Ok((at, output))
            }
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }
}

#[cfg(test)]
mod tests;
