// SPDX-License-Identifier: Apache-2.0
//! A door's reply to a hand through the store (§8.4): the store's time, a conversation with the
//! kernel's decider of a reply at one head, and what it records committed as one step, with what
//! it moves at the door beside its facts (`spell::door`). The machine decides nothing: whether the
//! reply counts, and what it makes of it, are the kernel's. A reply that counts for nothing, and
//! one whose take is refused, commit nothing.
//!
//! The reply acts for no principal: its conversation is read as the space's owner, whom no
//! question of the decider asks after. A reply that loses its race with another step is decided
//! again from the store's time, so that two replies to one hand land one: the second finds the
//! hand ended, and decides nothing.

use kernel::doors::reply::Receive;
use kernel::seats::door::Replying;
use kernel::shape::ask::{Answers, Replied};
use store::{Anchor, Beside, Ledger};

use crate::admit::step::{not_built, recorded, rests};
use crate::converse::{AGAIN, Asking, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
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
        for _ in 0..AGAIN {
            match self.replied(replying).await {
                Ok(replied) => return Ok(replied),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Decides the reply once, from the store's time, and commits what it records.
    async fn replied(&self, replying: &Replying) -> Result<Replied, Halt> {
        let now = self.store.time().await?;
        match (self.converse::<Receive>(replying, &self.setting.owner, &UNASSERTED, now)).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                if output.refused.is_none() && !output.entries.is_empty() {
                    self.commit_reply(&output, &mut asking, &known).await?;
                }
                Ok(output)
            }
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }

    /// Commits what a reply recorded, at the conversation's era and head.
    async fn commit_reply(
        &self,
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
        step.heads.clone_from(&replied.heads);
        step.values = rests(known);
        step.facts
            .extend(rows(replied.door.as_slice(), replied.ended.as_slice()));
        self.landing(asking, step).await?;
        Ok(())
    }
}
