// SPDX-License-Identifier: Apache-2.0
//! Spelling 3, read: what a store written before spelling 4 holds. Its values are spelling 4's but
//! for one field gained since: a task's history keeps the wake decided for it, which a task of
//! spelling 3 has none of. A value of spelling 3 is read as spelling 4 with no wake decided, which
//! is what every task of spelling 3 was: no wake was decided before spelling 4. Nothing writes
//! spelling 3.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const THIRD: u64 = 3;

/// Returns the object of spelling 3 `object` as spelling 4 holds it: each task's history given no
/// wake decided, where it holds none.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    super::gained(&mut object, "wake");
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::fourth::FOURTH);
    }
    object
}
