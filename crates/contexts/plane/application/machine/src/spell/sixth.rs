// SPDX-License-Identifier: Apache-2.0
//! Spelling 6, read: what a store written before spelling 7 holds. Its values are spelling 7's but
//! for a closed task, which spelling 6 kept with no time its seat took it on: a closed task of
//! spelling 6 reads as never taken on. Spelling 7 spells two kinds more besides, a gated act and a
//! plan's index, which no store of spelling 6 holds. Nothing writes spelling 6.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const SIXTH: u64 = 6;

/// Returns the object of spelling 6 `object` as spelling 7 holds it: a closed task with no time its
/// seat took it on, and every other value alike, under the newer number.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    if let Some(Value::Object(closed)) = (object.get_mut("task"))
        .and_then(Value::as_object_mut)
        .and_then(|task| task.get_mut("Closed"))
    {
        closed.insert("taken_on".to_owned(), Value::Null);
    }
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::seventh::SEVENTH);
    }
    object
}
