// SPDX-License-Identifier: Apache-2.0
//! What a copy's ending makes of its set, in the one place every ending of a task passes (§4.7,
//! §8.2): a copy under a line is owed to the plane, so its ending is served to the set's tally and
//! never to its sender; where that ending meets the line, or ends the last copy with the line not
//! met, the set closes in the same step, the plane's `close` right after the ending. A close ends
//! each copy still open, `canceled` at the close, where the set's `rest` is `cancel` or its sender
//! canceled it; at the set's deadline a detached copy ends `expired` (§8.2, steps 5 and 6); and the
//! sender is told one ending, the set's. A set whose deadline has come on an act's way closes
//! `expired` first, since a copy names its set (§8.1, step 4). What follows for an act gated after
//! the close is its default's, which is not built: a close on which anything waits stops.
//!
//! A gap the reference model does not have (§8.2, step 3): an act on one copy under a line records
//! first that copy's question gone unanswered alone (`fallen::expire`), and an act on its set none
//! of its copies'. Where the set stays open, the courier's pass or an act on another copy records
//! that one's late; where the set closes on the act's way, at its deadline or by its cancel, the
//! close ends the other copies with their questions unrecorded, and a task that has ended has no
//! clock, so those are lost. No set can be made over the wire, so nobody meets it yet.

use alloc::vec;
use alloc::vec::Vec;

use crate::admit::due::Fallen;
use crate::admit::entry::reaction;
use crate::admit::task::{Ends, Order, alone, ended};
use crate::saying::{ending, set, task};
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Bookmark, Carried, Entry, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::Reaction;
use crate::shape::saying::{Ending, Of, Set};
use crate::shape::task::{Canceled, Ending as Ended, Task};
use crate::shape::turn::{Item, Served};
use crate::time::deadline;

/// Names the reads a copy under a line needs, where `found` is one: its set, the copies of its
/// root, and what waits on the set's close.
pub fn reads(found: &Task, round: &mut Round<'_>) {
    if let Some(id) = &task::history(found).set {
        round.read::<kind::Set>(id.clone());
        round.read::<kind::Copies>(task::message(found).clone());
        round.read::<kind::Waiting>(id.clone());
    }
}

/// How a set's close is recorded (§1.1, §8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// By the plane's own `close`, stating the ending, due at the time it fell due.
    Plane(Time),
    /// By the act that closes it, its sender's `cancel`, whose own entry states the ending.
    Act,
}

/// What a set's close makes in its step: the plane's entries, the facts they make or move, what
/// they serve to seats' heads and what they move of each budget.
#[derive(Clone, Debug, Default)]
pub struct Closes {
    /// The plane's `close`, where it records the close; then the `end` of each copy the close
    /// ends, each followed by the overruns its ending records.
    pub entries: Vec<Entry>,
    /// Each copy the close ends, each task above whose budget an overrun records, and last the set,
    /// closed.
    pub facts: Vec<Fact>,
    /// The set's one `ending`, served to its sender.
    pub served: Vec<Served>,
    /// What each ending of a copy moves of each budget.
    pub budgets: Vec<Carried>,
}

impl Closes {
    /// Returns the verdict of the act at `entry` whose step closes the set as this holds it (§1.1,
    /// §8.2): admitted, the plane's entries right after it, with what they make, serve and move.
    #[must_use]
    pub fn after(self, entry: Entry) -> crate::shape::ask::Verdict {
        let mut done = crate::admit::entry::admitted(entry, self.facts, self.served, None);
        done.follows = self.entries;
        done.budgets = self.budgets;
        done
    }
}

/// Returns what ending `found`, closed as `ends` holds it, makes of its set, where it is a copy
/// under a line (§4.7): its ending served to the set's tally, counted while the set is open where
/// it completed; and the set's close where that meets its line or ends its last copy with its line
/// not met. A task under no line is returned as it is.
///
/// # Errors
///
/// [`Stop::Ask`] where the set, its copies, what waits on it or a budget is not known;
/// [`Stop::NotBuilt`] for a close on which anything waits; [`Stop::Fault`] for a copy whose set the
/// store does not keep.
pub fn told(
    found: &Task,
    mut ends: Ends,
    now: Time,
    moved: &[Carried],
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Ends, Stop> {
    let Some(id) = &task::history(found).set else {
        return Ok(ends);
    };
    let told = set::told(kept(id, round)?, &ends.task);
    let copies = standing(&told, core::slice::from_ref(&ends.task), round)?;
    let Some(ending) = set::closes(&told, &copies) else {
        ends.facts.push(Fact::Set(told));
        return Ok(ends);
    };
    let mut before = moved.to_vec();
    before.extend(ends.budgets.iter().cloned());
    let closes = close(
        told,
        ending,
        Recorded::Plane(now),
        &copies,
        (now, &before),
        order,
        round,
    )?;
    ends.follows.extend(closes.entries);
    ends.facts.extend(closes.facts);
    ends.served.extend(closes.served);
    ends.budgets.extend(closes.budgets);
    Ok(ends)
}

/// Returns what closing `found` with `ending` makes in a step at `now`, recorded as `recorded`
/// says, its copies as `copies` holds them and each budget as `moved` leaves it (§4.7, §8.2): the
/// plane's `close`, where it records it; each copy still open ended at the close, `canceled` where
/// the set's `rest` is `cancel` or its sender canceled it, or `expired` at the set's deadline where
/// it closes at its deadline and its `rest` is `detach`, each ending served to the set's tally;
/// and the set's one `ending` to its sender.
///
/// # Errors
///
/// [`Stop::Ask`] where what waits on the set or a budget is not known; [`Stop::NotBuilt`] for a
/// close on which anything waits, whose default decides what follows (§5); [`Stop::Fault`] for a set
/// that has closed.
pub fn close(
    found: Set,
    ending: Ending,
    recorded: Recorded,
    copies: &[Task],
    (now, moved): (Time, &[Carried]),
    order: &mut Order,
    round: &mut Round<'_>,
) -> Result<Closes, Stop> {
    let id = set::id(&found).clone();
    if !round.need::<kind::Waiting>(id.clone())?.is_empty() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a close of a set on which an act waits, which its default decides (§4.7, §5)",
        )));
    }
    let mut made = Closes::default();
    if let Recorded::Plane(due) = recorded {
        let said = Declared {
            said: vec![Said::Name(Name(set::word(ending).into()))],
            ..Declared::default()
        };
        let mut entry = reaction(Reaction::Close, said, order.next(), now, &[&id]);
        entry.outcome = Outcome::Applied { due };
        made.entries.push(entry);
    }
    let rest = set::closing(&found).rest;
    let at = set::deadline(&found);
    let (sender, _) = set::sender(&found);
    let sender = sender.clone();
    let mut closed = set::closed(found, ending, now).map_err(Stop::Fault)?;
    let mut moved = moved.to_vec();
    for copy in copies.iter().filter(|copy| task::open(copy)) {
        let (how, due, ended_copy) = if set::cancels(ending, rest) {
            let how = Ended::Canceled(Canceled::Close);
            let closed = ending::closed(copy.clone(), how, now).map_err(Stop::Fault)?;
            (how, now, closed)
        } else if let Ending::Expired(_) = ending {
            let closed = deadline::expired(copy.clone(), at).map_err(Stop::Fault)?;
            (Ended::Expired, at, closed)
        } else {
            continue;
        };
        let mut end = ended(task::id(copy), how, now, order);
        end.outcome = Outcome::Applied { due };
        let ends = alone(copy, ended_copy, now, &moved, order, round)?;
        made.entries.push(end);
        made.entries.extend(ends.follows);
        moved.extend(ends.budgets.iter().cloned());
        made.budgets.extend(ends.budgets);
        closed = set::told(closed, &ends.task);
        made.facts.push(Fact::Task(ends.task));
        made.facts.extend(ends.facts);
    }
    made.served.push(Served {
        seat: sender,
        word: Item::Ending,
        fact: id,
    });
    made.facts.push(Fact::Set(closed));
    Ok(made)
}

/// Returns `found` and what fell due, where it is a copy under a line whose set's deadline has come
/// by `now` (§4.7; §8.1, step 4; §8.2, steps 5 and 6): the set closed `expired` with its default,
/// due at its deadline, and its copies ended as the close says, `found` among them, each entry at
/// the place after what fell due before it. A task under no line, or whose set's deadline is still
/// to come, is returned as it is.
///
/// # Errors
///
/// As [`close`]; and [`Stop::Ask`] where the set or its copies are not known, [`Stop::Fault`] for a
/// copy whose set the store does not keep.
pub fn lapsed(
    found: Task,
    fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Task, Fallen), Stop> {
    let Some(id) = task::history(&found).set.clone() else {
        return Ok((found, fallen));
    };
    let mut standing = fallen.returned.clone();
    standing.push(found.clone());
    let (_, fallen) = expired(&id, &standing, fallen, at, now, round)?;
    let closed = fallen
        .expired
        .iter()
        .rev()
        .filter_map(task::of)
        .find(|copy| task::id(copy) == task::id(&found))
        .cloned();
    Ok((closed.unwrap_or(found), fallen))
}

/// Returns the set `id` and what fell due, with its close at its deadline recorded where that has
/// come by `now`, its copies as `standing` and the store hold them (§4.7; §8.1, step 4). A step
/// names one set once: the copy an act is on, or the set a cancel names.
///
/// # Errors
///
/// As [`lapsed`].
pub fn expired(
    id: &Id,
    standing: &[Task],
    mut fallen: Fallen,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Set, Fallen), Stop> {
    let found = kept(id, round)?;
    let Some(due) = set::due(&found, now) else {
        return Ok((found, fallen));
    };
    let copies = self::standing(&found, standing, round)?;
    let default = set::closing(&found).default;
    let mut order = Order(fallen.after(at));
    let step = close(
        found,
        Ending::Expired(default),
        Recorded::Plane(due),
        &copies,
        (now, &fallen.budgets),
        &mut order,
        round,
    )?;
    let Some(closed) = step.facts.iter().rev().find_map(set::of).cloned() else {
        return Err(Stop::Fault(Fault("a close that leaves no set")));
    };
    fallen.due.extend(step.entries);
    fallen.expired.extend(step.facts);
    fallen.served.extend(step.served);
    fallen.budgets.extend(step.budgets);
    Ok((closed, fallen))
}

/// Returns the set `id` as the store keeps it.
///
/// # Errors
///
/// [`Stop::Ask`] where it is not known; [`Stop::Fault`] where the store keeps none.
pub fn kept(id: &Id, round: &mut Round<'_>) -> Result<Set, Stop> {
    round
        .need::<kind::Set>(id.clone())?
        .clone()
        .ok_or(Stop::Fault(Fault(
            "a copy under a set the store does not keep",
        )))
}

/// Returns the copies of `found`, the tasks its root opened, as `moved` holds those that moved
/// earlier in the step and the store holds the rest, in the order its send opened them; none for an
/// ask, which opens no task, and whose root's copies are not asked.
///
/// # Errors
///
/// [`Stop::Ask`] where the copies of its root are not known.
pub fn standing(found: &Set, moved: &[Task], round: &mut Round<'_>) -> Result<Vec<Task>, Stop> {
    match set::held_for(found) {
        Of::Copies(_) => {}
        Of::Ask(_) => return Ok(Vec::new()),
    }
    Ok(round
        .need::<kind::Copies>(set::root(found).clone())?
        .iter()
        .map(|copy| {
            moved
                .iter()
                .rev()
                .find(|now| task::id(now) == task::id(copy))
                .unwrap_or(copy)
                .clone()
        })
        .collect())
}
