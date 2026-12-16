// SPDX-License-Identifier: Apache-2.0
//! What a seat's party sees of the wakes owed at it (§8.4, rule 7): each wake owed at the seat, by
//! what it is named by, the task a send opened or the message that joined one, in the order owed.
//! A wake is owed from its grant until a door answers `ok`, or its fold ends after a call, whatever
//! becomes of its task: one owed to a task closed before it was called is owed still.

use alloc::vec::Vec;

use crate::project::Seen;
use crate::seats::door;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::ledger::{Id, Time};
use crate::shape::seats::{Region, Seat};

/// Names the read of the wakes owed at `seat`.
pub fn reads(seat: &Seat, round: &mut Round<'_>) {
    round.read::<kind::Owed>(Region::Seat(seat.clone()));
}

/// What is seen of the wakes owed at `seat`: what names each, in the order of their grants, and of
/// their names among grants at one time.
///
/// # Errors
///
/// [`Stop::Ask`] where the tasks owed a wake at the seat are not known.
pub fn seen(seat: &Seat, round: &mut Round<'_>) -> Result<Seen, Stop> {
    let owed = round.need::<kind::Owed>(Region::Seat(seat.clone()))?;
    let mut wakes: Vec<(Time, Id)> = (owed.iter())
        .flat_map(door::owes)
        .filter(|(_, _, owed)| &owed.to == seat)
        .map(|(of, granted, _)| (granted.at, of.clone()))
        .collect();
    wakes.sort();
    Ok(Seen::Wakes(wakes.into_iter().map(|(_, of)| of).collect()))
}
