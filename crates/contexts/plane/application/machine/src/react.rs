// SPDX-License-Identifier: Apache-2.0
//! The courier's pass through the store (§8.2): the store's time, a conversation with the kernel's
//! `React` over the space read by its due time at one head, and what it records committed as one
//! step, with what it moved at doors beside its facts (`spell::door`). The machine decides
//! nothing: what has fallen due, in what order and to what end, is the kernel's; the pass reads
//! the space's due list through the ledger at the head it pins ([`store::By::Due`]), and the
//! store's list across the spaces ([`store::Courier::due`]) is what a loop of passes reads to find
//! the spaces it passes over.
//!
//! The pass acts for no principal: its conversation is read as the space's owner, whom no
//! question of `React` asks after.

use kernel::react::React;
use kernel::shape::ask::{Answers, Reacted};
use kernel::shape::hand::{Ended, Hands};
use kernel::shape::ledger::{Bookmark, Id};
use store::{Anchor, Beside, By, Ledger, Step};

use crate::admit::step::{not_built, recorded, rests};
use crate::converse::{AGAIN, Asking, Conversed, Halt, ROUNDS, UNASSERTED, capped, overtaken};
use crate::machine::{Failed, Machine, Pass};
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Passes over the space once, as the courier: the kernel's `React` decides what has fallen
    /// due by the store's time, and what it records is committed as one step. A pass whose
    /// conversation meets the cap of its rounds is a fault, which names the space and the head read
    /// once it met it; it is not made again while the head stands, so that the same pass is never
    /// retried for ever. Only a pass so marked reads the head first.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a reaction it has not built, asks only
    /// what the machine has not built, or records what the step cannot hold yet; a fault, where
    /// its answers do not fit together; the store's error, where a call fails, and its
    /// `unavailable` where the head moves under 64 passes in a row; and unsure, where the commit
    /// was made and not answered.
    pub async fn react(&self) -> Result<Pass, Failed> {
        let stalled = *self.stall();
        if let Some(at) = stalled
            && self.space_head().await? == at
        {
            return Err(self.stalled(at));
        }
        for _ in 0..AGAIN {
            match self.pass().await {
                Ok(pass) => {
                    *self.stall() = None;
                    return Ok(pass);
                }
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) if capped(&failed) => {
                    let at = self.space_head().await?;
                    *self.stall() = Some(at);
                    return Err(self.stalled(at));
                }
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns the space's head, as a read of nothing finds it.
    ///
    /// # Errors
    ///
    /// The store's error, where the read fails.
    async fn space_head(&self) -> Result<Bookmark, Failed> {
        (self
            .store
            .read(&self.setting.space, By::Fact(Id(String::new())))
            .await)
            .map(|read| read.head)
            .map_err(Failed::Store)
    }

    /// Returns the fault of a pass that met the cap of its rounds at the head `at`.
    fn stalled(&self, at: Bookmark) -> Failed {
        Failed::Fault(format!(
            "the courier's pass of the space `{}` gave no output in {ROUNDS} rounds, the cap, at \
             revision {} of generation {}; it is passed again once the space's head moves",
            self.setting.space.0.0, at.revision.0, at.generation.0
        ))
    }

    /// Returns the head at which the courier's pass met the cap, locked.
    fn stall(&self) -> std::sync::MutexGuard<'_, Option<Bookmark>> {
        self.stalled
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Passes once, from the store's time.
    async fn pass(&self) -> Result<Pass, Halt> {
        let now = self.store.time().await?;
        let space = self.setting.space.clone();
        match self
            .converse::<React>(&space, &self.setting.owner, &UNASSERTED, now)
            .await?
        {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => self.land(output, &mut asking, &known).await,
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }

    /// Commits what the pass recorded, where it recorded anything.
    async fn land(
        &self,
        reacted: Reacted,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Pass, Halt> {
        if reacted.due.is_empty() {
            return Ok(Pass::Quiet);
        }
        let step = self.reacted(&reacted, asking, known).await?;
        let at = self.landing(asking, step).await?;
        Ok(Pass::Landed {
            at,
            reacted: Box::new(reacted),
        })
    }

    /// The step that commits what the pass recorded, read at the conversation's era and head.
    ///
    /// # Errors
    ///
    /// Not built, where the pass closes a budget, which the step cannot hold yet, or moves a fact
    /// of a kind the machine does not spell; and as a read of a role or a message a fact's keys
    /// need does.
    async fn reacted(
        &self,
        reacted: &Reacted,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Step, Halt> {
        if !reacted.budgets.is_empty() {
            return Err(not_built(
                "the machine commits no pass that closes a budget",
            ));
        }
        let mut step = self.framed(&reacted.facts, asking, known).await?;
        step.entries = (reacted.due.iter())
            .map(|entry| recorded(entry, &[]))
            .collect();
        step.heads.clone_from(&reacted.heads);
        step.values = rests(known);
        step.facts.extend(rows(&reacted.doors, &reacted.ended));
        Ok(step)
    }
}

/// Returns the rows a step writes of what it moved at doors: each door's hands, then each hand it
/// ended, the last at its key (`spell::door`).
pub(crate) fn rows(doors: &[(Id, Hands)], ended: &[Ended]) -> Vec<store::Fact> {
    (doors.iter())
        .map(|(registration, hands)| spell::door::hands(registration, hands))
        .chain(ended.iter().map(spell::door::ended))
        .collect()
}

#[cfg(test)]
mod tests;
