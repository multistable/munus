// SPDX-License-Identifier: Apache-2.0
//! The groups of the measures over live facts that a task and a gated act count in (§1.4, §6.7):
//! the caps on open tasks and their shares, and the repeats guard.

use alloc::vec;
use alloc::vec::Vec;

use crate::rules::caps;
use crate::rules::guards::{Guard, group, measure, repeats};
use crate::saying::task::{self, Position};
use crate::shape::act::{Opens, Waiting};
use crate::shape::ledger::{Counts, Digest};
use crate::shape::parties::{Author, Party};
use crate::shape::saying::Message;
use crate::shape::seats::Seat;
use crate::shape::task::Task;

/// Returns each group a task counts in, with what it counts there once and since when (§1.4,
/// §6.7): while it is unattended, in `unattended`, and while it reads as gated, in `gated`, each at
/// its address and at its address and the principal that sent it (`caps`); and while it is either,
/// where its sender is a seat, in `repeats` by [`group`], by what its message said as the task
/// keeps it, else as `message`, its message, says, its message once whatever its copies: a task
/// gated at a cap counts for the repeats guard (§6.7). Each count runs since it started.
#[must_use]
pub fn counts(task: &Task, message: Option<&Message>) -> Vec<Counts> {
    let envelope = task::envelope(task);
    let to = task::to(task);
    let since = envelope.lifetime.started;
    let principal = crate::parties::principal(&envelope.source.author);
    let at = |guard: Guard| {
        let once = task::id(task);
        let mut groups = vec![caps::at(to)];
        groups.extend(principal.map(|principal| caps::mine(to, principal)));
        groups.into_iter().map(move |group| Counts {
            measure: measure(guard),
            group,
            once: once.clone(),
            since,
        })
    };
    let gated = task::position(task) == Position::Gated;
    let mut counts = Vec::new();
    if task::unattended(task) {
        counts.extend(at(Guard::Unattended));
    }
    if gated {
        counts.extend(at(Guard::Gated));
    }
    let said = (task::history(task).said.as_ref()).or_else(|| {
        message
            .filter(|message| message.id == *task::message(task))
            .map(|message| &message.content)
    });
    if let (true, Some(Party::Seat(from)), Some(content)) = (
        task::unattended(task) || gated,
        task::sender(envelope),
        said,
    ) {
        let about = envelope.about.as_ref().map(|about| &about.fact);
        counts.push(Counts {
            measure: repeats(),
            group: group(from, to, content, about),
            once: task::message(task).clone(),
            since,
        });
    }
    counts
}

/// Returns each group a gated act that waits at its gate counts in (§5, §6.7): where its author
/// acts as a seat, in `repeats` by [`group`] about nothing, at its address, or at each address of
/// a plan, itself once, since its admission.
#[must_use]
pub fn counts_waiting(waiting: &Waiting) -> Vec<Counts> {
    let seat = match &waiting.author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => seat,
        Author::Owner(_) | Author::Plane(_) => return Vec::new(),
    };
    let said = |to: &Seat, content: &Digest| Counts {
        measure: repeats(),
        group: group(seat, to, content, None),
        once: waiting.id.clone(),
        since: waiting.admitted,
    };
    match &waiting.opens {
        Opens::Send(send) => vec![said(&send.to, &send.content)],
        Opens::Plan(plan) => (plan.form.to.iter())
            .map(|to| said(to, &plan.form.content))
            .collect(),
    }
}
