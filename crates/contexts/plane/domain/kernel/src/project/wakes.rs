// SPDX-License-Identifier: Apache-2.0
//! What a seat's party sees of the wakes owed at it (§8.4, rule 7): each request that stands there, by
//! what it is named by, the task a send opened or the message that joined one, in the order they came;
//! first, those a store kept on their tasks before an address kept what is owed at it.

use alloc::vec::Vec;

use crate::project::Seen;
use crate::rules::wakes;
use crate::saying::task;
use crate::seats::door;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::ledger::{Id, Time};
use crate::shape::seats::wakes::Request;
use crate::shape::seats::{Region, Seat};

/// Names the reads of the wakes owed at `seat`.
pub fn reads(seat: &Seat, round: &mut Round<'_>) {
    round.read::<kind::Owed>(Region::Seat(seat.clone()));
    round.read::<kind::Wakes>(seat.clone());
}

/// What is seen of the wakes owed at `seat` at `now`: what names each.
///
/// # Errors
///
/// [`Stop::Ask`] where what is owed at the seat, or a task it is owed for, is not known.
pub fn seen(seat: &Seat, now: Time, round: &mut Round<'_>) -> Result<Seen, Stop> {
    let owed = round.need::<kind::Owed>(Region::Seat(seat.clone()))?;
    let mut requests: Vec<Request> = (owed.iter())
        .flat_map(|found| door::owes(found).map(move |(of, granted)| (found, of, granted)))
        .filter(|(_, _, granted)| &granted.owed.to == seat)
        .map(|(found, of, granted)| wakes::older(found, of, granted))
        .collect();
    requests.sort_by(|one, other| (one.asked, &one.of).cmp(&(other.asked, &other.of)));
    let kept = round.need::<kind::Wakes>(seat.clone())?;
    requests.extend(kept.iter().flat_map(|kept| kept.requests.iter().cloned()));
    let moved = |id: &Id| owed.iter().find(|found| task::id(found) == id).cloned();
    let standing = wakes::standing(requests.iter(), seat, moved, now, round)?;
    let seen = standing.into_iter().map(|request| request.of.clone());
    Ok(Seen::Wakes(seen.collect()))
}
