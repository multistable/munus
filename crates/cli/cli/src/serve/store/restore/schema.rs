// SPDX-License-Identifier: Apache-2.0
//! The schema of the result of `restore`: a plan's, or an apply's, with the store as the plan's
//! digest names it and each value of the anchor raised.

use serde_json::{Value, json};
use wire::{Digest, RestorePlan};

/// Returns the schema of a whole number of 64 bits, which travels as a text.
fn natural() -> Value {
    json!({ "type": "string", "pattern": "^(0|[1-9][0-9]*)$" })
}

/// Returns the schema of a space's head, the copy's or the store's: its space, and its generation
/// and revision, each a text.
fn head() -> Value {
    json!({
        "type": "object",
        "properties": {
            "space": { "type": "string", "minLength": 1 },
            "generation": natural(),
            "revision": natural()
        },
        "required": ["space", "generation", "revision"],
        "additionalProperties": false
    })
}

/// Returns the schema of the store as the digest's form writes it: whether it stands, and where it
/// does its era and its heads, each number a text.
fn store() -> Value {
    json!({
        "type": "object",
        "properties": {
            "stands": { "type": "boolean" },
            "era": natural(),
            "heads": { "type": "array", "items": head() }
        },
        "required": ["stands"],
        "additionalProperties": false
    })
}

/// Returns the schema of a value of the anchor raised: its space, which value, the kind of a
/// count, what the anchor held and what it is raised to.
fn raise() -> Value {
    json!({
        "type": "object",
        "properties": {
            "space": { "type": "string", "minLength": 1 },
            "value": { "enum": ["generation", "issued", "count"] },
            "kind": { "type": "string", "minLength": 1 },
            "from": { "type": "integer", "minimum": 0 },
            "to": { "type": "integer", "minimum": 1 }
        },
        "required": ["space", "value", "from", "to"],
        "additionalProperties": false
    })
}

/// Returns the schema of the leaf's result: a plan's, or an apply's.
pub(super) fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "restore": {
                "type": "object",
                "properties": {
                    "plan": { "type": "boolean" },
                    "storage": { "enum": ["directory", "postgres"] },
                    "data": { "type": "string", "minLength": 1 },
                    "host": { "type": "string", "minLength": 1 },
                    "port": { "type": "integer", "minimum": 0, "maximum": 65535 },
                    "database": { "type": "string", "minLength": 1 },
                    "schema": { "type": "string", "minLength": 1 },
                    "from": { "type": "string", "minLength": 1 },
                    "copy": {
                        "type": "object",
                        "properties": {
                            "bytes": { "type": "integer", "minimum": 0 },
                            "sha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" },
                            "heads": { "type": "array", "items": head() }
                        },
                        "required": ["bytes", "sha256", "heads"],
                        "additionalProperties": false
                    },
                    "store": store(),
                    "lost": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "space": { "type": "string", "minLength": 1 },
                                "entries": { "type": "integer", "minimum": 0 }
                            },
                            "required": ["space", "entries"],
                            "additionalProperties": false
                        }
                    },
                    "anchor": {
                        "type": "object",
                        "properties": {
                            "stands": { "type": "boolean" },
                            "raises": { "type": "array", "items": raise() },
                            "made": { "type": "boolean" },
                            "raised": { "type": "array", "items": raise() }
                        },
                        "additionalProperties": false
                    },
                    "begins": { "type": "integer", "minimum": 1 },
                    "before_apply": { "type": "string", "minLength": 1 },
                    "unknown": { "type": "string", "minLength": 1 },
                    "digest": { "type": "string", "pattern": Digest::<RestorePlan>::PATTERN }
                },
                "required": ["plan", "storage", "from", "store", "anchor"],
                "additionalProperties": false
            }
        },
        "required": ["restore"],
        "additionalProperties": false
    })
}
