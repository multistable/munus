// SPDX-License-Identifier: Apache-2.0
//! What `backup` and `restore` say alike of a copy: where the settings keep the store, the
//! copy's length and digest, and the head of each space it holds, so that the two results say
//! each in one sentence.

use serde_json::{Value, json};

use crate::describe::told::{self, Told, described};
use crate::serve::settings::STORES;

/// Returns the schema of where the settings keep the store, `directory` or `postgres`, each
/// with what `store.kind` says of it.
pub(super) fn storage() -> Value {
    let kept: Vec<Told> = (STORES.iter().copied())
        .filter(|(word, _)| ["directory", "postgres"].contains(word))
        .collect();
    described(
        told::listed(&kept),
        "Where the settings keep the store: in a data directory, or on Postgres.",
    )
}

/// Returns the schema of the copy's length.
pub(super) fn bytes() -> Value {
    described(
        json!({ "type": "integer", "minimum": 0 }),
        "The copy's length, in bytes.",
    )
}

/// Returns the schema of the copy's digest.
pub(super) fn sha256() -> Value {
    described(
        json!({ "type": "string", "pattern": "^[0-9a-f]{64}$" }),
        "The SHA-256 of the copy's bytes, in 64 lower-case hexadecimal digits.",
    )
}

/// Returns the schema of the head of each space a copy holds, each number as `number` writes it.
pub(super) fn heads(number: &Value) -> Value {
    described(
        json!({ "type": "array", "items": head(number) }),
        "The head of each space the copy holds.",
    )
}

/// Returns the schema of a space's head: its space, and its generation and revision, each as
/// `number` writes it.
pub(super) fn head(number: &Value) -> Value {
    json!({
        "type": "object",
        "properties": {
            "space": space(),
            "generation": described(number.clone(), "The space's generation."),
            "revision": described(number.clone(), "The space's last revision.")
        },
        "required": ["space", "generation", "revision"],
        "additionalProperties": false
    })
}

/// Returns the schema of the space a head, a loss or a raise is of.
pub(super) fn space() -> Value {
    described(json!({ "type": "string", "minLength": 1 }), "The space.")
}

#[cfg(test)]
mod tests;
