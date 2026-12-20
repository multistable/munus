// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a gated act and of the draw it holds (§5, §8.3). Only its author and
//! those whose record would let it pass see a gated act. Its author, reading as the seat it acted
//! as, sees it whole in every position, and the draw it holds while it waits and once it ended
//! without passing, when that draw is released; once it passed, its task carries the draw, and
//! the act holds none. A witness's read stops as not built. Any other reader sees nothing of it,
//! in every position, as of an id that names no gated act, so that it cannot tell that one exists
//! (§8.1, whose before what). Who is a witness is the approval's own rule, [`witness::may`], read
//! as the seat the reader reads as: an act that waits on a judged clause, a set or its author's
//! `apply`, as a plan does, has none.

use crate::project::Seen;
use crate::shape::act::{Gated, Waits};
use crate::shape::ask::{NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Id, Meter};
use crate::shape::parties::{Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::seats::Seat;
use crate::time::{gated, witness};

/// Who reads a gated act: the principal, and the seat it reads as.
pub type Reading<'a> = (&'a Principal, &'a Seat);

/// What `reading` sees of the gated act `id`: the act whole where it is its author; nothing where
/// it may not let it pass, or no gated act has that id.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a reader whose
/// record would let it pass.
pub fn seen(id: &Id, reading: Reading<'_>, round: &mut Round<'_>) -> Result<Seen, Stop> {
    Ok(authored(id, reading, round)?.map_or(Seen::Nothing, |found| Seen::Gated(found.clone())))
}

/// What `reading` sees of the draw the gated act `id` holds on `meter`: where it is its author, the
/// budget as the act holds it while it waits and once it ended, and nothing once it passed; nothing
/// where it may not let it pass, no gated act has that id, or it holds nothing on that meter.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a reader whose
/// record would let it pass.
pub fn budget(
    id: &Id,
    meter: &Meter,
    reading: Reading<'_>,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    match authored(id, reading, round)? {
        Some(Gated::Waiting(_) | Gated::Ended(_)) => Ok(round
            .need::<kind::Budget>((id.clone(), meter.clone()))?
            .clone()
            .map_or(Seen::Nothing, Seen::Budget)),
        Some(Gated::Passed(_)) | None => Ok(Seen::Nothing),
    }
}

/// Returns the gated act `id` where `reading` is its author, as the seat it acted as; none where
/// no gated act has that id, and none where the reader may not let it pass, so that the two
/// cannot be told apart. Whether it may is asked of the space of the seat it reads as, whose
/// owner stands in where the gate names no witness, as an approval made as that seat asks it.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a reader whose
/// record would let it pass.
fn authored<'r>(
    id: &Id,
    (principal, seat): Reading<'_>,
    round: &mut Round<'r>,
) -> Result<Option<&'r Gated>, Stop> {
    let Some(found) = round.need::<kind::Gated>(id.clone())? else {
        return Ok(None);
    };
    let by = gated::author(found);
    let is = match by {
        Author::Principal {
            principal: who,
            seat: acted,
            capacity: _,
            chain: _,
        } => who == principal && acted == seat,
        Author::Owner(_) | Author::Plane(_) => false,
    };
    if is {
        return Ok(Some(found));
    }
    let owner = round.need::<kind::Owner>(Scope::Space(seat.space.clone()))?;
    if witness::may(by, waits(found), principal, owner.as_ref()).is_ok() {
        Err(Stop::NotBuilt(NotBuilt(
            "a read of a gated act by one whose record would let it pass",
        )))
    } else {
        Ok(None)
    }
}

/// What the gated act `found` waits for, or waited for, in its position.
const fn waits(found: &Gated) -> &Waits {
    match found {
        Gated::Waiting(act) => &act.waits,
        Gated::Passed(act) => &act.waits,
        Gated::Ended(act) => &act.waits,
    }
}
