// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a gated act and of the draw it holds (§5, §8.3). Only its author and
//! those whose record would let it pass see a gated act. Its author, reading as the seat it acted
//! as, sees it whole in every position, and the draw it holds while it waits and once it ended
//! without passing, when that draw is released; once it passed, its task carries the draw, and
//! the act holds none. A witness's read stops as not built, and so does every read but its
//! author's of an act that waits on a judged clause, which the holders of its judging role see
//! (§5), a sight nothing builds. Any other reader sees nothing of it, in every position, as of an
//! id that names no gated act, and asks what a read of that id asks, round by round, so that it
//! cannot tell that one exists (§8.1, whose before what). Who is a witness is the approval's own
//! rule, [`witness::may`], read as the seat the reader reads as: an act that waits on a set or on
//! its author's `apply`, as a plan does, has none.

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

/// The stop of a read by one whose record would let a gated act pass.
const WITNESS: &str = "a read of a gated act by one whose record would let it pass";

/// The stop of a read by any reader but its author of a gated act that waits on a judged clause.
const JUDGED: &str =
    "a read of a gated act that waits on a judged clause, by any reader but its author";

/// Names the owner of the space of the seat a reader reads as, which a read of a gated act or of
/// a draw asks whatever its id names, so that the questions of a read of a gated act's id are
/// those of an id that names none, round by round (§8.1, whose before what).
pub(super) fn owner(seat: &Seat, round: &mut Round<'_>) {
    round.read::<kind::Owner>(space(seat));
}

/// What `reading` sees of the gated act `id`: the act whole where it is its author; nothing where
/// it may not let it pass, or no gated act has that id.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a reader whose
/// record would let it pass, and for any reader but its author of an act that waits on a judged
/// clause.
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
/// record would let it pass, and for any reader but its author of an act that waits on a judged
/// clause.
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
/// record would let it pass, and for any reader but its author of an act that waits on a judged
/// clause.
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
    let waits = gated::waits(found);
    let may = match waits {
        Waits::Judged(_) => return Err(Stop::NotBuilt(NotBuilt(JUDGED))),
        Waits::Approval(_) | Waits::Set(_) | Waits::Apply => {
            let owner = round.need::<kind::Owner>(space(seat))?;
            witness::may(by, waits, principal, owner.as_ref())
        }
    };
    if may.is_ok() {
        Err(Stop::NotBuilt(NotBuilt(WITNESS)))
    } else {
        Ok(None)
    }
}

/// The scope a reader asks who may let a gated act pass of: the space of the seat it reads as.
fn space(seat: &Seat) -> Scope {
    Scope::Space(seat.space.clone())
}
