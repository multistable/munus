// SPDX-License-Identifier: Apache-2.0
//! The addresses a test world's plane says nobody holds, in the receipt of a send.

use serde_json::Value;
use wire::{Act, Text};

/// The digest of a plan whose apply's receipt a test world's plane says nobody holds
/// `agent/nobody` in.
pub const NOBODY_PLAN: &str =
    "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// The digest of a plan whose apply's answer a test world's plane loses the first time it hears its
/// id, and then answers as it answers [`NOBODY_PLAN`]'s.
pub const NOBODY_ONCE: &str =
    "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// Returns the addresses `act` is to that nobody holds, in its order: each whose name says so, by
/// the word `nobody`; and `agent/nobody` for the apply of [`NOBODY_PLAN`]
/// or [`NOBODY_ONCE`].
pub fn unheld(act: &Act) -> Vec<Text> {
    let applied = [NOBODY_PLAN, NOBODY_ONCE]
        .iter()
        .any(|plan| (act.declared).contains(&serde_json::json!(["plan", plan])));
    let to: Vec<&str> = match act.declared.first() {
        _ if applied => vec!["agent/nobody"],
        Some(Value::String(to)) => vec![to],
        Some(Value::Array(to)) => to.iter().filter_map(Value::as_str).collect(),
        Some(_) | None => Vec::new(),
    };
    (to.into_iter().filter(|to| to.contains("nobody")))
        .filter_map(|to| Text::new(to).ok())
        .collect()
}
