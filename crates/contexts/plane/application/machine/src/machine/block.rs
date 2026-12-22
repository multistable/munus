// SPDX-License-Identifier: Apache-2.0
//! The anchor by blocks (§1.1; §9, clause 3): the machine reserves ids and revisions a block
//! ahead, and writes its anchor only before a step that would pass what it reserved, so that the
//! anchor is written once a block and not once a step.
//!
//! A **mark** is a value of the anchor as the machine holds it written: a count of made ids, or the
//! highest revision issued. A **block** is [`BLOCK`] ids of a kind, or revisions: one write of the
//! anchor moves a mark to the block holding the last a step uses.
//!
//! The machine holds in memory what it last read of its anchor or advanced it to, the marks, and
//! the ids of each kind it made below them. A conversation reads those in place of the anchor,
//! which is read only where the machine holds none: at its first conversation, at the first after
//! the space is made, and at the first after an advance that failed, refused or unanswered. A landing claims the ids its conversation handed; where the step would
//! make an id past a count's mark, or land past the highest revision issued, the anchor is
//! advanced in one write that moves each such value a block ahead, the block holding the last
//! id or revision used and those after it, and the step is committed only once the anchor answers.
//! So the anchor is written before the first step after a start that makes an id of a kind, before
//! each step that makes an id past its count or lands past the highest revision issued, and never
//! on a read.
//!
//! A write holds the space's one place to write (`Machine::writers`) from before its conversation
//! until its commit is answered, and the making of the space from before its read of the anchor
//! until its advance is answered, so in this process no write moves the reservation under another.
//! The claim, and the drop of the reservation, take the place held, [`Writing`], which only
//! [`Machine::writing`] makes, so a write that does not hold it does not compile: that, and no
//! check of the counts read or of the loads at the claim, is what keeps two landings of one machine
//! from one id.
//!
//! A loaded mark is spent: what a load reads of the anchor is taken as used up to each count's
//! mark, since another writer, or this one before its stop, may
//! have made any id below it; so the ids of a kind go on past the mark, and none is made twice. An
//! advance names each count first at one past the mark held here, which the anchor refuses where
//! another writer passed that mark, and then at its new mark, so that no two writers reserve the
//! same ids.

use std::collections::BTreeMap;
use std::sync::{MutexGuard, PoisonError};

use tokio::sync::MutexGuard as Held;

use kernel::shape::ledger::{Name, Revision, Space};
use store::{Advance, Anchor, Anchored, Count, Error, Step};

use crate::machine::Machine;

/// How many ids of each kind, and how many revisions, one write of the anchor reserves, counted
/// from the last a step uses: a block. A start makes no id at or below the marks its anchor holds,
/// so it skips fewer than a block of each kind.
pub const BLOCK: u64 = 64;

/// Returns the mark a block ahead of `last`: the block holds `last` and the ids, or the
/// revisions, after it.
const fn ahead_of(last: u64) -> u64 {
    last.saturating_add(BLOCK - 1)
}

/// What a machine holds of its anchor: its reservation, none before the first conversation, after
/// the space is made and after an advance that failed.
#[derive(Debug)]
pub(crate) struct Reserved {
    /// The reservation, where there is one.
    reservation: Option<Reservation>,
}

/// The anchor as a machine last read or advanced it, and the ids it made below its marks.
#[derive(Clone, Debug)]
struct Reservation {
    /// What the anchor held at the load, each value this machine advanced since at its mark.
    marks: Anchored,
    /// The ids of each kind made in the space, by the kind's word: at a load, its mark.
    used: BTreeMap<Name, u64>,
}

impl Reserved {
    /// Returns what a machine holds before it read its anchor: nothing.
    pub(crate) const fn new() -> Self {
        Self { reservation: None }
    }
}

impl Reservation {
    /// Returns the reservation of what an anchor held, `anchored`: each count of `space` used up to
    /// its mark.
    fn loaded(anchored: Anchored, space: &Space) -> Self {
        let used = (anchored.counts.iter())
            .filter(|((of, _), _)| of == space)
            .map(|((_, word), count)| (word.clone(), *count))
            .collect();
        Self {
            marks: anchored,
            used,
        }
    }

    /// Returns the anchor as a conversation in `space` reads it: each count at the ids used.
    fn read(&self, space: &Space) -> Anchored {
        let mut read = self.marks.clone();
        for (word, used) in &self.used {
            read.counts.insert((space.clone(), word.clone()), *used);
        }
        read
    }

    /// Returns the mark of the count of `word` in `space`.
    fn mark(&self, space: &Space, word: &Name) -> u64 {
        (self.marks.counts)
            .get(&(space.clone(), word.clone()))
            .copied()
            .unwrap_or_default()
    }

    /// Returns whether a step in `space` whose last revision is `last` passes a mark: an id used
    /// past its count's, or `last` past the highest revision issued.
    fn passes(&self, space: &Space, last: Option<Revision>) -> bool {
        let issued = (self.marks.issued.get(space).copied()).unwrap_or(Revision(0));
        (self.used.iter()).any(|(word, used)| *used > self.mark(space, word))
            || last.is_some_and(|last| last > issued)
    }

    /// Returns the advance the anchor takes before a step in `space` whose last revision is `last`
    /// lands: each count whose ids used pass its mark, a block ahead of them, named first one past
    /// its mark, which the anchor refuses where another writer passed it; and the highest revision
    /// issued a block ahead of `last`, where that passes its mark.
    fn ahead(&self, space: &Space, last: Option<Revision>) -> Advance {
        let mut counts = Vec::new();
        for (word, used) in &self.used {
            let mark = self.mark(space, word);
            if *used <= mark {
                continue;
            }
            let to = ahead_of(*used);
            let count = |next| Count {
                space: space.clone(),
                kind: word.clone(),
                next,
            };
            if mark.saturating_add(1) < to {
                counts.push(count(mark.saturating_add(1)));
            }
            counts.push(count(to));
        }
        let stands = (self.marks.issued.get(space).copied()).unwrap_or(Revision(0));
        let issued = (last.map(|last| Revision(ahead_of(last.0))))
            .filter(|to| *to > stands)
            .map(|to| (space.clone(), to))
            .into_iter()
            .collect();
        Advance {
            era: None,
            generations: Vec::new(),
            counts,
            issued,
        }
    }

    /// Holds each value `advance` moved the anchor to as its mark.
    fn marked(&mut self, advance: &Advance) {
        for count in &advance.counts {
            (self.marks.counts).insert((count.space.clone(), count.kind.clone()), count.next);
        }
        for (space, issued) in &advance.issued {
            self.marks.issued.insert(space.clone(), *issued);
        }
    }
}

/// Why a landing goes no further than its claim: another landing of this machine claimed its ids,
/// or another writer passed a mark, so the head has moved or will; or the anchor failed.
#[derive(Debug)]
pub(crate) enum Unreserved {
    /// The ids or the marks the conversation read have moved.
    Moved,
    /// The anchor's error.
    Anchor(Error),
}

/// The space's place to write, held until it is dropped: what a claim of ids takes, so that only a
/// write that holds it claims any. Only [`Machine::writing`] makes one.
pub(crate) struct Writing<'a> {
    /// The place, held.
    _held: Held<'a, ()>,
}

impl<S, A> Machine<S, A> {
    /// Waits for the space's place to write, first come first served, and holds it until what it
    /// answers is dropped; a caller dropped while it waits leaves its place.
    pub(crate) async fn writing(&self) -> Writing<'_> {
        Writing {
            _held: self.writers.lock().await,
        }
    }
}

impl<S, A: Anchor> Machine<S, A> {
    /// Returns the anchor as a conversation reads it: the era and the generations as held, the
    /// highest revision issued at its mark, and each count at the ids made; read from the anchor
    /// where the machine holds no reservation.
    ///
    /// # Errors
    ///
    /// The anchor's error, where it is read and cannot be.
    pub(crate) async fn anchored(&self) -> Result<Anchored, Error> {
        let space = &self.setting.space;
        let held =
            (self.reserved().reservation.as_ref()).map(|reservation| reservation.read(space));
        if let Some(read) = held {
            return Ok(read);
        }
        let anchored = self.anchor.read().await?;
        let mut reserved = self.reserved();
        let reservation =
            (reserved.reservation).get_or_insert_with(|| Reservation::loaded(anchored, space));
        Ok(reservation.read(space))
    }

    /// Claims the most ids of each kind `handed`, each past the count `read` says the conversation
    /// read, and advances the anchor before `step` lands where it passes a mark. It takes the
    /// space's place to write, held (`writing`), so no other landing of this machine claims ids or
    /// drops the reservation between the conversation and the claim.
    ///
    /// # Errors
    ///
    /// [`Unreserved::Moved`] where the reservation was dropped, or another writer passed a mark;
    /// and the anchor's error. An advance that fails drops the reservation, which the next
    /// conversation loads again.
    pub(crate) async fn reserving(
        &self,
        writing: &Writing<'_>,
        handed: &BTreeMap<Name, u32>,
        read: impl Fn(&Name) -> u64,
        step: &Step,
    ) -> Result<(), Unreserved> {
        let Some(advance) = self.claimed(handed, read, step)? else {
            return Ok(());
        };
        if let Err(error) = self.anchor.advance(advance.clone()).await {
            self.forget(writing);
            // Another writer moved the anchor past what this advance names: its step landed or
            // is landing, so the head has moved, or will, under this decision.
            return Err(if error == Error::AdvanceBehind {
                Unreserved::Moved
            } else {
                Unreserved::Anchor(error)
            });
        }
        if let Some(reservation) = self.reserved().reservation.as_mut() {
            reservation.marked(&advance);
        }
        Ok(())
    }

    /// Claims the most ids of each kind `handed`, each past the count `read` says, and returns
    /// the advance `step` needs before it lands, where it passes a mark.
    fn claimed(
        &self,
        handed: &BTreeMap<Name, u32>,
        read: impl Fn(&Name) -> u64,
        step: &Step,
    ) -> Result<Option<Advance>, Unreserved> {
        let space = &self.setting.space;
        let mut reserved = self.reserved();
        let Some(reservation) = reserved.reservation.as_mut() else {
            return Err(Unreserved::Moved);
        };
        let claimed = (handed.iter())
            .map(|(word, most)| (word.clone(), read(word).saturating_add(u64::from(*most))));
        reservation.used.extend(claimed);
        let last = step.entries.last().map(|last| last.at.revision);
        Ok((reservation.passes(space, last)).then(|| reservation.ahead(space, last)))
    }

    /// Drops the reservation, so that the next conversation loads the anchor again: only a holder
    /// of the place to write, so that no load comes between a claim and its advance.
    pub(crate) fn forget(&self, _writing: &Writing<'_>) {
        self.reserved().reservation = None;
    }

    /// Returns what the machine holds of its anchor, locked.
    fn reserved(&self) -> MutexGuard<'_, Reserved> {
        self.reserved.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
