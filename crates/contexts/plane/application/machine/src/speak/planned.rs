// SPDX-License-Identifier: Apache-2.0
//! A plan in the wire's words (§5). Its form, which its digest is made of and a read of it shows, is
//! made from the kernel's `Form` by one function, `answer/planned.rs`'s `form`, so that the form
//! shown is the form hashed. A plan's answer names the gated act it waits as, and says its digest, how many tasks it
//! would open, its selection's digest, the epoch it was made against and when it expires; it has no
//! outcome, as the kernel gives a plan none. A read of a gated act shows its state, and where it
//! ended without passing and not by its expiry the word its `end` states, the kernel's (§1.1); what
//! it waits for, when it expires, its plan with the form, and what it says, which its author's act
//! carried.
//!
//! An apply whose plan's pass failed is admitted, and the plane's `end` of the plan, stating the
//! failed check's code, is all it records, under the apply's key (§5; §8.1, step 2). Its receipt
//! opens nothing and says how the plan ended, as `ended`: the gated act it waited as, the word a
//! read of that act shows as its `ending`, by the one function that read uses, and the failed
//! check's values as the refusal of its reason carries them, made by the one function a refused
//! send's refusal is (`speak::reason`), save the time a rate or burst line next admits, which a
//! pass does not say (`at_a_pass`). A retry, whose verdict holds the entry alone, reads the
//! gated act back from the store, as a late act's retry reads its task (`speak/late.rs`); a gated
//! act that ended never changes, so it says the same.

use kernel::shape::act::{Act, Ended, Ending, Gated, Opens, Waits};
use kernel::shape::ask::Verdict;
use kernel::shape::ledger::{Fact as Kept, Id};
use kernel::shape::machine::{Planned, Reaction, Refusal as Refused, Values};
use store::{Anchor, Beside, Ledger};
use wire::{Content, Fact, FactKind, GatedSeen, GatedState, Natural, Open, PlanSeen, Receipt};

use super::Acted;
use super::message::text;
use crate::answer::planned::{digest_written as digest, form};
use crate::machine::{Admission, Failed, Machine};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns how the plan of the `apply` that came to `admission` ended, where its pass failed
    /// and the plane's `end` of the plan is the entry it recorded; none for every other act.
    ///
    /// # Errors
    ///
    /// As [`Machine::read_back`], where a retry reads the gated act back; a fault, where that `end`
    /// names no gated act that ended; and as [`spoken`] fails.
    pub(super) async fn ended(&self, admission: &Admission) -> Result<Option<wire::Ended>, Failed> {
        let (Admission::Landed { verdict, .. } | Admission::Retried { verdict }) = admission else {
            return Ok(None);
        };
        let Some(gated) = ends(verdict) else {
            return Ok(None);
        };
        let kept = if let Some(found) = ended(&verdict.facts, gated) {
            found.clone()
        } else {
            let facts = self.read_back(vec![gated.clone()]).await?;
            ended(&facts, gated).cloned().ok_or_else(|| {
                Failed::Fault(format!(
                    "a plan's end that names `{}`, which is no gated act that ended",
                    gated.0
                ))
            })?
        };
        spoken(&kept).map(Some)
    }
}

impl Acted {
    /// Returns the answer with `ended`, how the plan its `apply` named ended at its pass, in its
    /// receipt, where it is one.
    pub(super) fn ending(mut self, ended: Option<wire::Ended>) -> Self {
        if let Self::Receipt(receipt) = &mut self {
            receipt.ended = ended.map(Box::new);
        }
        self
    }
}

/// Returns the gated act that the entry of `verdict` ends, where that entry is the plane's `end`,
/// which an apply records alone where its plan's pass failed (§5); none otherwise.
fn ends(verdict: &Verdict) -> Option<&Id> {
    match &verdict.act {
        Ok(entry) if entry.act == Act::Reaction(Reaction::End) => {
            entry.effects.first().map(|effect| &effect.fact)
        }
        Ok(_) | Err(_) => None,
    }
}

/// Returns the gated act `id` among `facts`, where it is there and has ended.
fn ended<'f>(facts: &'f [Kept], id: &Id) -> Option<&'f Ended> {
    facts.iter().find_map(|fact| {
        if let Kept::Gated(Gated::Ended(ended)) = fact
            && ended.id == *id
        {
            Some(ended)
        } else {
            None
        }
    })
}

/// Returns how `kept`, a plan's gated act, ended, in the wire's words: its id; the word its read
/// shows as `ending`; and, where a check failed at its pass, that check's values, as the refusal
/// of its reason carries them in its details.
///
/// # Errors
///
/// A fault, where the id or the word is no text; and not built, as [`super::reason`] says, for a
/// code the wire's registry does not hold.
fn spoken(kept: &Ended) -> Result<wire::Ended, Failed> {
    let word = kernel::time::gated::word(&kept.ending);
    let mut ended = wire::Ended::new(text(&kept.id.0)?, text(word)?);
    if let Ending::Refused(refusal) = &kept.ending {
        let (refused, _) = super::reason("pass of a plan", &at_a_pass(refusal))?;
        ended.details.clone_from(refused.details());
    }
    Ok(ended)
}

/// Returns `refusal`, the check that failed at a plan's pass, as the pass says it: a rate or burst
/// line with no time it next admits. The kernel judges a pass adding nothing to the window, so that
/// time is when the ended plan's own count leaves it; but that plan is never applied again, and a
/// plan made again counts its list again, and is told its own time, if any, at its making. Every
/// other value a pass says as a send does, since none of them carries a time.
fn at_a_pass(refusal: &Refused) -> Refused {
    match &refusal.values {
        Values::Past {
            line,
            until: Some(_),
        } => Refused {
            values: Values::Past {
                line: line.clone(),
                until: None,
            },
            ..refusal.clone()
        },
        Values::Past { until: None, .. }
        | Values::None
        | Values::Nearest(_)
        | Values::Missed { .. }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended { .. }
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::State(_) => refusal.clone(),
    }
}

/// Returns `receipt`, the answer of an act the kernel answered as a plan, `planned`: the gated act
/// it waits as, which `facts`, its verdict's, hold, as what it opened, and its plan, with when that
/// act expires.
///
/// # Errors
///
/// A fault, where `facts` hold no gated act that waits, or a digest is not one the wire writes.
pub(super) fn answered(
    mut receipt: Receipt,
    planned: &Planned,
    facts: &[Kept],
) -> Result<Receipt, Failed> {
    let Some(waiting) = facts.iter().find_map(|fact| {
        if let Kept::Gated(Gated::Waiting(waiting)) = fact {
            Some(waiting)
        } else {
            None
        }
    }) else {
        return Err(Failed::Fault(
            "a plan's answer whose verdict holds no gated act that waits".to_owned(),
        ));
    };
    receipt
        .opened
        .push(Fact::new(FactKind::GatedAct, text(&waiting.id.0)?));
    let mut plan = PlanSeen::new(
        digest(&planned.digest.0)?,
        Natural::from(u64::from(planned.count)),
        digest(&planned.selection.0)?,
        Natural::from(planned.epoch.0),
    );
    plan.expires = Some(Natural::from(waiting.expires.0));
    receipt.plan = Some(Box::new(plan));
    Ok(receipt)
}

/// Returns what a read sees of `gated`, its author's, with what its author's act said, `said`:
/// its state, of the specification's four words, `expired` for one that ended expiring and `ended`
/// for any other end, with the word that end states, a failed check's code for a plan; what it
/// waits for, `apply`; when it expires; and its plan, with the form its digest is made of.
///
/// # Errors
///
/// Not built, for a gated act that waits for anything but its author's `apply`, which the machine
/// makes none of; and as `form` fails.
pub(super) fn seen(gated: &Gated, said: Option<Content>) -> Result<GatedSeen, Failed> {
    let ((state, ending), waits, expires, opens) = match gated {
        Gated::Waiting(at) => (
            (GatedState::Waiting, None),
            &at.waits,
            at.expires,
            &at.opens,
        ),
        Gated::Passed(at) => ((GatedState::Passed, None), &at.waits, at.expires, &at.opens),
        Gated::Ended(at) => {
            let state = match &at.ending {
                Ending::Expired => (GatedState::Expired, None),
                ended @ (Ending::CapacityGone
                | Ending::Refused(_)
                | Ending::Revoke
                | Ending::Stop) => (
                    GatedState::Ended,
                    Some(text(kernel::time::gated::word(ended))?),
                ),
            };
            (state, &at.waits, at.expires, &at.opens)
        }
    };
    match waits {
        Waits::Apply => {}
        Waits::Approval(_) | Waits::Judged(_) | Waits::Set(_) => {
            return Err(Failed::NotBuilt(
                "a gated act that waits for anything but its author's `apply`, which the machine \
                 makes none of"
                    .to_owned(),
            ));
        }
    }
    let mut seen = GatedSeen::new(Open::Known(state), text("apply")?, Natural::from(expires.0));
    seen.ending = ending;
    if let Opens::Plan(plan) = opens {
        let count = u64::try_from(plan.form.to.len()).unwrap_or(u64::MAX);
        let mut shown = PlanSeen::new(
            digest(&plan.digest.0)?,
            Natural::from(count),
            digest(&plan.selection.0)?,
            Natural::from(plan.form.epoch.0),
        );
        shown.form = Some(form(&plan.form)?);
        seen.plan = Some(Box::new(shown));
    }
    seen.text = said;
    Ok(seen)
}
