// SPDX-License-Identifier: Apache-2.0
//! Each kind of fact the world reads out of its state, by the fact's own case, the copies a
//! message opened, and what waits on a set's close.

use munus_kernel::ledger::State;
use munus_kernel::saying::task;
use munus_kernel::shape::act::{Gated, Waits};
use munus_kernel::shape::ledger::{Entry, Fact, Id};
use munus_kernel::shape::saying::{Message, Set};
use munus_kernel::shape::seats::Hold;
use munus_kernel::shape::task::Task;

/// The task a fact is, where it is one.
pub const fn as_task(fact: &Fact) -> Option<&Task> {
    match fact {
        Fact::Task(found) => Some(found),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The hold a fact is, where it is one.
pub const fn as_hold(fact: &Fact) -> Option<&Hold> {
    match fact {
        Fact::Hold(hold) => Some(hold),
        Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The message a fact is, where it is one.
pub const fn as_message(fact: &Fact) -> Option<&Message> {
    match fact {
        Fact::Message(message) => Some(message),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The tasks the message `id` opened, in the order the entry that made it names them.
pub fn copies(state: &State, id: &Id) -> Vec<Task> {
    let named = |entry: &&Entry| entry.effects.iter().any(|effect| effect.fact == *id);
    let Some(made) = state.entries.iter().find(named) else {
        return Vec::new();
    };
    made.effects
        .iter()
        .filter_map(|effect| state.facts.get(&effect.fact).and_then(as_task))
        .filter(|found| task::message(found) == id)
        .cloned()
        .collect()
}

/// The set a fact is, where it is one.
pub const fn as_set(fact: &Fact) -> Option<&Set> {
    match fact {
        Fact::Set(found) => Some(found),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Message(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}

/// The gated acts that wait on the close of the set `id`, in the order of their ids (§5).
pub fn waiting(state: &State, id: &Id) -> Vec<Id> {
    state
        .facts
        .values()
        .filter_map(as_gated)
        .filter_map(|gated| match gated {
            Gated::Waiting(waiting) if waiting.waits == Waits::Set(id.clone()) => {
                Some(waiting.id.clone())
            }
            Gated::Waiting(_) | Gated::Passed(_) | Gated::Ended(_) => None,
        })
        .collect()
}

/// The gated act a fact is, where it is one.
pub const fn as_gated(fact: &Fact) -> Option<&Gated> {
    match fact {
        Fact::Gated(gated) => Some(gated),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Message(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}
