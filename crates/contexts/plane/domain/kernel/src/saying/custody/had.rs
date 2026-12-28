// SPDX-License-Identifier: Apache-2.0
//! What a task's read says of each custody the task has had (§4.5, §13): the seat that held it, its
//! milestones, and how and when it ended. `handed`, `taken` and the end are the custody's own.
//! `shown` is worked out, and nothing more is stored for it: of the pulls that fetched the task, the
//! first that saw it under that custody.
//!
//! A turn keeps, of each of its pulls, the revision that the pull saw, and a custody the time of its
//! take. So a pull is placed by the entry at that revision ([`Seen`]): under the last custody taken
//! by that entry's second, less one for each take of the task that the ledger holds after the entry
//! in the same second. Whoever answers a read gives the entries; this says which it needs
//! ([`pulls`], [`shared`], [`settled`]) and what they come to ([`shown`], [`custodies`]).

use alloc::vec::Vec;

use crate::saying::{task, turn};
use crate::shape::ledger::{Revision, Time};
use crate::shape::seats::Seat;
use crate::shape::task::{Changed, Custodian, Custody, Former, Task};
use crate::shape::turn::{Fetched, Turn};

/// A custody a task has had, as a read of the task gives it (§13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The seat that held it.
    pub seat: Seat,
    /// When the plane recorded the hand its take answered; none for a take by act.
    pub handed: Option<Time>,
    /// When it was taken.
    pub taken: Option<Time>,
    /// When it was first shown, where a pull under it fetched the task.
    pub shown: Option<Time>,
    /// How it ended and when; none while it lasts.
    pub ended: Option<(Changed, Time)>,
}

/// A pull that fetched a task: when its turn opened, and the revision it saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pull {
    /// When its turn opened.
    pub opened: Time,
    /// The revision it saw.
    pub revision: Revision,
}

/// What the ledger says of the entry at the revision a pull saw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// When the entry was made.
    pub made: Time,
    /// How many takes of the task the ledger holds after it in the same second; it is asked only
    /// where the task was taken more than once in that second ([`shared`]), and is 0 elsewhere.
    pub later: usize,
}

/// Returns the pulls that fetched `found`, of `turns`, every turn that ever fetched it, in the order
/// of what they saw, which is the order of the custodies they are under: so none after the first
/// under the last custody ([`settled`]) says anything more.
#[must_use]
pub fn pulls(found: &Task, turns: &[Turn]) -> Vec<Pull> {
    let id = task::id(found);
    let mut pulls: Vec<Pull> = Vec::new();
    for kept in turns {
        let opened = match kept {
            Turn::Open(open) => open.opened,
            Turn::Ended(ended) => ended.opened,
        };
        let of_it = turn::fetched(kept).iter().filter(|pull| pull.task == *id);
        pulls.extend(of_it.map(|Fetched { task: _, revision }| Pull {
            opened,
            revision: *revision,
        }));
    }
    pulls.sort_by_key(|pull| (pull.revision, pull.opened));
    pulls
}

/// Returns whether `found` was taken more than once in the second `at`, so that an entry made in it
/// does not say alone which custody held the task then.
#[must_use]
pub fn shared(found: &Task, at: Time) -> bool {
    let taken = held(found).filter(|custody| custody.milestones.taken == Some(at));
    taken.count() > 1
}

/// Returns whether a pull of `found` that saw `seen` is under the last custody the task has had, so
/// that no later pull says when an earlier one was shown.
#[must_use]
pub fn settled(found: &Task, seen: Seen) -> bool {
    under(found, seen).is_some_and(|under| under.saturating_add(1) == held(found).count())
}

/// Returns when each custody of `found`, oldest first, was first shown (§4.5): by the first of
/// `pulls`, in their order, that saw the task under it, the later of when that pull's turn opened and
/// of when the entry it saw was made; none where no pull did.
#[must_use]
pub fn shown(found: &Task, pulls: &[(Pull, Seen)]) -> Vec<Option<Time>> {
    let mut shown: Vec<Option<Time>> = held(found).map(|_| None).collect();
    for (pull, seen) in pulls {
        if let Some(under) = under(found, *seen).and_then(|under| shown.get_mut(under)) {
            under.get_or_insert(pull.opened.max(seen.made));
        }
    }
    shown
}

/// Returns which custody of `found`, counted from the oldest, held the task at the entry that `seen`
/// says: the last taken by that entry's second, less one for each take after it in that second.
fn under(found: &Task, seen: Seen) -> Option<usize> {
    let taken = held(found)
        .filter(|custody| custody.milestones.taken.is_some_and(|at| at <= seen.made))
        .count();
    taken.checked_sub(seen.later.saturating_add(1))
}

/// Returns each custody `found` has had, oldest first, as a read of it gives it (§13), first shown
/// as `shown` says of each in that order ([`shown`]).
#[must_use]
pub fn custodies(found: &Task, shown: &[Option<Time>]) -> Vec<Kept> {
    let ended = task::history(found).formers.iter().map(
        |Former {
             custody: _,
             ended,
             changed,
         }| Some((*changed, *ended)),
    );
    let shown = shown.iter().copied().chain(core::iter::repeat(None));
    (held(found).zip(ended.chain(core::iter::repeat(None))))
        .zip(shown)
        .map(|((custody, ended), shown)| Kept {
            seat: match &custody.custodian {
                Custodian::Runtime(runtime) => runtime.seat.clone(),
                Custodian::Seat { seat, principal: _ } => seat.clone(),
            },
            handed: custody.milestones.handed,
            taken: custody.milestones.taken,
            shown,
            ended,
        })
        .collect()
}

/// Returns each custody `found` has had, oldest first, the one it is in last.
fn held(found: &Task) -> impl Iterator<Item = &Custody> {
    (task::history(found).formers.iter())
        .map(|former| &former.custody)
        .chain(task::custody(found))
}
