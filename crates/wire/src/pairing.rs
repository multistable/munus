// SPDX-License-Identifier: Apache-2.0
//! What a known reason carries for good, wherever it travels: its one code and the keys of its details, each always present; and who can clear it.
//!
//! The reader refuses a line that breaks the first two, and the schema states
//! them, as one `if`/`then` clause for each reason, so that the two hold one
//! rule. A key that the reason does not declare is accepted: a later version
//! may add one. Who can clear it, `answers`, is never refused: a line keeps
//! the member it carries, one a later version moved or added among them; what
//! it holds there that is no member's name, `null`, a number, an object, a list
//! or a text spelt otherwise, it reads as none; and a known reason whose line
//! carries none, as an older writer's, gives its own.
//! The schema describes that field once,
//! with its three members, and pairs no reason with one, since a clause is
//! fixed when its reason is added: the registry names each reason's member.

use std::borrow::Cow;

use schemars::Schema;
use serde::{Deserialize, Deserializer};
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

/// Returns who can clear a refusal: what `carried` is, a later member kept as its text, and where
/// it is absent, a known reason's own member, or none for a reason this version does not know. A
/// refusal is never refused for its member, and keeps the one its line carried beside its fix.
pub(crate) fn answered(
    reason: &Open<Reason>,
    carried: Option<Open<Answers>>,
) -> Option<Open<Answers>> {
    match reason {
        Open::Known(reason) => carried.or(Some(Open::Known(reason.answers()))),
        Open::Unknown(_) => carried,
    }
}

/// Reads who can clear a refusal as a line carries it: a member's name, a later one kept as its
/// text. Whatever else the line holds as `answers`, `null`, a number, an object, a list or a text
/// that is no name, reads as none carried, so that [`answered`] gives a known reason's own member
/// and a refusal is never refused for its member. A writer writes only a member.
pub(crate) fn carried<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Open<Answers>>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// Reads who can clear a refusal as [`carried`] does, for a line that may borrow what it writes.
pub(crate) fn carried_cow<'de, 'a, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Cow<'a, Open<Answers>>>, D::Error> {
    carried(deserializer).map(|member| member.map(Cow::Owned))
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
