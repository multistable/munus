// SPDX-License-Identifier: Apache-2.0
//! A read of a seat's news (§4.6, §13): what its head was served past the position shown at the
//! seat, but the work there, each item with the cursor that its mark holds, the space's generation
//! and the item's place on the head. It moves nothing: only a report does.

use crate::project::Seen;
use crate::saying::turn::news;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::seats::Seat;
use crate::shape::turn::Cursor;

/// Names what a read of the news of `seat` rests on: its head, the position shown there and the
/// revision it is read at.
pub(super) fn reads(seat: &Seat, round: &mut Round<'_>) {
    round.read::<kind::Head>(seat.clone());
    round.read::<kind::Place>(seat.clone());
    round.read::<kind::Revision>(());
}

/// What a party of `seat` sees of its news.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
pub(super) fn seen(seat: &Seat, round: &mut Round<'_>) -> Result<Seen, Stop> {
    let head = round.need::<kind::Head>(seat.clone())?;
    let place = *round.need::<kind::Place>(seat.clone())?;
    let generation = round.need::<kind::Revision>(())?.generation;
    let mark = |position| Cursor {
        generation,
        position,
    };
    Ok(Seen::News(
        (news::past(head, place).into_iter())
            .map(|(at, served)| (mark(at), served.clone()))
            .collect(),
    ))
}
