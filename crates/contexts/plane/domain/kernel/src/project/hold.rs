// SPDX-License-Identifier: Apache-2.0
//! A read of a hold (§3.3, §8.3), which its holder alone sees.

use alloc::vec::Vec;

use crate::project::Seen;
use crate::seats::{read, region};
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::parties::Principal;
use crate::shape::seats::{Hold, Holder, Seat};

/// The stop of a reader of a hold that it does not hold.
pub(super) const NOT_HOLDER: &str = "a reader that does not hold the hold it reads";

/// What a reader sees of a hold: its holder sees it whole, with the token each principal
/// acting under it shows while it is live, for a binding by the holds of the seat holding it.
pub(super) fn seen(
    hold: &Hold,
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    let (holder, covered) = read::held(hold);
    let holds = match holder {
        Holder::Principal(who) => who == principal && region::covers(covered, seat),
        Holder::Seat(who) => who == seat,
    };
    if !holds {
        return Err(Stop::NotBuilt(NotBuilt(NOT_HOLDER)));
    }
    let tokens = match hold {
        Hold::Live(live) => match &live.holder {
            Holder::Principal(_) => read::tokens(live, &[]),
            Holder::Seat(holder) => {
                read::tokens(live, round.need::<kind::Holders>(holder.clone())?)
            }
        },
        Hold::Ended(_) => Vec::new(),
    };
    Ok(Seen::Hold {
        hold: hold.clone(),
        tokens,
    })
}
