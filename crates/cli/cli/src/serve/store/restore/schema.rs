// SPDX-License-Identifier: Apache-2.0
//! The schema of the result of `restore`: a plan's, or an apply's, with the store as the plan's
//! digest names it and each value of the anchor raised.

use serde_json::{Value, json};
use wire::{Digest, RestorePlan};

use super::super::copied::{self, space};
use crate::describe::told::{described, listed};

/// Returns the schema of a whole number of 64 bits, which travels as a text.
fn natural() -> Value {
    json!({ "type": "string", "pattern": "^(0|[1-9][0-9]*)$" })
}

/// Returns the schema of the store as the digest's form writes it: whether it stands, and where it
/// does its era and its heads, each number a text.
fn store() -> Value {
    json!({
        "type": "object",
        "description": "The store as it stands, its era and its heads, or after an apply as the restore left it.",
        "properties": {
            "stands": described(json!({ "type": "boolean" }), "Whether a store stands."),
            "era": described(natural(), "Its era, where it stands."),
            "heads": described(json!({ "type": "array", "items": copied::head(&natural()) }), "Its heads, where it stands.")
        },
        "required": ["stands"],
        "additionalProperties": false
    })
}

/// Each value of the anchor a restore raises, with what it is.
const RAISED: [(&str, &str); 3] = [
    ("generation", "The space's generation."),
    ("issued", "The highest revision of the space issued."),
    (
        "count",
        "The count of the ids of the kind `kind` names made in the space.",
    ),
];

/// Returns the schema of a value of the anchor raised: its space, which value, the kind of a
/// count, what the anchor held and what it is raised to.
fn raise() -> Value {
    json!({
        "type": "object",
        "properties": {
            "space": space(),
            "value": described(listed(&RAISED), "Which value of the anchor is raised."),
            "kind": described(json!({ "type": "string", "minLength": 1 }), "The kind of the ids a count counts."),
            "from": described(json!({ "type": "integer", "minimum": 0 }), "What the anchor held before the raise, 0 where it held none."),
            "to": described(json!({ "type": "integer", "minimum": 1 }), "What the copy needs.")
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
                "description": "A plan's result, or an apply's, with the store as it stands, or after an apply as the restore left it, and each value of the anchor raised.",
                "properties": {
                    "plan": described(json!({ "type": "boolean" }), "Whether it is a plan's, `--plan`, which says what the restore would do; an apply's where it is not."),
                    "storage": copied::storage(),
                    "data": described(json!({ "type": "string", "minLength": 1 }), "The data directory, as `--data` or `store.data` names it, its path made whole."),
                    "host": described(json!({ "type": "string", "minLength": 1 }), "The database's host, as the settings resolved it."),
                    "port": described(json!({ "type": "integer", "minimum": 0, "maximum": 65535 }), "The database's port."),
                    "database": described(json!({ "type": "string", "minLength": 1 }), "The database's name."),
                    "schema": described(json!({ "type": "string", "minLength": 1 }), "The schema that holds the store, `store.schema`."),
                    "from": described(json!({ "type": "string", "minLength": 1 }), "The copy's path, as `--from` gave it."),
                    "copy": {
                        "type": "object",
                        "description": "The copy: its length, its digest and the head of each space it holds.",
                        "properties": {
                            "bytes": copied::bytes(),
                            "sha256": copied::sha256(),
                            "heads": copied::heads(&natural())
                        },
                        "required": ["bytes", "sha256", "heads"],
                        "additionalProperties": false
                    },
                    "store": store(),
                    "lost": {
                        "description": "What each space of the standing store loses: how many entries it holds past the copy's head in it.",
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "space": space(),
                                "entries": described(json!({ "type": "integer", "minimum": 0 }), "How many entries it loses.")
                            },
                            "required": ["space", "entries"],
                            "additionalProperties": false
                        }
                    },
                    "anchor": {
                        "type": "object",
                        "description": "Whether an anchor stands beside the store and each value of it the restore raises; after an apply, whether it made the anchor and each value it raised.",
                        "properties": {
                            "stands": described(json!({ "type": "boolean" }), "Whether an anchor stands beside the store."),
                            "raises": described(json!({ "type": "array", "items": raise() }), "Each value of the anchor the restore raises, in the order it raises them."),
                            "made": described(json!({ "type": "boolean" }), "Whether it made the anchor, where none stood."),
                            "raised": described(json!({ "type": "array", "items": raise() }), "Each value of the anchor it raised.")
                        },
                        "additionalProperties": false
                    },
                    "begins": described(json!({ "type": "integer", "minimum": 1 }), "The era the restore begins."),
                    "before_apply": described(json!({ "type": "string", "minLength": 1 }), "What a plan says to do before its apply."),
                    "unknown": described(json!({ "type": "string", "minLength": 1 }), "What a plan or an apply that takes values of the anchor from the copy says of them."),
                    "digest": described(json!({ "type": "string", "pattern": Digest::<RestorePlan>::PATTERN }), "The plan's digest: `--apply <digest>` makes the plan again, and restores only where its digest is the one named.")
                },
                "required": ["plan", "storage", "from", "store", "anchor"],
                "additionalProperties": false
            }
        },
        "required": ["restore"],
        "additionalProperties": false
    })
}
