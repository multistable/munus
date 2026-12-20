// SPDX-License-Identifier: Apache-2.0
//! A plan in the wire's words (§5). Its form, which its digest is made of and a read of it shows, is
//! made from the kernel's `Form` by one function, [`form`], so that the form shown is the form
//! hashed. A plan's answer names the gated act it waits as, and says its digest, how many tasks it
//! would open, its selection's digest, the epoch it was made against and when it expires; it has no
//! outcome, as the kernel gives a plan none. A read of a gated act shows its state, what it waits
//! for, when it expires, its plan with the form, and what it says, which its author's act carried.

use kernel::shape::act::{Ending, Form, Gated, Opens, Waits};
use kernel::shape::ledger::Fact as Kept;
use kernel::shape::machine::Planned;
use wire::{
    Content, Digest, Fact, FactKind, GatedSeen, GatedState, MadeAs, Natural, Open, Plan, PlanSeen,
    Receipt,
};

use super::message::{spelled, text};
use crate::machine::Failed;

/// Returns the form of a plan in the wire's words, which its digest is made of (§5): the seat it is
/// made as, its seats in their order, its content's digest and its epoch, then the pairs it states,
/// in the order of their names, each where it states one: `about`, by the id of the fact, `context`
/// and `deadline`.
///
/// # Errors
///
/// Not built, for a plan that states copies or a line its copies close by, which the machine reads
/// from no send; a fault, for a seat or an id the wire does not write.
pub(crate) fn form(form: &Form) -> Result<Plan, Failed> {
    if form.copies != 1 || form.set.is_some() {
        return Err(Failed::NotBuilt(
            "a plan stating copies or a line its copies close by, which the machine reads from no \
             send"
                .to_owned(),
        ));
    }
    let to = (form.to.iter())
        .map(|seat| text(&spelled(seat)))
        .collect::<Result<_, _>>()?;
    let content = content(&form.content.0)?;
    let deadline = form.deadline.map(|at| at.0.to_string());
    let pairs = [
        ("about", form.about.as_ref().map(|id| id.0.as_str())),
        ("context", form.context.as_ref().map(|name| name.0.as_str())),
        ("deadline", deadline.as_deref()),
    ];
    let mut stated = Vec::new();
    for (name, value) in pairs {
        if let Some(value) = value {
            stated.push((text(name)?, text(value)?));
        }
    }
    let made_as = MadeAs::Seat(text(&spelled(&form.seat))?);
    let epoch = Natural::from(form.epoch.0);
    Ok(Plan::new(made_as, to, content, epoch).stated(stated))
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
/// for any other end; what it waits for, `apply`; when it expires; and its plan, with the form its
/// digest is made of.
///
/// # Errors
///
/// Not built, for a gated act that waits for anything but its author's `apply`, which the machine
/// makes none of; and as [`form`] fails.
pub(super) fn seen(gated: &Gated, said: Option<Content>) -> Result<GatedSeen, Failed> {
    let (state, waits, expires, opens) = match gated {
        Gated::Waiting(at) => (GatedState::Waiting, &at.waits, at.expires, &at.opens),
        Gated::Passed(at) => (GatedState::Passed, &at.waits, at.expires, &at.opens),
        Gated::Ended(at) => {
            let state = match at.ending {
                Ending::Expired => GatedState::Expired,
                Ending::CapacityGone | Ending::Refused(_) | Ending::Revoke | Ending::Stop => {
                    GatedState::Ended
                }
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
    if let Opens::Plan(plan) = opens {
        let count = u64::try_from(plan.form.to.len()).unwrap_or(u64::MAX);
        let mut shown = PlanSeen::new(
            digest(&plan.digest.0)?,
            Natural::from(count),
            digest(&plan.selection.0)?,
            Natural::from(plan.form.epoch.0),
        );
        shown.form = Some(form(&plan.form)?);
        seen.plan = Some(shown);
    }
    seen.text = said;
    Ok(seen)
}

/// Returns the digest of a plan's content as its form writes it. The machine computes what the
/// wire would have written where that is computable from what the kernel holds, and stops as not
/// built where it is not: a content the wire wrote, as every act it carries gives, is its digest
/// already, and passes as it is; one the kernel holds as its own text, as an act made in the
/// kernel's words gives, has a true wire digest, the wire's digest of that text as a content, so it
/// is computed. A selection's digest the wire never wrote has none to compute, and still stops.
///
/// # Errors
///
/// A fault, where the wire gives the text no digest, which it does every text.
fn content(written: &str) -> Result<Digest<Content>, Failed> {
    Digest::new(written).or_else(|_| super::text_digest(written))
}

/// Returns the digest `written` as the wire writes it.
fn digest<T>(written: &str) -> Result<Digest<T>, Failed> {
    Digest::new(written).map_err(|error| Failed::Fault(format!("a digest `{written}`: {error}")))
}
