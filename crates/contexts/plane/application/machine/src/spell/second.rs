// SPDX-License-Identifier: Apache-2.0
//! Spelling 2, read: what a store written before spelling 3 holds. Its values are spelling 3's but
//! for two fields gained since: a task's history keeps what its message said, which a task of
//! spelling 2 does not, so that its keys read its message as before; and a door's hands keep the
//! door's queue, which hands of spelling 2 hold none of. A value of spelling 2 is read as spelling
//! 3 with those two fields at what they were then: nothing said kept, and an empty queue, so that
//! a task first at a key holds the due time it was given then, which brings the courier to it, and
//! the courier's pass keys its key again into the queue. Nothing writes spelling 2.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const SECOND: u64 = 2;

/// Returns the object of spelling 2 `object` as spelling 3 holds it: each task's history given
/// nothing said, and a door's hands an empty queue, where they hold none.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    super::gained(&mut object, "said");
    if let Some(Value::Array(row)) = object.get_mut("hands")
        && let Some(Value::Object(hands)) = row.get_mut(1)
        && !hands.contains_key("queue")
    {
        hands.insert("queue".to_owned(), Value::Array(Vec::new()));
    }
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::third::THIRD);
    }
    object
}
