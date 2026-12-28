// SPDX-License-Identifier: Apache-2.0
//! Each custody a read of a task gives (§4.5, §13), in the kit's words: by the kernel's own functions
//! over the turns and the entries the space holds, as the machine makes them over the store.

use kernel::ledger::State;
use kernel::saying::custody::had::{self, Pull, Seen};
use kernel::saying::task;
use kernel::saying::turn;
use kernel::shape::act::Act;
use kernel::shape::ledger::{Entry, Id};
use kernel::shape::task::{Changed, Task};
use kernel::shape::turn::Turn;
use serde_json::{Value, json};

use crate::driver::{Built, Fault};
use crate::kernel::spell::text;

/// Returns `read`, what a reader sees of the task `id`, with each custody that `state` says the task
/// has had; as it is where the reader sees no task, or the read is not built.
///
/// # Errors
///
/// A [`Fault`] for a pull that saw a revision at which the ledger holds no entry.
pub fn named(read: Built<Value>, id: Option<&Id>, state: &State) -> Result<Built<Value>, Fault> {
    let (Built::Answered(Value::Object(mut read)), Some(found)) = (
        read.clone(),
        id.and_then(|id| state.facts.get(id)).and_then(task::of),
    ) else {
        return Ok(read);
    };
    let turns: Vec<Turn> = (state.turns.values())
        .filter(|kept| turn::tasks(turn::fetched(kept)).contains(&task::id(found)))
        .cloned()
        .collect();
    let mut pulls = Vec::new();
    for pull in had::pulls(found, &turns) {
        pulls.push((pull, seen(found, &pull, state)?));
    }
    let shown = had::shown(found, &pulls);
    let had = had::custodies(found, &shown).into_iter().map(|kept| {
        json!({
            "seat": text(&kept.seat),
            "handed_at": kept.handed.map(|at| at.0),
            "taken_at": kept.taken.map(|at| at.0),
            "shown_at": kept.shown.map(|at| at.0),
            "ended": kept.ended.map(|(how, _)| ended(how)),
            "ended_at": kept.ended.map(|(_, at)| at.0),
        })
    });
    read.insert("custodies".to_owned(), had.collect());
    Ok(Built::Answered(Value::Object(read)))
}

/// Returns what the entries of `state` say of the one that `pull`, a pull of `found`, saw.
fn seen(found: &Task, pull: &Pull, state: &State) -> Result<Seen, Fault> {
    let entry = (state.entries.iter())
        .find(|entry| entry.revision == pull.revision)
        .ok_or_else(|| {
            Fault(format!(
                "a pull that saw the revision {}, which no entry has",
                pull.revision.0
            ))
        })?;
    let takes = |later: &&Entry| {
        later.act == Act::Take
            && later.revision > entry.revision
            && later.time == entry.time
            && (later.effects.iter()).any(|effect| effect.fact == *task::id(found))
    };
    let later = if had::shared(found, entry.time) {
        state.entries.iter().filter(takes).count()
    } else {
        0
    };
    Ok(Seen {
        made: entry.time,
        later,
    })
}

/// How a custody ended, in the kit's word.
const fn ended(how: Changed) -> &'static str {
    match how {
        Changed::Released => "released",
        Changed::Transferred => "transferred",
        Changed::Returned => "returned",
        Changed::TakenBack => "taken_back",
        Changed::Ended => "ended",
    }
}
