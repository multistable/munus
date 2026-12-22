// SPDX-License-Identifier: Apache-2.0
//! The reaction to a restore (§1.1; §8.2; §9, clause 4): once a copy of the ledger is put back,
//! the plane records the restore, one generation on and past every revision issued before it, and
//! then the end of each hold the copy holds live, each an entry of its own, so that every hold made
//! under an earlier generation has ended and must be taken again. Each end is a lapse that states
//! `generation`, due at the restore, and returns what was in hand to its seat (§3.3, rule 5); its
//! place keeps its `delay`. The holds end in the order of the takes that began them, as every end
//! the plane records does.
//!
//! The copy is the state the decider reads: every answer is the copy's. What it cannot read there is
//! what happened: the place of the last entry issued before the restore, which a copy taken earlier
//! does not hold, and the space. The ids the plane makes of a task and the rest are counted outside
//! the revision and stay; a hold's id is counted with the ledger and comes back with the copy (§9,
//! clause 3), which is its caller's to keep.
//!
//! A restore is decided whole: it records every end or none. So a hold whose end it has not built
//! stops it as not built: one that names a source (§5), whose end ends what was made in it, and a
//! registration with a door, whose end moves what waits behind the door (§8.4).

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::{due, entry};
use crate::ledger::order;
use crate::saying::custody;
use crate::seats::end;
use crate::shape::ask::{Decider, NotBuilt, Reacted, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Entry, Fact, Name, Space, Time};
use crate::shape::machine::Reaction;
use crate::shape::seats::{Ending, Hold, Holder, Lapse, Live, Region};

/// What happened: a copy of the space's ledger was put back. The space, and the place of the last
/// entry issued before the restore, whatever the copy holds (§1.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restored {
    /// The space restored.
    pub space: Space,
    /// The place of the last entry issued before the restore: the space's generation then, and the
    /// highest revision it issued.
    pub issued: Bookmark,
}

/// The decider of the plane's reaction to a restore (§9, clause 4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Restore;

/// The words of a restore that meets a hold that names a source.
const SOURCE: &str = "a restore that ends a hold made under a source (§5; §9, clause 4)";

/// The words of a restore that meets a registration with a door.
const DOOR: &str = "a restore that ends a registration with a door (§8.4; §9, clause 4)";

impl Decider for Restore {
    type Happened = Restored;
    type Output = Reacted;

    fn reads(restored: &Restored, _: Time, round: &mut Round<'_>) {
        let Some(roles) = round.read::<kind::Roles>(()) else {
            return;
        };
        for role in roles {
            let Some(holds) = round.read::<kind::Overlapping>(every(&restored.space, role)) else {
                continue;
            };
            for live in standing(holds) {
                round.read::<kind::Sourced>(live.id.clone());
                if let Holder::Principal(_) = live.holder {
                    round.read::<kind::Door>(live.id.clone());
                }
            }
        }
    }

    fn checks(restored: &Restored, now: Time, round: &mut Round<'_>) -> Result<Reacted, Stop> {
        let lives = lives(restored, round)?;
        let place = order::restored(restored.issued.generation, restored.issued.revision);
        let mut due = vec![begun(place, now)];
        let mut ended = Vec::with_capacity(lives.len());
        let mut returned = Vec::new();
        let ending = Ending::Lapse(Lapse::Restore);
        let mut at = place;
        for live in lives {
            at = order::next(at);
            due.push(due::end_of(live, &ending, at, (now, now)));
            ended.push(Fact::Hold(end::ended(live, now, ending.clone())));
            let held = round.need::<kind::Sourced>(live.id.clone())?;
            let back = custody::returned(held, now).map_err(Stop::Fault)?;
            returned.extend(back.into_iter().map(Fact::Task));
        }
        ended.extend(returned);
        Ok(Reacted {
            due,
            facts: ended,
            heads: Vec::new(),
            budgets: Vec::new(),
            doors: Vec::new(),
            ended: Vec::new(),
            calls: Vec::new(),
            held: Vec::new(),
        })
    }
}

/// Returns every live hold of the copy, of each role the space declares, in the order of the takes
/// that began them ([`due::taken`]).
///
/// # Errors
///
/// [`Stop::Ask`] where the roles, their holds, the tasks held under one or a registration's door
/// are not known; [`Stop::NotBuilt`] for a hold that names a source, and for a registration with a
/// door.
fn lives<'r>(restored: &Restored, round: &mut Round<'r>) -> Result<Vec<&'r Live>, Stop> {
    let mut lives: Vec<&'r Live> = Vec::new();
    for role in round.need::<kind::Roles>(())? {
        let holds = round.need::<kind::Overlapping>(every(&restored.space, role))?;
        lives.extend(standing(holds));
    }
    for live in &lives {
        if live.source.is_some() {
            return Err(Stop::NotBuilt(NotBuilt(SOURCE)));
        }
        if let Holder::Principal(_) = live.holder
            && round.need::<kind::Door>(live.id.clone())?.is_some()
        {
            return Err(Stop::NotBuilt(NotBuilt(DOOR)));
        }
    }
    lives.sort_by_key(|live| due::taken(live));
    Ok(lives)
}

/// The region of every seat of `role` in `space`.
fn every(space: &Space, role: &Name) -> Region {
    Region::All {
        space: space.clone(),
        role: role.clone(),
    }
}

/// The restore's own entry, at `place`, recorded and due at `now`: the plane's, stating the
/// generation it begins (§1.1; §9, clause 4), under the id `entry::reaction` derives from the kind
/// of reaction and that generation (§8.2).
fn begun(place: Bookmark, now: Time) -> Entry {
    let generation = i64::try_from(place.generation.0).unwrap_or(i64::MAX);
    let declared = Declared {
        said: vec![Said::Number(generation)],
        ..Declared::default()
    };
    entry::reaction(Reaction::Restore, declared, place, now, &[])
}

/// The live holds among `holds`, in their order.
fn standing(holds: &[Hold]) -> impl Iterator<Item = &Live> {
    holds.iter().filter_map(|hold| match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    })
}
