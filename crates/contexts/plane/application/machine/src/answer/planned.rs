// SPDX-License-Identifier: Apache-2.0
//! The kernel's two questions of a plan (§5): its digest, which the kernel compares and never
//! makes, the wire's digest of the form a read of the plan shows, which [`form`] makes, here so
//! that `speak` reads it from `answer` and never the other way round; and the plan
//! a seat last made under a digest, read through its index, kept under its seat and its digest,
//! to the gated act by the id the plane made for it, both at the conversation's head.

use kernel::shape::act::Form;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Digest, Fact};
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, Ledger};
use wire::{Content, MadeAs, Natural, Plan};

use super::{as_gated, spelled, text};
use crate::converse::{Asking, Halt};
use crate::machine::{Failed, Machine};
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers the plan `key` names, the seat it was made as and its digest: the gated act its index
    /// names, as last kept; none where no plan of that seat has that digest.
    pub(super) async fn plan(
        &self,
        asking: &mut Asking<'_>,
        key: &(Seat, Digest),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (seat, digest) = key;
        let found = match self.fact(asking, &spell::plan(seat, digest)).await? {
            Some(Fact::PlanIndex(index)) => {
                self.fact(asking, &index.gated).await?.and_then(as_gated)
            }
            Some(_) | None => None,
        };
        known.put::<kind::Plan>(key.clone(), found);
        Ok(())
    }
}

/// Answers the digest of the plan whose form is `form`: SHA-256 of `{"plan":` and its form in the
/// wire's words, in the form of RFC 8785, then `}` (§5).
///
/// # Errors
///
/// [`Halt::Failed`] where the form is one the machine does not word, as [`form`] says.
pub(super) fn digest(form: &Form, known: &mut Answers) -> Result<(), Halt> {
    let digest = self::form(form)?
        .digest()
        .map_err(|error| Halt::fault(format!("the digest of a plan: {error}")))?;
    known.put::<kind::PlanDigest>(form.clone(), Digest(digest.as_str().to_owned()));
    Ok(())
}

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
fn content(written: &str) -> Result<wire::Digest<Content>, Failed> {
    wire::Digest::new(written).or_else(|_| super::text_digest(written))
}

/// Returns the digest `written` as the wire writes it.
///
/// # Errors
///
/// A fault, for a text that is no digest the wire writes.
pub(crate) fn digest_written<T>(written: &str) -> Result<wire::Digest<T>, Failed> {
    wire::Digest::new(written)
        .map_err(|error| Failed::Fault(format!("a digest `{written}`: {error}")))
}
