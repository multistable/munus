// SPDX-License-Identifier: Apache-2.0
//! What a verdict answers its author, in the kit's words (§13): what it refers to, its outcome and
//! the wake it decided, or what a plan's answer holds.

use kernel::shape::machine::{Decision, Planned, Receipt, Referred};
use kernel::shape::task::Deferral;
use serde_json::{Map, Value, json};

/// What a verdict answers its author, as the kit writes it (§13): `{ref, outcome, wake}`, its
/// outcome and its wake where it says either; for a plan, what its answer holds.
pub fn said(receipt: &Receipt) -> Value {
    let mut said = Map::new();
    let refers = match &receipt.refers {
        Referred::One(id) | Referred::Message(id) => json!(id.0),
        Referred::Several(ids) => json!(ids.iter().map(|id| id.0.as_str()).collect::<Vec<_>>()),
        Referred::Plan(planned) => return plan(planned),
    };
    said.insert("ref".to_owned(), refers);
    if let Some(outcome) = receipt.outcome {
        said.insert("outcome".to_owned(), json!(super::outcome(outcome)));
    }
    if let Some(decision) = receipt.wake {
        said.insert("wake".to_owned(), wake(decision));
    }
    Value::Object(said)
}

/// A wake's decision as a receipt says it (§8.4, rule 7; §13): `{decision, why}`, why none for a
/// wake granted or to be decided at the pass, and `fold` for one folded.
fn wake(decision: Decision) -> Value {
    let (decision, why) = match decision {
        Decision::AtThePass => ("at the pass", None),
        Decision::Granted => ("granted", None),
        Decision::Folded => ("folded", Some("fold")),
        Decision::Deferred(why) => (
            "deferred",
            Some(match why {
                Deferral::Guard => "guard",
                Deferral::Share => "share",
                Deferral::Card => "card",
            }),
        ),
    };
    json!({"decision": decision, "why": why})
}

/// A plan's answer as the kit writes it (§5): `{plan, count, epoch, selection}`, its digest, how
/// many tasks it would open, the epoch it was made against and its selection's digest.
fn plan(planned: &Planned) -> Value {
    json!({
        "plan": planned.digest.0,
        "count": planned.count,
        "epoch": planned.epoch.0,
        "selection": planned.selection.0,
    })
}

#[cfg(test)]
mod tests;
