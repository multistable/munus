// SPDX-License-Identifier: Apache-2.0
//! The schema of each extension's values, as `docs/a2a/<name>/v1.json` publishes it.

use serde_json::{Value, json};

use super::Extension;

/// Returns the schema of each extension's values, by its name, as `docs/a2a/<name>/v1.json`
/// publishes it: what a client reads of it, and, of `send`, what it may ask. Each is open: a
/// reader keeps a key and a word it doesn't know, so a later field breaks no reader of `v1`.
#[must_use]
pub fn schemas() -> Vec<(&'static str, Value)> {
    vec![
        ("custody", custody_schema()),
        ("send", send_schema()),
        ("provenance", provenance_schema()),
        ("capabilities", capabilities_schema()),
    ]
}

/// Returns the schema of `extension`, titled `title`, its body `body`.
fn schema(extension: Extension, title: &str, body: &Value) -> Value {
    let mut schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("{}.json", extension.uri()),
        "title": title,
    });
    if let (Some(schema), Some(body)) = (schema.as_object_mut(), body.as_object()) {
        schema.extend(body.clone());
    }
    schema
}

/// Returns the schema of an open word, which says `about`.
fn open_word(about: &str) -> Value {
    json!({ "type": "string", "description": about })
}

/// Returns the schema of an instant, as RFC 3339 writes one, which says `about`.
fn instant_schema(about: &str) -> Value {
    json!({ "type": "string", "format": "date-time", "description": about })
}

/// Returns the schema of `custody/v1`.
fn custody_schema() -> Value {
    let title = "custody/v1: where a task stands, at a task's or a status update's metadata";
    schema(
        Extension::Custody,
        title,
        &json!({
            "type": "object",
            "properties": {
                "position": open_word("Where the task stands: gated, waiting, taken, working, input_required, set_aside or closed; open to more."),
                "ended": open_word("How it ended, where it has: the detail where munus gives one (answer, report, attention, declined, failed, gone, at_the_close, ...), else the ending (completed, refused, canceled, expired); open to more."),
                "deadline": instant_schema("When the task expires if it has not ended, where the read gives it; never on a status update."),
            },
            "required": ["position"],
        }),
    )
}

/// Returns the schema of `send/v1`: its request and its answer.
fn send_schema() -> Value {
    let title = "send/v1: a send's deadline and wake, at the request's metadata; the decision on the wake, at the answer's";
    schema(
        Extension::Send,
        title,
        &json!({
            "$defs": {
                "request": {
                    "type": "object",
                    "properties": {
                        "deadline": instant_schema("When the task the send opens expires, rounded up to the second."),
                        "wake": { "type": "boolean", "description": "Whether the send asks that its agent be woken." },
                    },
                },
                "answer": {
                    "type": "object",
                    "properties": {
                        "wake": {
                            "type": "object",
                            "properties": {
                                "decision": open_word("What was decided of the wake: granted, folded, deferred or at_the_pass; open to more."),
                                "why": open_word("Why, where munus says."),
                            },
                            "required": ["decision"],
                        },
                    },
                },
            },
            "anyOf": [{ "$ref": "#/$defs/request" }, { "$ref": "#/$defs/answer" }],
        }),
    )
}

/// Returns the schema of `provenance/v1`.
fn provenance_schema() -> Value {
    let title = "provenance/v1: who said a message, at a message's or an artifact's metadata";
    schema(
        Extension::Provenance,
        title,
        &json!({
            "type": "object",
            "properties": {
                "seat": open_word("The seat the message was said as."),
                "principal": open_word("The principal that said it, where the reader is shown it."),
            },
            "required": ["seat"],
        }),
    )
}

/// Returns the schema of `capabilities/v1`'s params.
fn capabilities_schema() -> Value {
    let title = "capabilities/v1: how an agent is woken, at its card's declaration's params";
    schema(
        Extension::Capabilities,
        title,
        &json!({
            "type": "object",
            "properties": {
                "wakeable": { "type": "boolean", "description": "Whether the runtime that serves the address may be woken." },
                "arrivalsWake": { "type": "boolean", "description": "Whether each arrival at the address wakes it." },
            },
            "required": ["wakeable", "arrivalsWake"],
        }),
    )
}
