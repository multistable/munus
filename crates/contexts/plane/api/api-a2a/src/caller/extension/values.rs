// SPDX-License-Identifier: Apache-2.0
//! The values of each extension, as they are sent and read, and the schema of each, derived from
//! them, as `docs/a2a/` publishes it. A word munus may add to is a string, which a
//! reader keeps when it doesn't know it; a field added later is optional, so no reader of `v1`
//! breaks.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde::Serialize;
use serde_json::Value;

/// Where a task stands in munus, how it ended and its deadline, at a task's or a status update's metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(title = "custody/v1")]
pub(crate) struct Custody {
    /// Where the task stands: `gated`, `waiting`, `taken`, `working`, `input_required`, `set_aside` or `closed`; open to more.
    pub(crate) position: String,
    /// How it ended, where it has: `completed`, `refused`, `canceled` or `expired`; open to more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String")]
    pub(crate) ending: Option<String>,
    /// The detail of how it ended, only beside an ending, where munus gives one: `answer`, `report`, `attention`, `declined`, `failed`, `gone` or `at_the_close`; open to more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String")]
    pub(crate) detail: Option<String>,
    /// When the task expires if it has not ended, as RFC 3339 writes an instant, where the read gives it; never on a status update.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String", extend("format" = "date-time"))]
    pub(crate) deadline: Option<String>,
}

/// What a send asks, at its request's metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(title = "send/v1 request")]
pub(crate) struct SendAsks {
    /// When the task the send opens expires, as RFC 3339 writes an instant, rounded up to the second; refused on a send that joins a task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String", extend("format" = "date-time"))]
    pub(crate) deadline: Option<String>,
    /// Whether the send asks that its agent be woken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "bool")]
    pub(crate) wake: Option<bool>,
}

/// What was decided of a send's wake, at its answer's metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(title = "send/v1 answer")]
pub(crate) struct SendAnswer {
    /// The decision on the wake the send asked for, or its agent's arrival would make.
    pub(crate) wake: Decided,
}

/// A decision on a wake.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "decision")]
pub(crate) struct Decided {
    /// What was decided: `granted`, `folded`, `deferred` or `at_the_pass`; open to more.
    pub(crate) decision: String,
    /// Why, where munus says: `fold`, `guard`, `share` or `card`; open to more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "String")]
    pub(crate) why: Option<String>,
}

/// How an agent is woken, at the params of its card's declaration of send, where the card is read by a caller let in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
#[schemars(title = "send/v1 params")]
pub(crate) struct SendParams {
    /// Whether the runtime that serves the address may be woken.
    pub(crate) wakeable: bool,
    /// Whether each arrival at the address wakes it.
    pub(crate) arrivals_wake: bool,
}

/// Returns the schema of each extension's values, by its file under `docs/a2a/`, each derived
/// whole from its type under the 2020-12 draft: send's three, its request's, its answer's and its
/// params on a card, apart.
#[must_use]
pub fn schemas() -> Vec<(&'static str, Value)> {
    vec![
        ("custody/v1.json", derive::<Custody>()),
        ("send/v1.request.json", derive::<SendAsks>()),
        ("send/v1.answer.json", derive::<SendAnswer>()),
        ("send/v1.params.json", derive::<SendParams>()),
    ]
}

/// Returns the schema of `T`.
fn derive<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

/// Returns `value` as JSON.
pub(crate) fn json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}
