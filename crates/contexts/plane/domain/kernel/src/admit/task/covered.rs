// SPDX-License-Identifier: Apache-2.0
//! The holds by which a seat holds another (§3.1, §4.4): every live hold it holds whose region
//! covers that seat, a region's included. Each is brought up to date before anything rests on it
//! (§8.1, step 4), in the order of the takes that began them (§8.2), and again while an end on the
//! way may have made it due, until none is left to end, so that one past its lease or term holds
//! nothing, whatever the others give; the seat is held while any survives. [`brought`] is the one
//! way any holds are brought up to date until none is left, an act's and the courier's alike, in
//! the one order of [`due::taken`]: a take's chain and the holds of its place together, a send's
//! chain in the capacity it names, the holds that sight or a task rests on, the registration of an
//! act that names no more, and what a release or a revoke must find has not fallen due.

use alloc::vec::Vec;

use crate::admit::due::{self, Fallen};
use crate::seats::region;
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Id, Time};
use crate::shape::seats::{Hold, Holder, Live, Seat};

/// Returns every live hold that `seat` holds and whose region covers one of `tos`, in the order of
/// the takes that began them.
///
/// # Errors
///
/// As [`held`].
pub fn covering<'r>(
    seat: &Seat,
    tos: &[&Seat],
    round: &mut Round<'r>,
) -> Result<Vec<&'r Live>, Stop> {
    let mut lives = held(seat, round)?;
    lives.retain(|live| tos.iter().any(|to| region::covers(&live.region, to)));
    Ok(lives)
}

/// Returns every live hold that `seat` holds, in the order of the takes that began them.
///
/// # Errors
///
/// [`Stop::Ask`] where the holds of the seat are not known; [`Stop::Fault`] for a hold answered as
/// the seat's that another holds, a fault of whoever answered.
pub fn held<'r>(seat: &Seat, round: &mut Round<'r>) -> Result<Vec<&'r Live>, Stop> {
    let held = round.need::<kind::Held>(seat.clone())?;
    let holder = Holder::Seat(seat.clone());
    if held.iter().any(|hold| match hold {
        Hold::Live(live) => live.holder != holder,
        Hold::Ended(_) => false,
    }) {
        return Err(Stop::Fault(Fault(
            "a hold answered as a seat's that another holds",
        )));
    }
    let mut lives: Vec<&'r Live> = held
        .iter()
        .filter_map(|hold| match hold {
            Hold::Live(live) => Some(live),
            Hold::Ended(_) => None,
        })
        .collect();
    lives.sort_by_key(|live| due::taken(live));
    Ok(lives)
}

/// Returns `fallen` once each of `lives` that it does not yet name is brought up to date, in their
/// order, its entries taking the places after those before them; then, while a pass records an
/// end, once every hold it names that still stands is brought up to date again, in the order of
/// the takes that began them, until none is left to end (§8.1, step 4; §8.2, step 1). One end may
/// make another due: a registration's end leaves its seat unattended, and a hold that seat holds
/// whose lease presence breaks lapses (§3.2). An end never un-ends, so no more passes record one
/// than there are holds, and the pass after the last of them records none. A hold already ended on
/// the way is passed over wherever it comes, so that one named twice ends once.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a hold of a role
/// that is not declared; as [`due::fallen`] for the rest.
pub fn brought(
    lives: &[&Live],
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let mut pass: Vec<Live> = lives
        .iter()
        .filter(|live| !fallen.holds.iter().any(|hold| id(hold) == &live.id))
        .map(|live| (*live).clone())
        .collect();
    while !pass.is_empty() {
        let ends = fallen.due.len();
        for live in pass {
            if fallen.ended(&live.id) {
                continue;
            }
            fallen.holds.retain(|hold| id(hold) != &live.id);
            let Some(role) = round.need::<kind::Role>(region::of(&live.region).1.clone())? else {
                return Err(Stop::Fault(Fault("a hold of a role not declared")));
            };
            fallen = due::fallen(role, &[Hold::Live(live)], fallen, at, now, round)?;
        }
        pass = if fallen.due.len() > ends {
            standing(&fallen)
        } else {
            Vec::new()
        };
    }
    Ok(fallen)
}

/// Returns every hold that `fallen` names as still live, in the order of the takes that began
/// them: what a pass brings again once the pass before it recorded an end.
fn standing(fallen: &Fallen) -> Vec<Live> {
    let mut lives: Vec<Live> = fallen
        .holds
        .iter()
        .filter_map(|hold| match hold {
            Hold::Live(live) => Some(live.clone()),
            Hold::Ended(_) => None,
        })
        .collect();
    lives.sort_by_key(due::taken);
    lives
}

/// Returns the hold of `to` that an act is made under, among `lives` once `fallen` is recorded:
/// the one of exactly that seat, else the one taken first; none where none survives.
#[must_use]
pub fn chosen<'r>(lives: &[&'r Live], to: &Seat, fallen: &Fallen) -> Option<&'r Live> {
    let mut standing = lives
        .iter()
        .copied()
        .filter(|live| region::covers(&live.region, to) && !fallen.ended(&live.id));
    let first = standing.next()?;
    Some(
        core::iter::once(first)
            .chain(standing)
            .find(|live| region::exactly(&live.region, to))
            .unwrap_or(first),
    )
}

/// Returns the id of `hold`.
const fn id(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}
