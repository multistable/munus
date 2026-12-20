// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions about gated acts, answered from the driver's space: a gated act by its
//! id, the plan a seat last made under a digest, and a plan's digest, the acts that wait at their
//! gates, and the rules a step that states a gate is answered with. What a waiting act counts in
//! for the repeats guard is the kernel's to say (`guards::counts_waiting`), and `counted` reads it
//! by its keys.

use kernel::shape::act::{Act, Form, Gated};
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Digest, Id};
use kernel::shape::rules::{Gate, Scope};
use kernel::shape::seats::Seat;

use crate::kernel::Kernel;

/// Returns the table a step starts with where it states `gate`: the rules that may match a send
/// already answered, the lines in force and one clause of the charter that gates the send so,
/// since the kit states what a rule decided (§5); an empty table where it states none.
#[must_use]
pub fn ruled(space: &Kernel, gate: Option<Gate>) -> Answers {
    let mut known = Answers::default();
    if let Some(gate) = gate {
        known.put::<kind::Rules>(
            (Scope::Space(space.start.space.clone()), Act::Send),
            space.gating(gate),
        );
    }
    known
}

/// Returns the gated act the plane made under `id`, where the state holds one.
#[must_use]
pub fn found(space: &Kernel, id: &Id) -> Option<Gated> {
    space
        .state
        .facts
        .get(id)
        .and_then(super::facts::as_gated)
        .cloned()
}

/// Returns the plan `seat` last made under `digest`, waiting, passed or ended: the gated act the
/// state's index of that seat and that digest names, read by its id (§5); none where it made none.
#[must_use]
pub fn planned(space: &Kernel, (seat, digest): &(Seat, Digest)) -> Option<Gated> {
    let id = space.state.plans.get(&(seat.clone(), digest.clone()))?;
    found(space, id)
}

/// The digest of a plan: the text of every part of what its digest covers, so that two plans of
/// one form have one digest, and forms that differ in any part have two (§5). It never reads as a
/// selection's.
#[must_use]
pub fn plan_digest(form: &Form) -> Digest {
    Digest(format!("plan:{form:?}"))
}

#[cfg(test)]
mod tests;
