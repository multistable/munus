// SPDX-License-Identifier: Apache-2.0
//! Spelling 8, read: what a store written before spelling 9 holds. Its values are spelling 9's, but
//! for the position a registration's cursor had on a seat's head, kept under `cursor <registration>
//! <seat>` and moved by each task it reported as shown: spelling 9 keeps none, and nothing reads
//! one, so at such a store every seat is as one where nothing was reported as shown. Nothing writes
//! spelling 8.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const EIGHTH: u64 = 8;

/// Returns the object of spelling 8 `object` as spelling 9 holds it: alike, under the newer number.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::SPELLING);
    }
    object
}
