// SPDX-License-Identifier: Apache-2.0
//! An act admitted through the store (§8.1): the store's time, a conversation with the kernel's
//! `Admit`, and the verdict committed as one step, or counted where it refuses, under the act's
//! author as the kernel names it (`Made::author`); or, where the kernel found the act recorded
//! under its key, a retry answered with the act as recorded, writing nothing. The machine
//! decides nothing: the verdict is the kernel's, each fact's keys are the kernel's
//! (`ledger::keys::of`), and the step lands only where the store says the head and each signal it
//! rests on are the ones read. A read, an advance of the anchor or a commit that finds them moved
//! decides again, from the time.
//!
//! One refusal is taken from the host's settings, not the plane's: a `rule` of a role the
//! settings declare, which the plane would admit, is answered `chartered` (`Machine::chartering`),
//! after a retry is answered and before anything is written or counted, but under an id beginning
//! `charter:`, which the wire reads from no client and the host's start makes. The settings are
//! those roles' one writer while every server on the store runs them, and only here, where
//! admission is sequenced, does the refusal come after the id, so that a retry stays a read (§9,
//! clause 3), and after the kernel's own refusals, so that a principal with no power is told the
//! plane's refusal and learns nothing of the charter (§8.1).
//!
//! The answer is given only once the store answers the commit, which it does only once the step
//! is durable (§8.1, step 6); a store with no failover gives no more than that.

pub(crate) mod step;
#[cfg(test)]
mod tests;

use kernel::acts::rule::{Limited, Rule};
use kernel::acts::{Made, Stated};
use kernel::admit::Admit;
use kernel::shape::act::Gated;
use kernel::shape::ask::Verdict;
use kernel::shape::ledger::{Bookmark, Fact, Name};
use kernel::shape::parties::{Attributes, Principal};
use store::{Anchor, Beside, Ledger};

use crate::converse::{AGAIN, Asking, Conversed, Halt, overtaken};
use crate::machine::{Admission, CHARTER, Failed, Machine, Writing};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Admits the act `made`, made by `acting`, for which the identity seam asserts nothing,
    /// whose content is `content`, as [`Machine::admit_asserted`] does.
    ///
    /// # Errors
    ///
    /// As [`Machine::admit_asserted`].
    pub async fn admit(
        &self,
        acting: &Principal,
        made: &Made,
        content: &[u8],
    ) -> Result<Admission, Failed> {
        self.admit_asserted(acting, &Attributes::new(), made, content)
            .await
    }

    /// Admits the act `made`, made by `acting`, for which the identity seam asserts `asserted`,
    /// whose content is `content`: the kernel decides it, answered `asserted` as the attributes of
    /// who acts, and its verdict is committed as one step; a refusal is counted, and what fell due
    /// on its way, where anything did, is committed alone.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only
    /// what the machine has not built, decides what the step cannot hold yet, or the store reads
    /// at another era than the anchor's, or in a space the anchor holds no generation of; a
    /// fault, where its answers do not fit together, or the act is in a space the machine does not
    /// serve; the store's error, where a call fails, and its `unavailable` where the head moves
    /// under 64 decisions in a row, the act written by none of them; and unsure, where the commit
    /// was made and not answered.
    pub async fn admit_asserted(
        &self,
        acting: &Principal,
        asserted: &Attributes,
        made: &Made,
        content: &[u8],
    ) -> Result<Admission, Failed> {
        if made.space != self.setting.space {
            return Err(Failed::Fault(format!(
                "the act is in the space `{}`, which the machine does not serve",
                made.space.0.0
            )));
        }
        for _ in 0..AGAIN {
            let writing = self.writing().await;
            match self.decide(&writing, acting, asserted, made, content).await {
                Ok(admission) => return Ok(admission),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Decides the act once, from the store's time: a conversation, then its verdict settled.
    async fn decide(
        &self,
        writing: &Writing<'_>,
        acting: &Principal,
        asserted: &Attributes,
        made: &Made,
        content: &[u8],
    ) -> Result<Admission, Halt> {
        let now = self.store.time().await?;
        match self.converse::<Admit>(made, acting, asserted, now).await? {
            Conversed::Gave {
                output,
                mut asking,
                known,
            } => {
                self.settle(writing, made, output, &mut asking, &known, content)
                    .await
            }
            Conversed::Stopped(what) => Err(Halt::Failed(Failed::NotBuilt(what))),
        }
    }

    /// Commits a verdict's step, where it has an entry, and counts a refusal once its step, if
    /// any, has landed; answers a retry that found its act recorded, writing and counting
    /// nothing (§8.1, step 2).
    async fn settle(
        &self,
        writing: &Writing<'_>,
        made: &Made,
        verdict: Verdict,
        asking: &mut Asking<'_>,
        known: &kernel::shape::ask::Answers,
        content: &[u8],
    ) -> Result<Admission, Halt> {
        if verdict.retried {
            return Ok(Admission::Retried {
                verdict: Box::new(verdict),
            });
        }
        if let (Ok(_), Some(role)) = (&verdict.act, chartered(&self.charter, made)) {
            return Ok(Admission::Chartered { role });
        }
        if let (Ok(_), Some(line)) = (&verdict.act, limited(&self.limits, made)) {
            return Ok(Admission::LimitChartered { line });
        }
        let at = if verdict.entries().next().is_some() {
            let content = self
                .recorded_content(made, &verdict, asking, content)
                .await?;
            let step = self.step(&verdict, asking, known, &content).await?;
            Some(self.landing(writing, asking, step).await?)
        } else {
            None
        };
        match (&verdict.act, at) {
            (Ok(_), Some(at)) => Ok(Admission::Landed {
                at,
                verdict: Box::new(verdict),
            }),
            (Ok(_), None) => Err(Halt::fault("an admitted act made no entry".to_owned())),
            (Err(refusal), at) => {
                let author = made.author(asking.acting);
                let counted = self
                    .store
                    .count(&self.setting.space, refusal, &author)
                    .await?;
                Ok(Admission::Refused {
                    verdict: Box::new(verdict),
                    at,
                    counted,
                })
            }
        }
    }
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// The content the step of `verdict`, `made`'s, keeps with the act's own entry: the act's own,
    /// `content`; but for an apply whose plan passed, whose entry is the send its plan holds, the
    /// content kept with the entry of the act that made the plan, so that what the send opens says
    /// what the plan said (§5), whatever the apply carried.
    async fn recorded_content(
        &self,
        made: &Made,
        verdict: &Verdict,
        asking: &mut Asking<'_>,
        content: &[u8],
    ) -> Result<Vec<u8>, Halt> {
        let passed = (verdict.facts.iter()).find_map(|fact| {
            if let Fact::Gated(Gated::Passed(passed)) = fact {
                Some(passed)
            } else {
                None
            }
        });
        let (Stated::Apply(_), Some(passed)) = (&made.stated, passed) else {
            return Ok(content.to_vec());
        };
        let Some(entry) = self
            .own_entry_of(asking, &passed.author, &passed.act)
            .await?
        else {
            return Err(Halt::fault(format!(
                "the plan `{}` names no entry of the act that made it",
                passed.id.0
            )));
        };
        let at = Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        };
        let kept = self.store.contents(&self.setting.space, &[at]).await?;
        asking.pin(kept.era, kept.head)?;
        match kept.contents.into_iter().next() {
            Some(Some(content)) => Ok(content),
            Some(None) | None => Err(Halt::fault(format!(
                "the store keeps no content with the entry of the act that made the plan `{}`",
                passed.id.0
            ))),
        }
    }
}

/// Returns the role that `made` declares, where it is a `rule` of one of `charter`, the roles the
/// host's settings declare, under an id the host's charter did not make (`charter:`).
fn chartered(charter: &[Name], made: &Made) -> Option<Name> {
    let Stated::Rule(Rule::Role { name, .. }) = &made.stated else {
        return None;
    };
    (charter.contains(name) && !made.id.0.starts_with(CHARTER)).then(|| name.clone())
}

/// Returns the first line that `made` sets, in its order, where it is a `rule` that sets one of
/// `limits`, the lines the host's settings set, under an id the host's charter did not make
/// (`charter:`).
fn limited(limits: &[Name], made: &Made) -> Option<Name> {
    let Stated::Rule(Rule::Limit { lines }) = &made.stated else {
        return None;
    };
    if made.id.0.starts_with(CHARTER) {
        return None;
    }
    (lines.iter())
        .map(Limited::name)
        .find(|name| limits.contains(name))
        .cloned()
}
