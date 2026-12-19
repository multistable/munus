// SPDX-License-Identifier: Apache-2.0
//! Who reads a task (§8.3): a stakeholder its envelope names, as the seat it reads as or in the
//! capacity it names, and "each seat that holds it, which may take it": a seat that holds a live
//! hold of its own that covers the task's seat, a region's included, naming no capacity. A
//! principal's registration of a region is no seat's hold, so its region's seat holds nothing by
//! it, and the principal reads a task under it as the task's own seat. A read brings nothing up to
//! date, so a hold is live as it was last recorded.

use crate::project::{As, stakeholder};
use crate::saying::task;
use crate::seats::region;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::envelope::Envelope;
use crate::shape::ledger::Id;
use crate::shape::parties::Party;
use crate::shape::seats::{Hold, Holder, Seat};
use crate::shape::task::Task;

/// Names the read that sight of the task `id` rests on beyond its envelope: the holds of `seat`,
/// the seat it is read as, once the task is known and names that seat as neither of its parties.
pub fn reads(id: &Id, seat: &Seat, round: &mut Round<'_>) {
    if let Some(Some(found)) = round.read::<kind::Task>(id.clone())
        && !names(task::envelope(found), seat)
    {
        round.read::<kind::Held>(seat.clone());
    }
}

/// Holds that `party` sees the task `found`: a stakeholder its envelope names, or the seat it
/// reads as holds a live hold that covers the task's seat.
///
/// # Errors
///
/// As [`stakeholder`] for a reader that is neither; [`Stop::Ask`] where the holds of the seat it
/// reads as are not known.
pub fn sees(found: &Task, party: &As<'_>, round: &mut Round<'_>) -> Result<(), Stop> {
    let named = stakeholder(task::envelope(found), party);
    if named.is_err() && holds(party.seat, task::to(found), round)? {
        return Ok(());
    }
    named
}

/// Returns whether `seat` holds a live hold of its own whose region covers `of`.
///
/// # Errors
///
/// [`Stop::Ask`] where the holds of `seat` are not known.
fn holds(seat: &Seat, of: &Seat, round: &mut Round<'_>) -> Result<bool, Stop> {
    let holder = Holder::Seat(seat.clone());
    Ok(round
        .need::<kind::Held>(seat.clone())?
        .iter()
        .any(|hold| match hold {
            Hold::Live(live) => live.holder == holder && region::covers(&live.region, of),
            Hold::Ended(_) => false,
        }))
}

/// Returns whether `envelope` names `seat` as one of its parties.
fn names(envelope: &Envelope, seat: &Seat) -> bool {
    (envelope.parties.iter()).any(|(_, party)| match party {
        Party::Seat(named) => named == seat,
        Party::Selection(_) | Party::Scope(_) | Party::Plane(_) => false,
    })
}
