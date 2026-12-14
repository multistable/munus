// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a turn its registration pulled (§4.6): the turn, and whether it is open.

use crate::project::Seen;
use crate::saying::turn;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::ledger::{Generation, Id, Name, Time};
use crate::shape::seats::{Hold, Live};

/// What a reader sees of a turn its registration pulled (§4.6): the turn, and whether it is open
/// at `now`: not ended, within its hour, and its registration live at the turn's incarnation.
pub fn seen(
    (registration, incarnation, name): (&Id, Generation, &Name),
    now: Time,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    let key = (registration.clone(), incarnation, name.clone());
    let Some(found) = round.need::<kind::Turn>(key)? else {
        return Ok(Seen::Nothing);
    };
    let live = live(round.need::<kind::Hold>(registration.clone())?.as_ref());
    let open = turn::open(found, now) && live.is_some_and(|live| live.generation == incarnation);
    Ok(Seen::Turn {
        turn: found.clone(),
        open,
    })
}

/// Returns a hold, where it is live.
const fn live(hold: Option<&Hold>) -> Option<&Live> {
    match hold {
        Some(Hold::Live(live)) => Some(live),
        Some(Hold::Ended(_)) | None => None,
    }
}
