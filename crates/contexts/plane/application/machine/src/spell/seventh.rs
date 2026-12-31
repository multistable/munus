// SPDX-License-Identifier: Apache-2.0
//! Spelling 7, read: what a store written before spelling 8 holds. Its values are spelling 8's but
//! for a turn, which spelling 7 kept with no time of the pull that fetched each of its tasks: each
//! pull of a turn of spelling 7 reads as one with no time. Nothing writes spelling 7.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const SEVENTH: u64 = 7;

/// Returns the object of spelling 7 `object` as spelling 8 holds it: a turn, open or ended, with no
/// time of the pull that fetched each of its tasks, and every other value alike, under the newer
/// number.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    let turn = (object.get_mut("turn")).and_then(Value::as_object_mut);
    let fetched = (turn.into_iter())
        .flat_map(Map::values_mut)
        .filter_map(|case| case.get_mut("fetched").and_then(Value::as_array_mut))
        .flatten()
        .filter_map(Value::as_object_mut);
    for pull in fetched {
        pull.insert("time".to_owned(), Value::Null);
    }
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::eighth::EIGHTH);
    }
    object
}
