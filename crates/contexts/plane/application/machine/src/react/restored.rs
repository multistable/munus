// SPDX-License-Identifier: Apache-2.0
//! A start's reaction to a restore (§1.1; §9, clause 4): the store's era against its anchor's,
//! and the space's head against the anchor's generation and highest revision issued, read with
//! the space's place to write held, so that nothing of this machine writes between.
//!
//! A restore through the store's port begins an era and writes nothing to the anchor; the plane
//! records it at the next start, as the kernel's `Restore` decides, one generation on and past
//! every revision issued. The start finds one of these:
//!
//! - The store at the anchor's era, its head within what the anchor holds: it serves.
//! - The store at an era past the anchor's: a restore owed its reaction. The anchor moves, in
//!   one write, to the store's era and to the space's next generation; then the reaction lands as
//!   one step, past the anchor's highest revision issued, which a block reserved ahead moves past
//!   the step before it lands, as for any step.
//! - The store at the anchor's era, its head at a generation before the anchor's, or none, the
//!   anchor having issued revisions: a reaction whose anchor moved and whose step did not land, as
//!   a start ended between the two writes leaves it. The reaction lands at the anchor's
//!   generation, past its highest revision issued.
//! - The store's head past the anchor's highest revision issued, or at a generation past the
//!   anchor's: an anchor older than its store ([`Found::AnchorBehind`]). Nothing is written.
//! - The store at an era before the anchor's: a copy older than the last restore put back by
//!   hand ([`Found::EraBehind`]). Nothing is written.
//!
//! So a start ended at any point leaves a state the next start reacts to again, and the reaction
//! is recorded once. A copy put back by hand at the anchor's era is none of these: it is served,
//! and what it lost is issued again (`docs/store.md`, "A store across releases").

use kernel::react::restore::{Restore, Restored};
use kernel::shape::ledger::{Bookmark, Generation, Revision};
use store::{Advance, Anchor, Beside, By, Era, Error, Ledger};

use crate::converse::{AGAIN, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine, Writing};

/// What a start found of its store against its anchor, and did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The store stands as its anchor says, or the anchor holds no generation of the space, which
    /// its making then gives it: nothing was owed, and nothing was written.
    Standing,
    /// A restore was owed its reaction, which landed: the space's head after it.
    Reacted {
        /// The space's head after the reaction.
        at: Bookmark,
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
    /// A reaction, at the generation given.
    Owed(Generation),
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
        return Judged::Owed(Generation(anchored.generation.0.saturating_add(1)));
    }
    // At the anchor's era, a head behind the anchor's generation is a reaction whose anchor moved
    // and whose step did not land. A space with no entry is one only where an era began and the
    // anchor issued revisions: a new space, at the first era, has issued none that landed.
    let behind = if head.revision == Revision(0) {
        anchor > Era(0) && anchored.revision > Revision(0)
    } else {
        head.generation < anchored.generation
    };
    if behind {
        Judged::Owed(anchored.generation)
    } else {
        Judged::Standing
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Compares its store with its anchor, as a start does before it serves, and records a restore
    /// owed its reaction: the anchor moved to the store's era and the space's next generation,
    /// then the kernel's `Restore` committed as one step. It holds the space's place to write
    /// throughout. Where another writer moves the head or the anchor first, it judges again.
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
                Ok(found) => return Ok(found),
                Err(Halt::Moved | Halt::Failed(Failed::Store(Error::AdvanceBehind))) => {
                    self.forget(&writing);
                }
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Judges the store against its anchor once, and does what is owed.
    async fn judge(&self, writing: &Writing<'_>) -> Result<Found, Halt> {
        let space = &self.setting.space;
        let anchored = self.anchor.read().await?;
        let Some(generation) = anchored.generations.get(space).copied() else {
            return Ok(Found::Standing);
        };
        let issued = (anchored.issued.get(space).copied()).unwrap_or(Revision(0));
        let read = self.store.read(space, By::Facts(Vec::new())).await?;
        let held = Bookmark {
            generation,
            revision: issued,
        };
        match judged(read.era, read.head, anchored.era, held) {
            Judged::Standing => Ok(Found::Standing),
            Judged::AnchorBehind => Ok(Found::AnchorBehind {
                head: read.head,
                anchored: held,
            }),
            Judged::EraBehind => Ok(Found::EraBehind {
                store: read.era,
                anchor: anchored.era,
            }),
            Judged::Owed(at) => {
                let advance = Advance {
                    era: (read.era > anchored.era).then_some(read.era),
                    generations: (at > generation)
                        .then(|| (space.clone(), at))
                        .into_iter()
                        .collect(),
                    ..Advance::default()
                };
                if advance != Advance::default() {
                    self.anchor.advance(advance).await?;
                }
                self.forget(writing);
                let restored = Restored {
                    space: space.clone(),
                    issued: Bookmark {
                        generation: Generation(at.0.saturating_sub(1)),
                        revision: issued,
                    },
                };
                let at = self.reaction(writing, &restored).await?;
                Ok(Found::Reacted { at })
            }
        }
    }

    /// Converses with the kernel's `Restore` over `restored` at the store's time, and lands what
    /// it records as one step.
    async fn reaction(&self, writing: &Writing<'_>, restored: &Restored) -> Result<Bookmark, Halt> {
        let now = self.store.time().await?;
        let owner = &self.setting.owner;
        match (self.converse::<Restore>(restored, owner, &UNASSERTED, now)).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                let step = self.reacted(&output, &mut asking, &known).await?;
                self.landing(writing, &asking, step).await
            }
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }
}

#[cfg(test)]
mod tests;
