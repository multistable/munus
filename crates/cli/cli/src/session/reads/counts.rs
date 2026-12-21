// SPDX-License-Identifier: Apache-2.0
//! What a wait on a message leads with: how many tasks it lists, how many at each position, and, of
//! those closed, how many by each ending, so that an agent reads them where it would otherwise
//! count a long list, and counts it badly. The command line counts them from the list it prints;
//! the wire's answer does not hold them.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

/// The key of the counts in what `wait` prints, ahead of `seen`.
pub(super) const COUNTS: &str = "counts";

/// Returns the schema of the counts that what `wait` prints holds.
pub(super) fn schema() -> Value {
    let by = |what: &str| {
        json!({
            "description": what,
            "type": "object",
            "additionalProperties": { "type": "integer", "minimum": 1 }
        })
    };
    json!({
        "description": "How many tasks `seen` lists, how many of them stand at each position, and, of those closed, how many ended in each way, each by the word `seen` gives it, counted from `seen`; given ahead of it where the wait named a message.",
        "type": "object",
        "properties": {
            "tasks": { "description": "How many tasks `seen` lists.", "type": "integer", "minimum": 0 },
            "position": by("How many tasks stand at each position, by its word."),
            "ending": by("How many closed tasks ended in each way, by its word.")
        },
        "required": ["tasks", "position", "ending"],
        "additionalProperties": false
    })
}

/// Returns `waited`, what a wait on a message answered, with its counts ahead of its `seen`, each
/// counted from the tasks `seen` lists; as it is where it holds no `seen`.
pub(super) fn counted(waited: Value) -> Value {
    let Value::Object(waited) = waited else {
        return waited;
    };
    let Some(seen) = waited.get("seen").and_then(Value::as_array) else {
        return Value::Object(waited);
    };
    let tasks: Vec<&Value> = seen.iter().filter_map(|one| one.get("task")).collect();
    let word = |task: &Value, key: &str| task.get(key).and_then(Value::as_str).map(str::to_owned);
    let mut position: BTreeMap<String, u64> = BTreeMap::new();
    let mut ending: BTreeMap<String, u64> = BTreeMap::new();
    for task in &tasks {
        if let Some(at) = word(task, "position") {
            *position.entry(at).or_default() += 1;
        }
        if let Some(how) = word(task, "ending") {
            *ending.entry(how).or_default() += 1;
        }
    }
    let mut counts = json!({ "tasks": tasks.len(), "position": position, "ending": ending });
    let mut ordered = Map::new();
    for (key, value) in waited {
        if key == "seen" {
            ordered.insert(COUNTS.to_owned(), counts.take());
        }
        ordered.insert(key, value);
    }
    Value::Object(ordered)
}
