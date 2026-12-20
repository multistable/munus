// SPDX-License-Identifier: Apache-2.0
//! The kit's words for a gated act in the kernel's: the gate a send states, the expiry it states,
//! an approval of a gated act, and an apply of a plan.
//!
//! The kernel's send states no gate: an act waits because a rule says so (§5), so the kit's `gate`
//! states what a rule of the space decided, and the driver answers the rules that may match the
//! send with one clause of the charter that gates so ([`gate`]). A gate after a set is not built.

use kernel::acts::{Stated, Witnessed};
use kernel::shape::ledger::{Digest, Name, Time};
use kernel::shape::parties::Principal;
use kernel::shape::rules::Gate;
use serde_json::{Map, Value};

use super::{beyond, id};

/// Returns the gate a step states, as a rule's clause would gate the act: `approval`, by the
/// scope's owner, or `{"approval": [<principals>]}`, by any one of those it names; none where the
/// step states none.
///
/// # Errors
///
/// The words of what is not built: a gate after a set (`{"after": <set>}`), and any other form.
pub fn gate(step: &Map<String, Value>) -> Result<Option<Gate>, String> {
    let Some(stated) = step.get("gate") else {
        return Ok(None);
    };
    let unread = || format!("the gate `{stated}`");
    match stated {
        Value::String(word) if word == "approval" => Ok(Some(Gate::Approval(Vec::new()))),
        Value::Object(form) if form.contains_key("after") => {
            Err("an act gated after a set".to_owned())
        }
        Value::Object(form) => {
            let Some(Value::Array(names)) = form.get("approval").filter(|_| form.len() == 1) else {
                return Err(unread());
            };
            names
                .iter()
                .map(|name| name.as_str().map(|name| Principal(Name(name.to_owned()))))
                .collect::<Option<Vec<_>>>()
                .map(|witnesses| Some(Gate::Approval(witnesses)))
                .ok_or_else(unread)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Err(unread())
        }
    }
}

/// Returns the time a send's step states as its expiry, where it states one (§5).
///
/// # Errors
///
/// The words of an expiry that is no time.
pub fn expires(step: &Map<String, Value>) -> Result<Option<Time>, String> {
    step.get("expires")
        .map(|value| {
            value
                .as_u64()
                .map(Time)
                .ok_or_else(|| format!("the expiry `{value}`"))
        })
        .transpose()
}

/// An approval of the gated act a `witness` names by its field `gated` (§5).
///
/// # Errors
///
/// The words of a field beyond it, or of a gated act that is no id.
pub fn approval(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["gated"])?;
    id(step.get("gated").unwrap_or(&Value::Null))
        .map(|gated| Stated::Witness(Witnessed::Approval(gated)))
}

/// An apply of the plan its author's step names by its field `plan`, the plan's digest as the step
/// writes it once its names are replaced: a digest the plane answered, or a text that names no
/// plan, which the kernel refuses (§5).
///
/// # Errors
///
/// The words of a field beyond it, or of a plan that is no text.
pub fn apply(step: &Map<String, Value>) -> Result<Stated, String> {
    beyond(step, &["plan"])?;
    let plan = step.get("plan").unwrap_or(&Value::Null);
    plan.as_str()
        .map(|digest| Stated::Apply(Digest(digest.to_owned())))
        .ok_or_else(|| format!("the plan `{plan}`"))
}

#[cfg(test)]
mod tests;
