// SPDX-License-Identifier: Apache-2.0
//! Spelling 5, read: what a store written before spelling 6 holds. Its values are spelling 6's but
//! for a task's wake: spelling 5 kept the one wake its send owed, where it owed one, and spelling 6
//! keeps a list, one for each arrival that owed one, each named by what arrived, its address with
//! what is owed of it, and a wake owed no more as ended, with nothing of its grant. A wake of
//! spelling 5 is the first of the list, named by its task, owed at the task's seat, or ended where
//! it was owed no more; a task that kept none keeps an empty list. A task of spelling 5 noted none
//! of what it read as, and reads with none. Nothing writes spelling 5.

use serde_json::{Map, Value};

/// The number of the spelling read here.
pub const FIFTH: u64 = 5;

/// Returns the object of spelling 5 `object` as spelling 6 holds it: each task's one wake, where it
/// kept one, the first of its list, named by the task: what is still owed of it owed at the task's
/// seat, and one granted and owed no more ended.
#[must_use]
pub fn upgraded(mut object: Map<String, Value>) -> Map<String, Value> {
    for task in super::tasks(&mut object) {
        let (Some(id), Some(to)) = (task.get("id").cloned(), task.get("to").cloned()) else {
            continue;
        };
        let Some(Value::Object(history)) = task.get_mut("history") else {
            continue;
        };
        let wakes = match history.remove("wake") {
            Some(Value::Null) | None => Vec::new(),
            Some(mut wake) => {
                let ended = (wake.get("Granted").and_then(|granted| granted.get("owed")))
                    .is_some_and(Value::is_null);
                if ended {
                    wake = Value::from("Ended");
                } else if let Some(Value::Object(owed)) = wake
                    .get_mut("Granted")
                    .and_then(|granted| granted.get_mut("owed"))
                {
                    let mut at = Map::new();
                    at.insert("to".to_owned(), to);
                    at.append(owed);
                    *owed = at;
                }
                let mut arrival = Map::new();
                arrival.insert("of".to_owned(), id);
                arrival.insert("wake".to_owned(), wake);
                vec![Value::Object(arrival)]
            }
        };
        history.insert("wakes".to_owned(), Value::Array(wakes));
        history.insert("positions".to_owned(), Value::Array(Vec::new()));
    }
    if let Some(spelling) = object.get_mut("spelling") {
        *spelling = Value::from(super::sixth::SIXTH);
    }
    object
}
