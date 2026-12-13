// SPDX-License-Identifier: Apache-2.0
//! Step 1 of a pass (§8.2): the ends of holds by lease or term, each returning what was in hand
//! to its seat, in the order of the takes that began them, until none is left, by the one path an
//! act records them by on its way (`admit::task::covered::brought`). Where a hold's lease and its
//! term end at one instant, its lease's end is recorded (§5).

use alloc::vec::Vec;
use core::slice;

use crate::admit::due::{self, Fallen};
use crate::admit::task::covered;
use crate::seats::region;
use crate::shape::ask::{Held, NotBuilt, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Time};
use crate::shape::seats::{Hold, Live};

/// Names the reads that the end of the live hold `live` rests on: its role, then what its lease
/// reads, and the tasks held under it where its end has come by what is known.
pub fn reads(live: &Live, now: Time, round: &mut Round<'_>) {
    let Some(Some(role)) = round.read::<kind::Role>(region::of(&live.region).1.clone()) else {
        return;
    };
    due::reads(role, slice::from_ref(&Hold::Live(live.clone())), round);
    due::sourced(role, live, now, round);
}

/// The words of the end of a hold at the end of its source, which a pass has not built.
const SOURCE: &str = "the end of a hold at the end of its source (§5; §8.2, step 1), which the model does not record";

/// Returns what fell due after `fallen` on the live holds `lives`, brought up to date in the order
/// of the takes that began them ([`due::taken`]) and again while a pass records an end, until none
/// is left, by `covered::brought`, as an act's step 4 brings its own (§8.1, step 4; §8.2, step 1):
/// a registration's end leaves its seat unattended, and a hold that seat holds whose lease
/// presence breaks lapses at the same pass, before the deadline of a task held under it. Its
/// entries take the places after `at` (§1.1). A hold the step has not built is held in `held` and
/// the rest are brought without it: one that names a source (§5), which a hold the kernel makes
/// never does; and one whose way to its end, brought alone, meets what is not built.
///
/// # Errors
///
/// As `covered::brought`, where the holds it has built meet what is not built only together; and
/// [`Stop::Fault`] for a hold whose role is not declared, and for one whose role has neither a
/// lease nor a term, which falls due at no time.
pub fn ended(
    mut lives: Vec<&Live>,
    fallen: &Fallen,
    (at, now): (Bookmark, Time),
    round: &mut Round<'_>,
    held: &mut Vec<Held>,
) -> Result<Fallen, Stop> {
    lives.retain(|live| {
        let sourced = live.source.is_some();
        if sourced {
            held.push(Held {
                fact: live.id.clone(),
                words: SOURCE,
            });
        }
        !sourced
    });
    lives.sort_by_key(|live| due::taken(live));
    for live in &lives {
        let role = due::declared(live, "a hold whose role is not declared", round)?;
        if crate::seats::read::due(role, live).is_none() {
            return Err(super::no_time());
        }
    }
    match covered::brought(&lives, fallen.clone(), at, now, round) {
        Err(Stop::NotBuilt(_)) => {}
        brought => return brought,
    }
    let mut built = Vec::with_capacity(lives.len());
    for live in lives {
        match covered::brought(&[live], fallen.clone(), at, now, round) {
            Ok(_) => built.push(live),
            Err(Stop::NotBuilt(NotBuilt(words))) => held.push(Held {
                fact: live.id.clone(),
                words,
            }),
            Err(stop) => return Err(stop),
        }
    }
    covered::brought(&built, fallen.clone(), at, now, round)
}
