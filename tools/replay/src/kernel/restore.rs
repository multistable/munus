// SPDX-License-Identifier: Apache-2.0
//! A backup and a restore (§9, clause 4). The driver plays the store: a backup keeps a copy of the
//! ledger and of what is kept with it, a hold's count among them; a restore puts that copy back,
//! and keeps what lies outside the revision as it stands: the ledger's time, the counts of every
//! other id the plane makes, the tokens issued and the resources (§9, clause 3). What the plane
//! records of the restore is the kernel's decider `Restore`, over the copy, its outcome folded by
//! the kernel's own `ledger::reacted`.

use kernel::ledger::{self, State};
use kernel::react::restore::{Restore, Restored};
use kernel::shape::ledger::{Bookmark, Generation, Revision};
use serde_json::{Map, Value};

use crate::driver::{Built, Fault, Observation};
use crate::kernel::{Kernel, answer::Handed, converse, observe};

/// The word of the kind whose count is kept with the ledger (§9, clause 3).
const HOLD: &str = "hold";

/// A copy of the space as a backup takes it: the ledger and what is kept with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Copy {
    /// The state.
    pub state: State,
    /// The count of the holds made, which is kept with the ledger.
    pub holds: Option<u64>,
}

/// Takes a backup, `{"do": "backup"}`, or a restore, `{"do": "restore"}`; none for any other step.
///
/// # Errors
///
/// A [`Fault`] where the decider's answers at a restore do not fit together, or its outcome cannot
/// be spelled.
#[must_use]
pub fn step(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    backup(space, step).map(Ok).or_else(|| restore(space, step))
}

/// Takes a backup, `{"do": "backup"}`: a copy of the ledger is kept, the last one only, and nothing
/// is recorded; none for any other step.
#[must_use]
fn backup(space: &Kernel, step: &Map<String, Value>) -> Option<Built<(Kernel, Observation)>> {
    if step.get("do").and_then(Value::as_str) != Some("backup") {
        return None;
    }
    if let Some(field) = step.keys().find(|key| key.as_str() != "do") {
        return Some(Built::NotBuilt(format!("backup: the field `{field}`")));
    }
    let mut space = space.clone();
    space.backup = Some(Box::new(Copy {
        state: space.state.clone(),
        holds: space.made.get(HOLD).copied(),
    }));
    Some(Built::Answered((space, ok())))
}

/// Takes a restore, `{"do": "restore"}`: the last backup's copy is put back, and the kernel's
/// `Restore` records the restore over it, folded in; none for any other step. A restore with no
/// backup before it is not built, and so is one the kernel has not built, in its words.
///
/// # Errors
///
/// A [`Fault`] where the decider's answers do not fit together, or its outcome cannot be spelled.
fn restore(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    if step.get("do").and_then(Value::as_str) != Some("restore") {
        return None;
    }
    if let Some(field) = step.keys().find(|key| key.as_str() != "do") {
        return Some(Ok(Built::NotBuilt(format!("restore: the field `{field}`"))));
    }
    let Some(copy) = space.backup.as_deref() else {
        return Some(Ok(Built::NotBuilt(
            "restore: a restore with no backup before it".to_owned(),
        )));
    };
    let restored = Restored {
        space: space.start.space.clone(),
        issued: issued(&space.state),
    };
    let mut put = space.clone();
    put.state = copy.state.clone();
    // What was shown is kept with the generation it was reported in, and one of another reads as
    // none.
    put.state.places.clear();
    put.state.reported.clear();
    match copy.holds {
        Some(holds) => put.made.insert(HOLD.to_owned(), holds),
        None => put.made.remove(HOLD),
    };
    let mut handed = Handed::new();
    Some(
        converse::<Restore>(&restored, &put, &mut handed).and_then(|reacted| match reacted {
            Built::Answered(reacted) => {
                let observed = observe::reacted(&reacted, &put.state)?;
                put.state = ledger::reacted(put.state, &reacted);
                Ok(Built::Answered((put, observed)))
            }
            Built::NotBuilt(what) => Ok(Built::NotBuilt(format!("restore: {what}"))),
        }),
    )
}

/// The place of the last entry `state` issued, or the start of the first generation where it
/// issued none: the last entry issued before a restore stands in the state the restore replaces,
/// since the ledger only grows between two restores, and a restore's own entries stand past every
/// one issued before it.
fn issued(state: &State) -> Bookmark {
    state.entries.last().map_or(
        Bookmark {
            generation: Generation(1),
            revision: Revision(0),
        },
        |entry| Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        },
    )
}

/// The observation of a step that records nothing.
fn ok() -> Observation {
    Observation {
        outcome: "ok".to_owned(),
        refusal: None,
        receipt: None,
        entries: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
