// SPDX-License-Identifier: Apache-2.0
//! Spelling 6, read: what a store written before spelling 7 holds. Its values are spelling 7's:
//! spelling 7 spells two kinds more, a gated act and a plan's index, which no store of spelling 6
//! holds, and spells every other value alike. Nothing writes spelling 6.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const SIXTH: u64 = 6;

/// Returns the object of spelling 6 `object` as spelling 7 holds it: the same value, under the
/// newer number.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::SPELLING);
    }
    object
}
