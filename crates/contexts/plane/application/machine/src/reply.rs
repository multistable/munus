// SPDX-License-Identifier: Apache-2.0
//! A door's reply to a hand, and its `ok` to a wake's call, through the store (§8.4, rules 1, 2
//! and 7): the store's time, a conversation with the kernel's decider of each at one head, and
//! what it records committed as one step, with what it moves at the door beside its facts
//! (`spell::door`). The machine decides nothing: whether the reply counts, and what it makes of
//! it, are the kernel's. A reply that counts for nothing and an `ok` to a call that is not the last at its
//! address, or that comes after its time, commit nothing; a `taken` refused because its task has moved on commits the end of its hand (§1.1).
//!
//! Neither acts for a principal: its conversation is read as the space's owner, whom no question
//! of the deciders asks after. One that loses its race with another step is decided again from the
//! store's time, so that two replies to one hand land one, and two `ok`s to one wake land one: the
//! second finds the hand ended, or the wake answered, and decides nothing.

use kernel::doors::reply::Receive;
use kernel::doors::woke::Woken;
use kernel::seats::door::{Replying, Woke};
use kernel::shape::ask::{Answers, Decider, Replied};
use store::{Anchor, Beside, Ledger};

use crate::admit::step::{measures, not_built, recorded, rests};
use crate::converse::{AGAIN, Asking, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine, Writing};
use crate::spell::door::rows;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Takes a door's reply to a hand: the kernel decides what it records, and that is committed
    /// as one step; the kernel's `Replied` is answered.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at what it has not built, asks only what
    /// the machine has not built, or records what the step cannot hold yet; a fault, where its
    /// answers do not fit together; the store's error, where a call fails, and its `unavailable`
    /// where the head moves under 64 decisions in a row; and unsure, where the commit was made and
    /// not answered.
    pub async fn reply(&self, replying: &Replying) -> Result<Replied, Failed> {
        self.taken::<Receive>(replying).await
    }

    /// Takes a door's `ok` to a wake's call: the kernel decides what it records, and that is
    /// committed as one step; the kernel's `Replied` is answered.
    ///
    /// # Errors
    ///
    /// As [`Machine::reply`]'s.
    pub async fn woke(&self, woke: &Woke) -> Result<Replied, Failed> {
        self.taken::<Woken>(woke).await
    }

    /// Takes what a door said, as the decider `D` decides it, again where the head moves.
    async fn taken<D: Decider<Output = Replied>>(
        &self,
        happened: &D::Happened,
    ) -> Result<Replied, Failed> {
        for _ in 0..AGAIN {
            let writing = self.writing().await;
            match self.replied::<D>(&writing, happened).await {
                Ok(replied) => return Ok(replied),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Decides what a door said once, from the store's time, and commits what it records.
    async fn replied<D: Decider<Output = Replied>>(
        &self,
        writing: &Writing<'_>,
        happened: &D::Happened,
    ) -> Result<Replied, Halt> {
        let now = self.store.time().await?;
        match (self.converse::<D>(happened, &self.setting.owner, &UNASSERTED, now)).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                if !output.entries.is_empty() {
                    (self.commit_reply(writing, &output, &mut asking, &known)).await?;
                }
                Ok(output)
            }
            Conversed::Stopped(stopped) => Err(Halt::Failed(stopped)),
        }
    }

    /// Commits what a reply recorded, at the conversation's era and head.
    async fn commit_reply(
        &self,
        writing: &Writing<'_>,
        replied: &Replied,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<(), Halt> {
        if !replied.budgets.is_empty() {
            return Err(not_built(
                "the machine commits no reply that closes a budget",
            ));
        }
        let mut step = self.framed(&replied.facts, asking, known).await?;
        step.entries = (replied.entries.iter())
            .map(|entry| recorded(entry, &[]))
            .collect();
        step.measures = measures(&replied.measures);
        step.heads.clone_from(&replied.heads);
        step.values = rests(known, &asking.stood);
        step.facts
            .extend(rows(&replied.doors, replied.ended.as_slice()));
        self.landing(writing, asking, step).await?;
        Ok(())
    }
}
