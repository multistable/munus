// SPDX-License-Identifier: Apache-2.0
//! The kernel's two questions of a plan (§5): its digest, which the kernel compares and never
//! makes, the wire's digest of the form a read of the plan shows (`speak/planned.rs`); and the plan
//! a seat last made under a digest, read through its index, kept under its seat and its digest,
//! to the gated act by the id the plane made for it, both at the conversation's head.

use kernel::shape::act::Form;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Digest, Fact};
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, Ledger};

use super::as_gated;
use crate::converse::{Asking, Halt};
use crate::machine::Machine;
use crate::speak::planned;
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
/// [`Halt::Failed`] where the form is one the machine does not word, as `speak/planned.rs` says.
pub(super) fn digest(form: &Form, known: &mut Answers) -> Result<(), Halt> {
    let digest = planned::form(form)?
        .digest()
        .map_err(|error| Halt::fault(format!("the digest of a plan: {error}")))?;
    known.put::<kind::PlanDigest>(form.clone(), Digest(digest.as_str().to_owned()));
    Ok(())
}
