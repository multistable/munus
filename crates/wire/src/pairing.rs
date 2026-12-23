// SPDX-License-Identifier: Apache-2.0
//! What a known reason carries for good, wherever it travels: its one code, who can clear it, and the keys of its details, each always present.
//!
//! The reader refuses a line that breaks it, and the schema states it, as one
//! `if`/`then` clause for each reason, so that the two hold one rule. A key
//! that the reason does not declare is accepted: a later version may add one.
//! Who can clear it, `answers`, may be absent, as an older writer's line has
//! it: a known reason then gives its own. The schema describes that field
//! once, with its three members, and pairs no reason with one, since a clause
//! is fixed when its reason is added: the registry, which names each reason's
//! member, and the reader hold it.

use schemars::Schema;
use serde_json::{Map, Value, json};

use crate::{Answers, Code, Open, Reason};

/// Says why a code and a reason cannot travel together: a known reason has
/// one code for good, so no writer of any version sends it under another.
pub(crate) fn check_code(code: Code, reason: &Open<Reason>) -> Result<(), String> {
    match reason {
        Open::Known(reason) if reason.code() != code => Err(format!(
            "the reason `{}` is refused under the code `{}` alone, not `{}`",
            reason.name(),
            reason.code().name(),
            code.name()
        )),
        Open::Known(_) | Open::Unknown(_) => Ok(()),
    }
}

/// Says why a member cannot travel with a reason, and returns who can clear the refusal: a known
/// reason's own member, whether or not `carried` is there, and for one this version does not
/// know, what `carried` is. A known reason is answered by one member for good, so no writer of
/// any version sends it with another.
pub(crate) fn answered(
    reason: &Open<Reason>,
    carried: Option<Open<Answers>>,
) -> Result<Option<Open<Answers>>, String> {
    let Open::Known(reason) = reason else {
        return Ok(carried);
    };
    let own = reason.answers();
    match carried {
        Some(Open::Known(member)) if member == own => Ok(Some(Open::Known(own))),
        None => Ok(Some(Open::Known(own))),
        Some(other) => Err(format!(
            "the reason `{}` is answered by `{}` alone, not `{}`",
            reason.name(),
            own.name(),
            match &other {
                Open::Known(member) => member.name(),
                Open::Unknown(text) => text.as_str(),
            }
        )),
    }
}

/// Says why a refusal's details cannot travel with its reason: each key that
/// a known reason declares is always present, as text that is not empty.
pub(crate) fn check_details(
    reason: &Open<Reason>,
    details: &Map<String, Value>,
) -> Result<(), String> {
    let Open::Known(reason) = reason else {
        return Ok(());
    };
    for (key, _) in reason.details() {
        if details
            .get(*key)
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        {
            return Err(format!(
                "a refusal for `{}` carries its key `{key}` in its details, as text that is not empty",
                reason.name()
            ));
        }
    }
    Ok(())
}

/// Says why a reason's entry cannot describe it so: each key that a known
/// reason declares is among the keys its entry gives.
pub(crate) fn check_keys(reason: &Open<Reason>, keys: &[&str]) -> Result<(), String> {
    let Open::Known(reason) = reason else {
        return Ok(());
    };
    for (key, _) in reason.details() {
        if !keys.contains(key) {
            return Err(format!(
                "the reason `{}` declares its key `{key}` in its details",
                reason.name()
            ));
        }
    }
    Ok(())
}

/// What a clause asks of the details, beside the code.
#[derive(Clone, Copy)]
pub(crate) enum Details {
    /// Nothing: the details do not travel here.
    Absent,
    /// Each declared key, holding text that is not empty: a refusal's details.
    Values,
    /// Each declared key, with its meaning: a reason's entry.
    Keys,
}

/// Returns the schema's clauses that pair each known reason, in the field
/// `field`, with its code and, as `details` says, the keys of its details.
pub(crate) fn coded(field: &'static str, details: Details) -> impl FnMut(&mut Schema) {
    let pairs = Reason::ALL.iter().map(|reason| {
        let keys: Vec<&str> = reason.details().iter().map(|(key, _)| *key).collect();
        let mut then = Map::new();
        then.insert("code".to_owned(), json!({ "const": reason.code().name() }));
        match details {
            Details::Absent => {}
            Details::Values => {
                let values: Map<String, Value> = keys
                    .iter()
                    .map(|key| {
                        (
                            (*key).to_owned(),
                            json!({ "type": "string", "minLength": 1 }),
                        )
                    })
                    .collect();
                then.insert(
                    "details".to_owned(),
                    json!({ "properties": values, "required": keys }),
                );
            }
            Details::Keys => {
                then.insert("details".to_owned(), json!({ "required": keys }));
            }
        }
        (json!(reason.name()), Value::Object(then))
    });
    paired(field, pairs.collect())
}

/// Returns the schema's clauses that, for each `(known, then)` of `pairs`, ask
/// a value whose field `field` is `known` to have the fields of `then`.
pub(crate) fn paired(field: &'static str, pairs: Vec<(Value, Value)>) -> impl FnMut(&mut Schema) {
    move |schema: &mut Schema| {
        let clauses: Vec<Value> = pairs
            .iter()
            .map(|(known, then)| {
                json!({
                    "if": { "properties": { field: { "const": known } }, "required": [field] },
                    "then": { "properties": then }
                })
            })
            .collect();
        schema.insert("allOf".to_owned(), Value::Array(clauses));
    }
}
