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

mod restored;
mod started;

use kernel::react::apart::{Apart, Part, Parts};
use kernel::react::{Alone, React};
use kernel::rules::wakes;
use kernel::shape::ask::{Answers, Reacted};
use kernel::shape::ledger::{Bookmark, Id};
use store::{Anchor, Beside, Ledger, Step};

use crate::admit::step::{not_built, recorded, rests};
use crate::converse::{AGAIN, Asking, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Left, Machine, Pass, Refuses, Tried, Writing};
use crate::spell;

pub use restored::Found;

/// The id in the facts' table of the row by which `part` falls due.
fn row(part: &Part) -> Id {
    match part {
        Part::Hold(id) | Part::Gated(id) | Part::Task(id) | Part::Set(id) => id.clone(),
        Part::Wakes(to) => wakes::key(to),
        Part::Door(registration) => spell::door::hands_key(registration),
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Passes over the space once, as the courier: the kernel's `React` decides what has fallen
    /// due by the store's time, and what it records is committed as one step. A fact whose
    /// reaction the kernel has not built is held, and named in the pass: nothing of it is written,
    /// so that it stays due as it stood, the rest of the pass lands without it, and the next pass,
    /// which the courier's loop makes at a nudge, the next due time or its interval, never at once
    /// for what it held, meets it again (`courier::run`).
    ///
    /// Where the pass over everything due meets the cap of a conversation's rounds, it is made over
    /// one due thing at a time, in the order the kernel gives them (`react::apart`), each as far as
    /// the first step that makes anything of it (`kernel::react::Alone`), and the first that lands is
    /// the pass: its landing starts the next, so that everything due that can be decided on its own
    /// lands. A thing whose pass cannot be decided even so is passed over: it stays due, holds back
    /// only what waits on it, such as the next task at its key, and is said in a fault that names it,
    /// once for each head it was tried at. Where something landed after it, the next call answers
    /// that fault, nudging the loop so that the pass after it is made at once. Where nothing landed,
    /// no pass is made again until the space's head moves or something else falls due.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at what it has not built and holds no fact
    /// for it, asks only what the machine has not built, or records what the step cannot hold
    /// yet; a fault, where
    /// its answers do not fit together, and where it says what it passed over; the store's error,
    /// where a call fails, and its
    /// `unavailable` where the head moves under 64 passes in a row; and unsure, where the commit
    /// was made and not answered.
    pub async fn react(&self) -> Result<Pass, Failed> {
        let unsaid = self.left().unsaid.take();
        if let Some(words) = unsaid {
            self.nudger.nudge(&self.setting.space);
            return Err(Failed::Fault(words));
        }
        if let Some(pass) = self.still().await? {
            return Ok(pass);
        }
        for _ in 0..AGAIN {
            let passed = match self.pass(None).await {
                Err(Halt::Failed(failed)) if self.capped(&failed) => self.apart().await,
                Ok(pass) => {
                    *self.left() = Left::NOTHING;
                    Ok(pass)
                }
                Err(halt) => Err(halt),
            };
            match passed {
                Ok(pass) => return Ok(pass),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns the pass that made nothing, where the last one, over one due thing at a time, landed
    /// nothing and both the head and what is due stand as it found them; none otherwise.
    async fn still(&self) -> Result<Option<Pass>, Failed> {
        let Some(tried) = self.left().tried.clone() else {
            return Ok(None);
        };
        match self.parts().await {
            Ok((at, due)) => Ok((at == tried.at && due == tried.due).then(|| tried.pass())),
            Err(Halt::Moved) => Ok(None),
            Err(Halt::Failed(failed)) => Err(failed),
        }
    }

    /// Returns what has fallen due, each thing apart, in the order of §8.2, and the head it was
    /// read at.
    async fn parts(&self) -> Result<(Bookmark, Vec<Part>), Halt> {
        let now = self.store.time().await?;
        let space = &self.setting.space;
        match (self.converse::<Apart>(space, &self.setting.owner, &UNASSERTED, now)).await? {
            Conversed::Gave {
                output: Parts(due),
                mut asking,
                ..
            } => Ok((self.pinned(&mut asking).await?.1, due)),
            Conversed::Stopped(stopped) => Err(Halt::Failed(stopped)),
        }
    }

    /// Passes over each due thing alone, in the order of §8.2, until one lands: that pass. Where
    /// none does, what they held, or a fault that says what was passed over at this head and not
    /// said at it before.
    ///
    /// # Errors
    ///
    /// As [`Machine::react`]; and [`Halt::Moved`] where the head moved under one.
    async fn apart(&self) -> Result<Pass, Halt> {
        let (at, due) = self.parts().await?;
        let said = (self.left().tried.take())
            .filter(|tried| tried.at == at)
            .map_or_default(|tried| tried.over);
        let (mut over, mut held) = (Vec::new(), Vec::new());
        let mut landed = None;
        for part in &due {
            match self.pass(Some(part)).await {
                Ok(pass @ Pass::Landed { .. }) => {
                    landed = Some(pass);
                    break;
                }
                Ok(Pass::Quiet) => {}
                Ok(Pass::Held(facts)) => held.extend(facts),
                Err(Halt::Failed(
                    Failed::Fault(words)
                    | Failed::NotBuilt(words)
                    | Failed::Refuses(Refuses { words, .. }),
                )) => over.push((part.clone(), words)),
                Err(halt) => return Err(halt),
            }
        }
        let new = (over.iter()).filter(|(part, _)| !said.contains(part));
        let unsaid = self.passed_over(&new.collect::<Vec<_>>());
        if let Some(pass) = landed {
            self.left().unsaid = unsaid;
            return Ok(pass);
        }
        let over = over.into_iter().map(|(part, _)| part).collect();
        let tried = Tried {
            at,
            due,
            over,
            held,
        };
        let pass = tried.pass();
        self.left().tried = Some(tried);
        unsaid.map_or(Ok(pass), |words| Err(Halt::fault(words)))
    }

    /// Returns what the log says of `over`, each due thing passed over beside why its pass alone
    /// could not be decided: the first, by its kind and its id, an address by its role alone, and how many more; none where
    /// nothing was. It names no revision, so that the same words come again at each head and are
    /// counted, never a line for each.
    fn passed_over(&self, over: &[&(Part, String)]) -> Option<String> {
        let (part, words) = over.first()?;
        let named = match part {
            Part::Hold(id) => format!("the hold `{}`", id.0),
            Part::Gated(id) => format!("the gated act `{}`", id.0),
            Part::Task(id) => format!("the task `{}`", id.0),
            Part::Set(id) => format!("the set `{}`", id.0),
            Part::Door(id) => format!("the door of `{}`", id.0),
            Part::Wakes(to) => format!("what is owed of wakes at a seat of `{}`", to.role.0),
        };
        let more = match over.len().saturating_sub(1) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        Some(format!(
            "the courier's pass of the space `{}` passed over {named}{more}, left due, and went \
             on: even alone, {words}; it is passed again once the space's head moves or more falls \
             due",
            self.setting.space.0.0
        ))
    }

    /// Returns what the last pass that met the cap left, locked.
    fn left(&self) -> std::sync::MutexGuard<'_, Left> {
        (self.left.lock()).unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Passes once, from the store's time, over everything due, or over the due thing `alone`.
    async fn pass(&self, alone: Option<&Part>) -> Result<Pass, Halt> {
        let writing = self.writing().await;
        let now = self.store.time().await?;
        let mut asking = (self.asking(&self.setting.owner, &UNASSERTED, now)).await?;
        asking.alone = alone.map(row);
        let space = &self.setting.space;
        let conversed = match alone {
            Some(_) => self.converse_over::<Alone>(space, asking).await?,
            None => self.converse_over::<React>(space, asking).await?,
        };
        match conversed {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => self.land(&writing, output, &mut asking, &known).await,
            Conversed::Stopped(stopped) => Err(Halt::Failed(stopped)),
        }
    }

    /// Commits what the pass recorded, where it recorded anything; a pass that recorded nothing
    /// and held a fact is held.
    async fn land(
        &self,
        writing: &Writing<'_>,
        reacted: Reacted,
        asking: &mut Asking<'_>,
        known: &Answers,
    ) -> Result<Pass, Halt> {
        if reacted.due.is_empty() {
            self.keep_looked(asking, &reacted.later).await?;
            return Ok(if reacted.held.is_empty() {
                Pass::Quiet
            } else {
                Pass::Held(reacted.held)
            });
        }
        let step = self.reacted(&reacted, asking, known).await?;
        let at = self.landing(writing, asking, step).await?;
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
        step.values = rests(known, &asking.stood);
        step.facts
            .extend(spell::door::rows(&reacted.doors, &reacted.ended));
        Ok(step)
    }
}

#[cfg(test)]
mod tests;
