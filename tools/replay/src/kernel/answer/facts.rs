// SPDX-License-Identifier: Apache-2.0
//! The facts the driver's space holds, read by their kind: a message, a task, a hold and a set by
//! id; the tasks a message opened and those held under a hold; and what waits on a set's close.

use kernel::saying::task;
use kernel::shape::act::{Gated, Waiting, Waits};
use kernel::shape::ledger::{Entry, Fact, Id};
use kernel::shape::saying::Set;
use kernel::shape::seats::{Hold, Live};
use kernel::shape::task::Task;

use crate::kernel::Kernel;

/// A set by its id.
#[must_use]
pub fn set<'a>(space: &'a Kernel, id: &Id) -> Option<&'a Set> {
    space.state.facts.get(id).and_then(kernel::saying::set::of)
}

/// The gated act a fact is, where it is one.
#[must_use]
pub const fn as_gated(fact: &Fact) -> Option<&Gated> {
    match fact {
        Fact::Gated(gated) => Some(gated),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The gated acts that wait at their gates, in the order of their ids (§5).
pub fn waiting_acts(space: &Kernel) -> impl Iterator<Item = &Waiting> {
    space
        .state
        .facts
        .values()
        .filter_map(as_gated)
        .filter_map(|gated| match gated {
            Gated::Waiting(waiting) => Some(waiting),
            Gated::Passed(_) | Gated::Ended(_) => None,
        })
}

/// The gated acts that wait on the close of the set `id`, in the order of their ids (§5).
#[must_use]
pub fn waiting(space: &Kernel, id: &Id) -> Vec<Id> {
    waiting_acts(space)
        .filter(|waiting| waiting.waits == Waits::Set(id.clone()))
        .map(|waiting| waiting.id.clone())
        .collect()
}

/// The tasks a holder has in hand under the hold `id`, whose custody's source it is, in the order
/// of their ids.
#[must_use]
pub fn sourced(space: &Kernel, id: &Id) -> Vec<Task> {
    space
        .state
        .facts
        .values()
        .filter_map(as_task)
        .filter(|found| task::custody(found).is_some_and(|custody| custody.source == *id))
        .cloned()
        .collect()
}

/// The tasks the message `id` opened, in the order the entry that made it names them.
#[must_use]
pub fn copies(space: &Kernel, id: &Id) -> Vec<Task> {
    let named = |entry: &&Entry| entry.effects.iter().any(|effect| effect.fact == *id);
    let Some(made) = space.state.entries.iter().find(named) else {
        return Vec::new();
    };
    made.effects
        .iter()
        .filter_map(|effect| found_task(space, &effect.fact))
        .filter(|found| task::message(found) == id)
        .cloned()
        .collect()
}

/// A task by its id.
#[must_use]
pub fn found_task<'a>(space: &'a Kernel, id: &Id) -> Option<&'a Task> {
    space.state.facts.get(id).and_then(as_task)
}

/// The hold a fact is, where it is one.
#[must_use]
pub const fn as_hold(fact: &Fact) -> Option<&Hold> {
    kernel::seats::read::hold(fact)
}

/// The task a fact is, where it is one.
#[must_use]
pub const fn as_task(fact: &Fact) -> Option<&Task> {
    kernel::saying::task::of(fact)
}

/// A message by its id.
#[must_use]
pub fn message<'a>(space: &'a Kernel, id: &Id) -> Option<&'a kernel::shape::saying::Message> {
    space
        .state
        .facts
        .get(id)
        .and_then(kernel::saying::send::message_of)
}

#[cfg(test)]
mod tests;

/// A hold, where it is live.
#[must_use]
pub const fn live(hold: &Hold) -> Option<&Live> {
    match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    }
}

/// The entries recorded under `id`, of whichever author, in the order of the ledger.
#[must_use]
pub fn recorded_under(space: &Kernel, id: &Id) -> Vec<Entry> {
    (space.state.entries.iter())
        .filter(|entry| entry.id == *id)
        .cloned()
        .collect()
}
