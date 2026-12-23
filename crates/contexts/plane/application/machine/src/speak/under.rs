// SPDX-License-Identifier: Apache-2.0
//! The hold an act from the wire says it is made `under` (`wire::Under`), read as the kernel's:
//! by it the plane refuses the acts of a runtime that a newer start at its seat replaced (§3.3,
//! rule 3), once it has recorded what fell due on its author's holds (§8.1, step 4).
//!
//! It is read of the acts a runtime makes about its work: a `send`, a `take` of a task, an
//! `answer`, a `report`, a `refuse`, a `release`, an `attend`, a `cancel`, an `apply` and an
//! `assign` of a task, each made as a seat.
//! §8.1's table orders the refusals of every other act that one of a runtime's could be, and names
//! no such refusal there, but for a `take` of a seat, which presents its incarnation itself; the
//! scope's owner acts under no hold. Any of those that says one stops as not built.

use kernel::acts::{Answering, Assigned, Stated, Taking, Under};
use kernel::shape::ledger::{Generation, Id};
use wire::{Act, MadeAs};

use crate::machine::Failed;

/// Returns the hold that `act`, which states `stated`, says it is made under, or none where it
/// says none.
///
/// # Errors
///
/// Not built, for an act that says one and is made as no seat, or is none of those it is read of.
pub(super) fn read(act: &Act, stated: &Stated) -> Result<Option<Under>, Failed> {
    let Some(under) = &act.under else {
        return Ok(None);
    };
    if !(reads(stated) && matches!(act.made_as, MadeAs::Seat(_))) {
        return Err(Failed::NotBuilt(
            "the machine reads the hold an act is made `under` of a `send`, a `take` of a task, an \
             `answer`, a `report`, a `refuse`, a `release`, an `attend`, a `cancel`, an `apply` \
             and an `assign` of a task, each made as a seat, and of no other act"
                .to_owned(),
        ));
    }
    Ok(Some(Under {
        hold: Id(under.hold.as_str().to_owned()),
        incarnation: under.incarnation.as_ref().map(|at| Generation(at.get())),
    }))
}

/// Returns whether the hold an act is made under is read of one that states `stated`.
const fn reads(stated: &Stated) -> bool {
    match stated {
        Stated::Send(_)
        | Stated::Take(Taking::Task(_))
        | Stated::Answer(Answering::Task(_))
        | Stated::Report(_)
        | Stated::Refuse(_)
        | Stated::Release(_)
        | Stated::Attend(_)
        | Stated::Cancel(_)
        | Stated::Apply(_)
        | Stated::Assign(Assigned::Task(_)) => true,
        Stated::Rule(_)
        | Stated::Take(Taking::Seat(_) | Taking::Amendment(_))
        | Stated::Answer(Answering::Set(_))
        | Stated::Ask(_)
        | Stated::Amend(_)
        | Stated::Witness(_)
        | Stated::Assign(Assigned::Seat(_))
        | Stated::Revoke(_) => false,
    }
}
