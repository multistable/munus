// SPDX-License-Identifier: Apache-2.0
//! What lies outside the ledger (§3.3, rule 3): the token each runtime last showed it was issued
//! for each chain, and each resource that keeps the largest token it has seen. The driver plays
//! the runtimes and the resources, as the kit's step `resource` asks; what a resource accepts is
//! the kernel's `seats::token::shown`.

use std::collections::BTreeMap;

use kernel::seats::{read, region, token};
use kernel::shape::ledger::{Id, Name};
use kernel::shape::parties::Principal;
use kernel::shape::seats::{Hold, Token};
use serde_json::{Map, Value, json};

use crate::driver::{Built, Observation};
use crate::kernel::Kernel;

/// What lies outside the ledger: each resource's largest token, and each token last issued.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outside {
    /// Each resource, by its name, with what it keeps.
    pub resources: BTreeMap<String, token::Seen>,
    /// The token last issued to each principal for the chain of each hold.
    pub issued: BTreeMap<(Id, Principal), Token>,
}

/// Records each token a live hold's chain now issues, as each runtime keeps the one last issued
/// to it (§3.3, rule 3).
pub fn issue(space: &mut Kernel) {
    let holds: Vec<Hold> = space
        .state
        .facts
        .values()
        .filter_map(crate::kernel::answer::facts::as_hold)
        .cloned()
        .collect();
    for hold in &holds {
        let Hold::Live(live) = hold else { continue };
        let under: Vec<Hold> = match &live.holder {
            kernel::shape::seats::Holder::Principal(_) => Vec::new(),
            kernel::shape::seats::Holder::Seat(seat) => holds
                .iter()
                .filter(|other| match other {
                    Hold::Live(other) => region::covers(&other.region, seat),
                    Hold::Ended(_) => false,
                })
                .cloned()
                .collect(),
        };
        for (principal, issued) in read::tokens(live, &under) {
            space
                .outside
                .issued
                .insert((live.id.clone(), principal), issued);
        }
    }
}

/// Returns a step's outcome with the tokens its state now issues recorded outside the ledger, as
/// each runtime keeps the one last issued to it.
#[must_use]
pub fn issued(taken: Built<(Kernel, Observation)>) -> Built<(Kernel, Observation)> {
    match taken {
        Built::Answered((mut space, observed)) => {
            issue(&mut space);
            Built::Answered((space, observed))
        }
        Built::NotBuilt(what) => Built::NotBuilt(what),
    }
}

/// Takes the kit's step `resource`, `{"by", "hold", "resource"}`: the principal shows the token
/// last issued to it for the hold's chain at a resource that keeps the largest it has seen; none
/// for any other step.
#[must_use]
pub fn step(space: &Kernel, step: &Map<String, Value>) -> Option<Built<(Kernel, Observation)>> {
    if step.get("do").and_then(Value::as_str) != Some("resource") {
        return None;
    }
    let field = |key: &str| step.get(key).and_then(Value::as_str).map(str::to_owned);
    let (Some(by), Some(hold), Some(resource)) = (field("by"), field("hold"), field("resource"))
    else {
        return Some(Built::NotBuilt(
            "resource: a step that names no principal, hold or resource".to_owned(),
        ));
    };
    let key = (Id(hold), Principal(Name(by)));
    let Some(shown) = space.outside.issued.get(&key).copied() else {
        return Some(Built::NotBuilt(
            "resource: a token never issued to its principal".to_owned(),
        ));
    };
    let mut space = space.clone();
    let seen = space
        .outside
        .resources
        .get(&resource)
        .copied()
        .unwrap_or_default();
    let (accepted, seen) = token::shown(seen, shown);
    space.outside.resources.insert(resource, seen);
    Some(Built::Answered((
        space,
        Observation {
            outcome: "ok".to_owned(),
            refusal: None,
            receipt: Some(json!({"accepted": accepted})),
            entries: Vec::new(),
        },
    )))
}

#[cfg(test)]
mod tests;
