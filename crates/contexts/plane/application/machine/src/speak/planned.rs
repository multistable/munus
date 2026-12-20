// SPDX-License-Identifier: Apache-2.0
//! A plan in the wire's words (§5). Its form, which its digest is made of and a read of it shows, is
//! made from the kernel's `Form` by one function, `answer/planned.rs`'s `form`, so that the form
//! shown is the form hashed. A plan's answer names the gated act it waits as, and says its digest, how many tasks it
//! would open, its selection's digest, the epoch it was made against and when it expires; it has no
//! outcome, as the kernel gives a plan none. A read of a gated act shows its state, and where it
//! ended without passing and not by its expiry the word its `end` states, the kernel's (§1.1); what
//! it waits for, when it expires, its plan with the form, and what it says, which its author's act
//! carried.

use kernel::shape::act::{Ending, Gated, Opens, Waits};
use kernel::shape::ledger::Fact as Kept;
use kernel::shape::machine::Planned;
use wire::{Content, Fact, FactKind, GatedSeen, GatedState, Natural, Open, PlanSeen, Receipt};

use super::message::text;
use crate::answer::planned::{digest_written as digest, form};
use crate::machine::Failed;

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
