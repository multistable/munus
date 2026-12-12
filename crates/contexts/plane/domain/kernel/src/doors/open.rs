// SPDX-License-Identifier: Apache-2.0
//! The deciders of a door and a card (§3.4, §8.4): what the plane keeps of each, as a [`Heard`].
//! Each is heard from the registrant of the registration it names, which is live: a hold that is
//! not the principal's, or no live hold, is refused `not_holder`, whether or not the id names a
//! hold (§3.4); a binding, which a principal holds by attending its seat, is refused
//! `not_a_registration`, since only a registration has a door. Each takes no revision. A door that
//! pushes the task's content stops as not built: what a push carries and charges is not.

use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::door::{self, Carding, Opening};
use crate::shape::ask::{Decider, Heard, NotBuilt, Round, Stop, kind};
use crate::shape::hand::Carries;
use crate::shape::ledger::{Id, Name, Signalled, Time};
use crate::shape::machine::{Refusal, Values};
use crate::shape::parties::Credential;
use crate::shape::seats::{Hold, Holder, Region};
use crate::shape::turn::Item;

/// The decider of a door opened on a registration (§3.4, §8.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Open;

/// The decider of a registration's card (§8.4, §12).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Describe;

impl Decider for Open {
    type Happened = Opening;
    type Output = Heard;

    fn reads(opening: &Opening, _now: Time, round: &mut Round<'_>) {
        if !reads(&opening.credential, &opening.registration, round) {
            return;
        }
        round.read::<kind::Card>(opening.registration.clone());
        if let Some(Some(Hold::Live(live))) = round.read::<kind::Hold>(opening.registration.clone())
            && let Region::Seat(seat) = &live.region
            && let Some(head) = round.read::<kind::Head>(seat.clone())
        {
            for served in head.iter().filter(|served| served.word == Item::Task) {
                round.read::<kind::Task>(served.fact.clone());
            }
        }
    }

    fn checks(opening: &Opening, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        if let Err(refusal) = registrant(&opening.credential, &opening.registration, round)? {
            return Ok(heard(Err(refusal)));
        }
        if opening.carries == Carries::Push {
            return Err(Stop::NotBuilt(NotBuilt(
                "a door that pushes the task's content (§8.4, rule 2)",
            )));
        }
        if waiting(&opening.registration, round)? {
            return Err(Stop::NotBuilt(NotBuilt(
                "a door opened at a seat where a task already waits, which the courier hands \
                 only once it comes back to its seat (§8.4)",
            )));
        }
        let card = round.need::<kind::Card>(opening.registration.clone())?;
        Ok(heard(Ok(door::opened(opening, card.as_ref(), now))))
    }
}

impl Decider for Describe {
    type Happened = Carding;
    type Output = Heard;

    fn reads(carding: &Carding, _now: Time, round: &mut Round<'_>) {
        reads(&carding.credential, &carding.registration, round);
    }

    fn checks(carding: &Carding, now: Time, round: &mut Round<'_>) -> Result<Heard, Stop> {
        if let Err(refusal) = registrant(&carding.credential, &carding.registration, round)? {
            return Ok(heard(Err(refusal)));
        }
        Ok(heard(Ok(door::described(carding, now))))
    }
}

/// Returns whether a task waits at the one seat `registration` covers, as its head was served it.
/// A registration of a prefix is not read: what waits under it is found by no read.
///
/// # Errors
///
/// [`Stop::Ask`] where the head or a task served to it is not known.
fn waiting(registration: &Id, round: &mut Round<'_>) -> Result<bool, Stop> {
    let live = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) => live,
        Some(Hold::Ended(_)) | None => return Ok(false),
    };
    let seat = match &live.region {
        Region::Seat(seat) => seat,
        Region::Prefix {
            space: _,
            role: _,
            prefix: _,
        }
        | Region::Interval {
            space: _,
            role: _,
            within: _,
            from: _,
            to: _,
        }
        | Region::All { space: _, role: _ } => return Ok(false),
    };
    let head = round.need::<kind::Head>(seat.clone())?;
    for served in head.iter().filter(|served| served.word == Item::Task) {
        if let Some(found) = round.need::<kind::Task>(served.fact.clone())?
            && task::position(found) == task::Position::Waiting
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Names the reads whose registrant a signal on `registration` checks, and says whether the hold
/// is known to be a live binding or registration, whose further reads its decider may name.
fn reads(credential: &Credential, registration: &Id, round: &mut Round<'_>) -> bool {
    let principal = round.read::<kind::Principal>(credential.clone());
    let Some(Some(Hold::Live(live))) = round.read::<kind::Hold>(registration.clone()) else {
        return false;
    };
    if let (Holder::Seat(seat), Some((principal, _))) = (&live.holder, principal) {
        round.read::<kind::Chain>((principal.clone(), seat.clone(), None));
    }
    true
}

/// Returns whether the principal of `credential` is the registrant of `registration`, a live
/// registration: `not_holder` where the hold is none, has ended, or is neither its own nor a
/// binding at a seat it attends; `not_a_registration` for a binding at a seat it attends (§3.4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
fn registrant(
    credential: &Credential,
    registration: &Id,
    round: &mut Round<'_>,
) -> Result<Result<(), Refusal>, Stop> {
    let (principal, _) = round.need::<kind::Principal>(credential.clone())?;
    let live = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) => live,
        Some(Hold::Ended(_)) | None => return Ok(Err(refusal("not_holder"))),
    };
    match &live.holder {
        Holder::Principal(holder) if holder == principal => Ok(Ok(())),
        Holder::Principal(_) => Ok(Err(refusal("not_holder"))),
        Holder::Seat(seat) => {
            let chain = round.need::<kind::Chain>((principal.clone(), seat.clone(), None))?;
            Ok(Err(refusal(if chain.is_some() {
                "not_a_registration"
            } else {
                "not_holder"
            })))
        }
    }
}

/// The refusal of `code`, with no rule and no values.
fn refusal(code: &str) -> Refusal {
    Refusal {
        code: Name(code.into()),
        rule: None,
        values: Values::None,
    }
}

/// What a door's or a card's decider decides: its value kept, or its refusal, and nothing that
/// follows.
fn heard(kept: Result<Signalled, Refusal>) -> Heard {
    Heard {
        kept: kept.map(Some),
        due: Vec::new(),
        facts: Vec::new(),
        heads: Vec::new(),
    }
}
