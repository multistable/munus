// SPDX-License-Identifier: Apache-2.0
//! The properties of saying and owing that this section holds (§11): P2, P4, P6, P11, P12 and P16,
//! each a plain function over a state, or over a state and the one before it, which states its
//! terms itself and asks no function of the kernel what they mean. A walk through the deciders
//! calls them after each step.

use std::collections::BTreeSet;

use munus_kernel::ledger::State;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::{Label, Said};
use munus_kernel::shape::ledger::{Entry, Fact, Id};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::{Author, Party};
use munus_kernel::shape::saying::{Counted, Message, Of, Set};
use munus_kernel::shape::task::{History, Task};
use munus_kernel::shape::turn::Item;

/// Returns each task the state holds, by its id, with whether it is open and the number of
/// custodians it has: one in hand or at work, none with the plane or closed.
fn tasks(state: &State) -> Vec<(&Id, &Task, bool, usize)> {
    state
        .facts
        .iter()
        .filter_map(|(id, fact)| match fact {
            Fact::Task(found) => Some((id, found)),
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .map(|(id, found)| {
            let (open, custodians) = match found {
                Task::Gated(_) | Task::Waiting(_) => (true, 0),
                Task::Taken(_) | Task::Working(_) => (true, 1),
                Task::Closed(_) => (false, 0),
            };
            (id, found, open, custodians)
        })
        .collect()
}

/// Returns whether `entry` ends the task `id`: the plane's `end` of it, or the act that ends it
/// by its own entry, a refusal by the seat addressed or a cancel by the party it is owed to.
fn ends(entry: &Entry, id: &Id) -> bool {
    let names = entry.effects.iter().any(|effect| effect.fact == *id);
    let stated = |word: &str| {
        entry.declared.said
            == [Said::Name(munus_kernel::shape::ledger::Name(
                word.to_owned(),
            ))]
    };
    names
        && (matches!(entry.act, Act::Reaction(Reaction::End))
            || (entry.act == Act::Refuse && stated("refused"))
            || (entry.act == Act::Cancel && stated("canceled")))
}

/// P2, nothing is lost: every open task is with the plane or with one custodian, whose custody
/// came from a hold the state knows; every open task has no ending in the ledger, and every task
/// that is not open has exactly one.
pub fn p2(state: &State) -> Result<(), String> {
    for (id, found, open, custodians) in tasks(state) {
        if custodians > 1 {
            return Err(format!("P2: {} has {custodians} custodians", id.0));
        }
        let source = match found {
            Task::Taken(taken) => Some(&taken.custody.source),
            Task::Working(working) => Some(&working.custody.source),
            Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => None,
        };
        if let Some(source) = source
            && !matches!(state.facts.get(source), Some(Fact::Hold(_)))
        {
            return Err(format!(
                "P2: {} is held under {}, which is no hold",
                id.0, source.0
            ));
        }
        let endings = state.entries.iter().filter(|entry| ends(entry, id)).count();
        match (open, endings) {
            (true, 0) | (false, 1) => {}
            (true, _) => return Err(format!("P2: {} is open with {endings} endings", id.0)),
            (false, _) => return Err(format!("P2: {} is closed with {endings} endings", id.0)),
        }
    }
    Ok(())
}

/// P4, endings: from `before` to `after`, a task closed in `before` is the same in `after`, and
/// no task is ended twice in the ledger.
pub fn p4(before: &State, after: &State) -> Result<(), String> {
    for (id, found, open, _) in tasks(before) {
        if !open && after.facts.get(id) != Some(&Fact::Task(found.clone())) {
            return Err(format!("P4: {}, closed, changed", id.0));
        }
    }
    for (id, _, _, _) in tasks(after) {
        let endings = after.entries.iter().filter(|entry| ends(entry, id)).count();
        if endings > 1 {
            return Err(format!("P4: {} ended {endings} times", id.0));
        }
    }
    Ok(())
}

/// P11, no debt without an act: a task that is `working` has, in the ledger, an act of an agent
/// on it for the seat that takes it on: a report on work, which states nothing, a message about
/// it, which states `about`, or a take made in the capacity of a seat that parties hold (§4.4).
pub fn p11(state: &State) -> Result<(), String> {
    for (id, found, _, _) in tasks(state) {
        match found {
            Task::Working(_) => {}
            Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Closed(_) => continue,
        }
        let acted = state.entries.iter().any(|entry| {
            let by_agent = match &entry.author {
                Author::Principal {
                    principal: _,
                    seat: _,
                    capacity,
                    chain: _,
                } => Some(capacity.is_some()),
                Author::Owner(_) | Author::Plane(_) => None,
            };
            let report = entry.act == Act::Report && entry.declared.said.is_empty();
            let about = munus_kernel::shape::ledger::Name("about".to_owned());
            let message = entry.act == Act::Send
                && entry.declared.said == [Said::Name(about)]
                && !by_sender(entry, found);
            let take = entry.act == Act::Take && by_agent == Some(true);
            entry.effects.iter().any(|effect| effect.fact == *id)
                && by_agent.is_some()
                && (report || message || take)
        });
        if !acted {
            return Err(format!(
                "P11: {} is working, and no agent acted on it",
                id.0
            ));
        }
    }
    Ok(())
}

/// The party a fact's envelope names under `label`, where it names one.
fn party(envelope: &munus_kernel::shape::envelope::Envelope, label: Label) -> Option<&Party> {
    envelope
        .parties
        .iter()
        .find(|(named, _)| *named == label)
        .map(|(_, party)| party)
}

/// Returns whether `entry` was made as the seat that `found` was sent as.
fn by_sender(entry: &Entry, found: &Task) -> bool {
    let sender = party(history_of(found).1, Label::Creditor);
    match &entry.author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => sender == Some(&Party::Seat(seat.clone())),
        Author::Owner(_) | Author::Plane(_) => false,
    }
}

/// Returns what `found` holds whatever its position, with its envelope.
fn history_of(found: &Task) -> (&History, &munus_kernel::shape::envelope::Envelope) {
    match found {
        Task::Gated(task) => (&task.history, &task.envelope),
        Task::Waiting(task) => (&task.history, &task.envelope),
        Task::Taken(task) => (&task.history, &task.envelope),
        Task::Working(task) => (&task.history, &task.envelope),
        Task::Closed(task) => (&task.history, &task.envelope),
    }
}

/// Returns each message the state holds, by its id.
fn messages(state: &State) -> Vec<(&Id, &Message)> {
    state
        .facts
        .iter()
        .filter_map(|(id, fact)| match fact {
            Fact::Message(message) => Some((id, message)),
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .collect()
}

/// P12, one record: whatever is owed is exactly one task, so every task names a message the state
/// holds, no two tasks are owed for one message at one address, and a message that joined a task
/// is no task's message; and no message has a position, a deadline or an ending, so its envelope
/// states no end.
pub fn p12(state: &State) -> Result<(), String> {
    let held: BTreeSet<&Id> = messages(state).into_iter().map(|(id, _)| id).collect();
    let mut owed = BTreeSet::new();
    for (id, found, _, _) in tasks(state) {
        let (message, to) = match found {
            Task::Gated(task) => (&task.message, &task.to),
            Task::Waiting(task) => (&task.message, &task.to),
            Task::Taken(task) => (&task.message, &task.to),
            Task::Working(task) => (&task.message, &task.to),
            Task::Closed(task) => (&task.message, &task.to),
        };
        if !held.contains(message) {
            return Err(format!(
                "P12: {} names {}, which is no message",
                id.0, message.0
            ));
        }
        if !owed.insert((message, to)) {
            return Err(format!("P12: {} is owed twice at one address", message.0));
        }
    }
    for (id, found, _, _) in tasks(state) {
        for message in &history_of(found).0.joined {
            if owed.iter().any(|(owing, _)| *owing == message) {
                return Err(format!(
                    "P12: {}, joined to {}, is owed as a task",
                    message.0, id.0
                ));
            }
        }
    }
    for (id, message) in messages(state) {
        if !message.envelope.lifetime.ends.is_empty() {
            return Err(format!("P12: the message {} has an end", id.0));
        }
    }
    Ok(())
}

/// Returns whether `entry` closes the set `id`: the plane's `close` of it, or its sender's `cancel`
/// naming it, which states `canceled`.
fn closes(entry: &Entry, id: &Id) -> bool {
    let names = entry.effects.iter().any(|effect| effect.fact == *id);
    let canceled = munus_kernel::shape::ledger::Name("canceled".to_owned());
    names
        && (entry.act == Act::Reaction(Reaction::Close)
            || (entry.act == Act::Cancel && entry.declared.said == [Said::Name(canceled)]))
}

/// P6, closing: from `before` to `after`, a set closed in `before` keeps its ending, the time it
/// closed and what it counted, so nothing counts after the close; no set counts one principal
/// twice; the ledger closes each set at most once, and a closed set exactly once; and its sender's
/// head was served one `ending` of the set where it closed, none while it is open, and none of a
/// copy under it, so under a line its sender is told one ending.
pub fn p6(before: &State, after: &State) -> Result<(), String> {
    for (id, fact) in &before.facts {
        if let Fact::Set(Set::Closed(was)) = fact {
            let stands = if let Some(Fact::Set(Set::Closed(now))) = after.facts.get(id) {
                (now.ending, now.ended, &now.tally.counted)
                    == (was.ending, was.ended, &was.tally.counted)
            } else {
                false
            };
            if !stands {
                return Err(format!("P6: {}, closed, changed what it closed with", id.0));
            }
        }
    }
    for (id, fact) in &after.facts {
        let Fact::Set(found) = fact else {
            continue;
        };
        let (sender, counted, copies, closed) = match found {
            Set::Open(open) => (&open.sender, &open.tally.counted, &open.of, false),
            Set::Closed(was) => (&was.sender, &was.tally.counted, &was.of, true),
        };
        let copies = match copies {
            Of::Copies(copies) => copies.as_slice(),
            Of::Ask(_) => &[],
        };
        let twice = match counted {
            Counted::Principals(principals) => {
                principals.iter().collect::<BTreeSet<_>>().len() != principals.len()
            }
            Counted::Addresses(addresses) => {
                addresses.iter().collect::<BTreeSet<_>>().len() != addresses.len()
            }
            Counted::Answers(answers) => {
                let principals = answers.iter().map(|(principal, _)| principal);
                principals.collect::<BTreeSet<_>>().len() != answers.len()
            }
        };
        if twice {
            return Err(format!("P6: {} counts a principal twice", id.0));
        }
        let closings = after
            .entries
            .iter()
            .filter(|entry| closes(entry, id))
            .count();
        if closings != usize::from(closed) {
            return Err(format!("P6: {} is closed by {closings} entries", id.0));
        }
        let head = after.heads.get(sender).cloned().unwrap_or_default();
        let told = head
            .iter()
            .filter(|item| item.word == Item::Ending && item.fact == *id)
            .count();
        if told != usize::from(closed) {
            return Err(format!("P6: {}'s sender was told {told} endings", id.0));
        }
        if head
            .iter()
            .any(|item| item.word == Item::Ending && copies.contains(&item.fact))
        {
            return Err(format!("P6: {}'s sender was told a copy's ending", id.0));
        }
    }
    Ok(())
}

/// P16, joining: every message that joined a task still open was served to the task's other
/// party's head as `joined`, and is to one of the task's two parties; the message's being shown,
/// or carried in a brief, is the runtime's and the door's.
pub fn p16(state: &State) -> Result<(), String> {
    for (id, found, open, _) in tasks(state) {
        if !open {
            continue;
        }
        let (history, envelope) = history_of(found);
        let parties = [
            party(envelope, Label::Creditor),
            party(envelope, Label::Debtor),
        ];
        for joined in &history.joined {
            let Some(Fact::Message(message)) = state.facts.get(joined) else {
                return Err(format!(
                    "P16: {}, joined to {}, is no message",
                    joined.0, id.0
                ));
            };
            if !parties.contains(&Some(&message.to)) {
                return Err(format!("P16: {} is to neither party of {}", joined.0, id.0));
            }
            let Party::Seat(to) = &message.to else {
                return Err(format!("P16: {} is to no seat", joined.0));
            };
            let served = state.heads.get(to).is_some_and(|head| {
                head.iter()
                    .any(|item| item.word == Item::Joined && item.fact == *joined)
            });
            if !served {
                return Err(format!(
                    "P16: {} was never served to {}'s head",
                    joined.0, to.point.0
                ));
            }
        }
    }
    Ok(())
}
