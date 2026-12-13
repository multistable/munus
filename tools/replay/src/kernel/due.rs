// SPDX-License-Identifier: Apache-2.0
//! A step of time, and the courier's pass. At a step of time the clock moves on, and nothing else:
//! what falls due on the facts an act names is the kernel's to record on the act's way (§8.1, step
//! 4), and every other fact, and every read, is read as it stands; what falls due with no act is
//! the courier's (§8.2), whose pass is the kernel's decider `React`, its outcome folded by the
//! kernel's own `ledger::reacted`.

use kernel::ledger;
use kernel::react::React;
use kernel::shape::ledger::Time;
use serde_json::{Map, Value};

use crate::driver::{Built, Fault, Observation};
use crate::kernel::answer::Handed;
use crate::kernel::{Kernel, converse, observe};

/// Takes a step of time, `{"do": "time", "advance": n}`: the clock moves on by `n` seconds, and
/// nothing else; none for any other step.
#[must_use]
pub fn time(space: &Kernel, step: &Map<String, Value>) -> Option<Built<(Kernel, Observation)>> {
    if step.get("do").and_then(Value::as_str) != Some("time") {
        return None;
    }
    let Some(advance) = step.get("advance").and_then(Value::as_u64) else {
        return Some(Built::NotBuilt(
            "time: an advance that is no whole number of seconds".to_owned(),
        ));
    };
    let mut space = space.clone();
    space.now = Time(space.now.0.saturating_add(advance));
    Some(Built::Answered((
        space,
        Observation {
            outcome: "ok".to_owned(),
            refusal: None,
            receipt: None,
            entries: Vec::new(),
        },
    )))
}

/// Takes the courier's pass, `{"do": "courier"}`: what the kernel's `React` records of what has
/// fallen due by the space's time, folded into its state, and its observation; none for any other
/// step. A pass the kernel has not built is not built, in its words, and so is one that held a
/// fact at what it has not built, in the words of the first: the vector states the whole pass.
///
/// # Errors
///
/// A [`Fault`] where the decider's answers do not fit together, or its outcome cannot be spelled.
pub fn courier(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    if step.get("do").and_then(Value::as_str) != Some("courier") {
        return None;
    }
    if let Some(field) = step.keys().find(|key| key.as_str() != "do") {
        return Some(Ok(Built::NotBuilt(format!("courier: the field `{field}`"))));
    }
    let mut handed = Handed::new();
    Some(
        converse::<React>(&space.start.space, space, &mut handed).and_then(|pass| match pass {
            Built::Answered(reacted) if !reacted.held.is_empty() => Ok(Built::NotBuilt(
                (reacted.held.iter())
                    .map(|held| format!("courier: {}", held.words))
                    .next()
                    .unwrap_or_default(),
            )),
            Built::Answered(reacted) => {
                let observed = observe::reacted(&reacted, &space.state)?;
                let mut space = space.clone();
                space.state = ledger::reacted(space.state, &reacted);
                Ok(Built::Answered((space, observed)))
            }
            Built::NotBuilt(what) => Ok(Built::NotBuilt(format!("courier: {what}"))),
        }),
    )
}

#[cfg(test)]
mod tests;
