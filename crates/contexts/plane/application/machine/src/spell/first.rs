// SPDX-License-Identifier: Apache-2.0
//! Spelling 1, read: what a store written before spelling 2 holds, the stores of the releases
//! up to `0.1.0-alpha.2`. Its values are spelling 2's but for two fields a task gained since: its
//! history's hands, which a task of spelling 1 has none of, and a closed task's set-aside time,
//! which it never kept. A value of spelling 1 is read as spelling 2 with those two fields at what
//! they were then: no hand counted, none due and none taken, and no set-aside time. Nothing writes
//! spelling 1.

use serde_json::{Map, Value, json};

/// The number of the spelling read here.
pub const FIRST: u64 = 1;

/// Returns the object of spelling 1 `object` as spelling 2 holds it: each task's history given
/// no hands, and a closed task no set-aside time, where it holds none.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    let Some(Value::Object(task)) = object.get_mut("task") else {
        return object;
    };
    for (case, value) in task.iter_mut() {
        let Value::Object(fields) = value else {
            continue;
        };
        if case == "Closed" && !fields.contains_key("aside") {
            fields.insert("aside".to_owned(), Value::Null);
        }
        if let Some(Value::Object(history)) = fields.get_mut("history")
            && !history.contains_key("hands")
        {
            history.insert(
                "hands".to_owned(),
                json!({"counts": [], "next": null, "taken": null}),
            );
        }
    }
    object
}
