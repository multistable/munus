// SPDX-License-Identifier: Apache-2.0
//! Step 2 of a pass (§8.2): the expiry of each gated act that still waits, a plan's among them,
//! after the ends of holds, in the order they were admitted, each as an approval records it on
//! its way (§5): the plane's `end`, `expired`, due at its expiry, at the place after what fell due
//! before it; the act ended, its author told `ending`, and the draw it held released. A gated act
//! is admitted by its act's entry recorded `gated` under its author's key, and that entry's place in
//! the ledger orders it.

use alloc::vec::Vec;

use crate::acts::{keyed, recorded_under};
use crate::admit::due::Fallen;
use crate::admit::send::approval;
use crate::shape::act::{Gated, Opens, Waiting};
use crate::shape::ask::{Fault, Round, Stop, kind};
use crate::shape::ledger::{Bookmark, Outcome, Time};

/// Names the reads that the end of `waiting` at its expiry rests on: the entries under its act,
/// which order it, and the draw it holds on each meter.
pub fn reads(waiting: &Waiting, round: &mut Round<'_>) {
    round.read::<kind::Entries>(waiting.act.clone());
    if let Opens::Send(send) = &waiting.opens {
        for budget in &send.budgets {
            round.read::<kind::Budget>((waiting.id.clone(), budget.meter.clone()));
        }
    }
}

/// Returns what fell due after `fallen` on the gated acts `owed`, each still waiting: each one's
/// end at its expiry, where it has come by `now`, in the order they were admitted, each entry
/// taking the place after what fell due before it.
///
/// # Errors
///
/// [`Stop::Ask`] where the entries that admitted an act, or what its end moves, are not known; as
/// `approval::expire`; and [`Stop::Fault`] for an act that no entry under its act admitted.
pub fn expired(
    owed: &[&Waiting],
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Fallen, Stop> {
    let mut placed = Vec::with_capacity(owed.len());
    for waiting in owed {
        placed.push((admitted(waiting, round)?, *waiting));
    }
    placed.sort_by_key(|(place, _)| *place);
    for (_, waiting) in placed {
        (_, fallen) = approval::expire(Gated::Waiting(waiting.clone()), fallen, at, now, round)?;
    }
    Ok(fallen)
}

/// Returns the place in the ledger of the entry that admitted `waiting`: its act's, recorded
/// `gated` under its author's key (§9, clause 3), since the entries under its act's id are any
/// author's who used that id.
///
/// # Errors
///
/// [`Stop::Ask`] where the entries under its act are not known; [`Stop::Fault`] where none of them
/// was recorded `gated` under its author's key.
pub(super) fn admitted(waiting: &Waiting, round: &mut Round<'_>) -> Result<Bookmark, Stop> {
    let key = keyed(&waiting.author, &waiting.act);
    round
        .need::<kind::Entries>(waiting.act.clone())?
        .iter()
        .find(|entry| {
            entry.outcome == Outcome::Gated
                && key
                    .as_ref()
                    .is_some_and(|key| recorded_under(entry).as_ref() == Some(key))
        })
        .map(|entry| Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        })
        .ok_or(Stop::Fault(Fault(
            "a gated act that no entry under its act admitted",
        )))
}
