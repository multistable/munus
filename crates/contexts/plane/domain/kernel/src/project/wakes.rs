// SPDX-License-Identifier: Apache-2.0
//! What a seat's party sees of the wakes owed at it (§8.4, rule 7): the tasks at the seat to which
//! a wake is owed, by their ids, in the order owed. A task's wake is owed from its grant until a
//! door answers `ok`, or its fold ends after a call; a closed task is owed none.

use crate::project::Seen;
use crate::saying::task;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::seats::Seat;

/// Names the read of the wakes owed at `seat`.
pub fn reads(seat: &Seat, round: &mut Round<'_>) {
    round.read::<kind::Owed>(seat.clone());
}

/// What is seen of the wakes owed at `seat`: the ids of the tasks they are owed to, in order.
///
/// # Errors
///
/// [`Stop::Ask`] where the tasks owed a wake at the seat are not known.
pub fn seen(seat: &Seat, round: &mut Round<'_>) -> Result<Seen, Stop> {
    let owed = round.need::<kind::Owed>(seat.clone())?;
    Ok(Seen::Wakes(
        owed.iter().map(|found| task::id(found).clone()).collect(),
    ))
}
