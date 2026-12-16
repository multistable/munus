// SPDX-License-Identifier: Apache-2.0
//! Spelling 4, read: what a store written before spelling 5 holds, as spelling 5 holds it, which
//! [`super::fifth`] reads on. Its values are spelling 5's but for two fields gained since: a task's pause keeps how many of its questions went unanswered, and
//! an open question the revision it was asked at. No question of a task of spelling 4 had gone
//! unanswered, since no pass recorded one before spelling 5; and one open there is read as asked at
//! the first place of the order, before every question asked since. Nothing writes spelling 4.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const FOURTH: u64 = 4;

/// Returns the object of spelling 4 `object` as spelling 5 holds it: each task's pause given no
/// question unanswered, and its open question, where it has one, the first place of the order.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    for history in super::histories(&mut object) {
        if let Some(Value::Object(pause)) = history.get_mut("pause") {
            pause.entry("unanswered").or_insert_with(|| Value::from(0));
            if let Some(Value::Object(reply)) = pause.get_mut("reply") {
                reply.entry("asked").or_insert_with(|| Value::from(0));
            }
        }
    }
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::fifth::FIFTH);
    }
    object
}
