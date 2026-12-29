// SPDX-License-Identifier: Apache-2.0
//! The deciders of a door and a card (§3.4, §8.4): what the plane keeps of each, as a [`Heard`].
//! Each is heard from the registrant of the registration it names, which is live: a hold that is
//! not the principal's, or no live hold, is refused `not_holder`, whether or not the id names a
//! hold (§3.4); a binding, which a principal holds by attending its seat, is refused
//! `not_a_registration`, since only a registration has a door. Each takes no revision. A door that
//! pushes the task's content stops as not built: what a push carries and charges is not. A door
//! opened wakes each task waiting under its registration's region, found by one read by overlap
//! of regions: it falls due when the door may first hand it, so the courier's next pass hands it
//! (§8.4, rule 2). That pass keys each woken task's key, so that a door opened over a backlog
//! builds its queue there once, and writes each woken task again, so that it falls due by its own
//! clock from then on (`react::waiting`). A door opened wakes, by a second read of its region,
//! each task there owed a wake that waits for a door, whatever its position, a closed task's
//! included: it falls due at once, and the next pass calls its wake (rule 7); and it brings each address there where a wake is owed, as does each time a card there says
//! that what runs there may be woken. A door opened again
//! keeps the hands outstanding at it, and has as many at once as it says now: its hands fall due by
//! that from the opening on (`seats::door::reopened`; rule 4).

use alloc::vec::Vec;

use crate::rules::wakes::lapsed;
use crate::saying::task;
use crate::seats::door::{self, Carding, Opening};
use crate::shape::ask::{Decider, Heard, NotBuilt, Round, Stop, kind};
use crate::shape::hand::{Carries, Hands};
use crate::shape::ledger::{Id, Name, Signalled, Time};
use crate::shape::machine::{Refusal, Values};
use crate::shape::parties::Credential;
use crate::shape::seats::wakes::{Looked, Wakes};
use crate::shape::seats::{Door, Hold, Holder, Region};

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
        round.read::<kind::Hands>(opening.registration.clone());
        if let Some(Some(Hold::Live(live))) = round.read::<kind::Hold>(opening.registration.clone())
        {
            round.read::<kind::Owed>(live.region.clone());
            round.read::<kind::Waking>(live.region.clone());
            if let Some(waiting) = round.read::<kind::Under>(live.region.clone()) {
                for found in waiting {
                    let key = (opening.registration.clone(), task::to(found).clone());
                    round.read::<kind::Keyed>(key);
                }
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
        let card = round.need::<kind::Card>(opening.registration.clone())?;
        let door = door::door(opening, card.as_ref());
        let before = round.need::<kind::Hands>(opening.registration.clone())?;
        let hands = door::reopened(before.clone(), &door);
        let wakes = wakes(&door, &hands, now, round)?;
        let fall = door::due(&hands).filter(|due| door::due(before) != Some(*due));
        let addresses = addresses(&opening.registration, now, round)?;
        Ok(heard(Ok(door::opened(door, (wakes, addresses), fall, now))))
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
        let addresses = if door::wakeable(&carding.card) {
            addresses(&carding.registration, now, round)?
        } else {
            Vec::new()
        };
        Ok(heard(Ok(door::described(carding, addresses, now))))
    }
}

/// Returns each task under the region of `door`'s registration that `door`, whose hands are
/// `hands`, wakes, with when it falls due there: each waiting to be handed, when the door may first
/// hand it, and never later than it falls due by its own clock, but none already due as soon (§8.4,
/// rule 2); and each, whatever its position, owed a wake that waits for a door, at once, so that its
/// wake is called at the courier's next pass (rule 7). Each is found by one read, by overlap of
/// regions.
///
/// # Errors
///
/// [`Stop::Ask`] where the registration, what waits under it or the last hand at a key is not
/// known.
fn wakes(
    door: &Door,
    hands: &Hands,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<(Id, Time)>, Stop> {
    let registration = &door.registration;
    let live = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) => live,
        Some(Hold::Ended(_)) | None => return Ok(Vec::new()),
    };
    let waiting = round.need::<kind::Under>(live.region.clone())?;
    let mut wakes = Vec::new();
    for found in waiting {
        let key = task::to(found);
        let last = round.need::<kind::Keyed>((registration.clone(), key.clone()))?;
        let at = door::when(door, hands, key, last.as_ref(), now);
        let history = task::history(found);
        let own = [
            task::deadline(task::envelope(found)),
            history.pause.reply.map(|open| open.by),
        ];
        let at = own.into_iter().flatten().fold(at, Time::min);
        if history.hands.next.is_none_or(|next| next > at) {
            wakes.push((task::id(found).clone(), at));
        }
    }
    let awaiting = round.need::<kind::Owed>(live.region.clone())?;
    for found in (awaiting.iter()).filter(|found| door::awaits(found, &live.region, now)) {
        wakes.retain(|(id, _)| id != task::id(found));
        wakes.push((task::id(found).clone(), now));
    }
    Ok(wakes)
}

/// Returns each address under the region of `registration` at which a wake is owed, as [`owed`].
///
/// # Errors
///
/// [`Stop::Ask`] where the registration, or what is owed under it, is not known.
fn addresses(
    registration: &Id,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<(Id, Looked)>, Stop> {
    match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) => owed(core::slice::from_ref(&live.region), now, round),
        Some(Hold::Ended(_)) | None => Ok(Vec::new()),
    }
}

/// Returns each address under one of `regions` at which a wake asked less than a day before `now` is
/// owed, by what is kept of it, found by one read of each by overlap of regions: each is looked at at
/// once (§8.4, rule 7).
///
/// # Errors
///
/// [`Stop::Ask`] where what is owed there, or what happened there, is not known.
pub(crate) fn owed(
    regions: &[Region],
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<(Id, Looked)>, Stop> {
    for region in regions {
        round.read::<kind::Waking>(region.clone());
    }
    let mut owed = Vec::new();
    for region in regions {
        let waking = round.need::<kind::Waking>(region.clone())?;
        let stands = |wakes: &&Wakes| !(wakes.requests.iter()).all(|request| lapsed(request, now));
        owed.extend(waking.iter().filter(stands));
    }
    for wakes in &owed {
        round.read::<kind::Looked>(wakes.id.clone());
    }
    let mut addresses = Vec::new();
    for wakes in owed {
        let was = *round.need::<kind::Looked>(wakes.id.clone())?;
        let brought = was.map_or(0, |was| was.brought).saturating_add(1);
        let looked = Looked {
            brought,
            over: wakes.moved,
            next: now,
        };
        addresses.push((wakes.id.clone(), looked));
    }
    Ok(addresses)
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
