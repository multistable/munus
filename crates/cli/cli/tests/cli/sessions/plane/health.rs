// SPDX-License-Identifier: Apache-2.0
//! What a test world's plane answers a read of a space's health, by the space's name, the
//! refusal of a server whose store does not answer, and that of a development server reached by
//! another name.

use munus_cli::{Call, Unanswered};
use serde_json::Value;

/// What a test world's plane answers a read of a space's health, at the time 1,800,000,000: one
/// where nothing waits, of [`RELEASE`].
const HEALTH: &str = r#"{"at":"1800000000","version":"0.1.0","doors":{"unreached":[],"more":"0"},"courier":{},"set_aside":{"tasks":[],"more":"0"},"dropped":"0","untrusted":"data"}"#;

/// What a test world's plane shows of a space's health, by the space: of `logged`, 3 lines dropped;
/// of `worn`, a server of `0.0.9` whose every check fails, a task that has waited past half its
/// deadline, two doors unreached, the first of `review/cases` and the second of no seat, the
/// courier 120 s behind, a task set aside of 3 and 3 lines dropped; of `bounds`, a task that has
/// waited half its deadline and the courier 60 s behind, each at its bound; of `ranged`, a door of
/// no seat alone; of `crowded`, ten doors of no seat shown and 3 more past them; of `quoted`, a
/// door alone, of a seat that holds a space and a backtick; of `endless`, a task that has waited
/// 10,000 s with no deadline; and of any other, [`HEALTH`].
pub fn health_of(space: &str) -> Value {
    let mut health: Value = serde_json::from_str(HEALTH).unwrap_or_default();
    let task = |id: &str, position: &str, deadline: &str| serde_json::json!({ "id": id, "position": position, "unattended": true, "to": "review/cases", "opened_at": "1799990000", "deadline": deadline });
    let changes = match space {
        "logged" => serde_json::json!({ "dropped": "3" }),
        "worn" => serde_json::json!({
            "version": "0.0.9",
            "waiting": task("task-7", "waiting", "1800009000"),
            "doors": { "unreached": [{ "registration": "hold-3", "seat": "review/cases" }, { "registration": "hold-4" }], "more": "0" },
            "courier": { "oldest_due": "1799999880" },
            "set_aside": { "tasks": [task("task-4", "set_aside", "1800009000")], "more": "2" },
            "dropped": "3"
        }),
        "bounds" => serde_json::json!({
            "waiting": task("task-7", "waiting", "1800010000"),
            "courier": { "oldest_due": "1799999940" }
        }),
        "endless" => {
            let mut waiting = task("task-7", "waiting", "");
            if let Some(fields) = waiting.as_object_mut() {
                fields.remove("deadline");
            }
            serde_json::json!({ "waiting": waiting })
        }
        "ranged" => serde_json::json!({
            "doors": { "unreached": [{ "registration": "hold-4" }], "more": "0" }
        }),
        "crowded" => {
            let doors: Vec<Value> = (1..=10)
                .map(|n| serde_json::json!({ "registration": format!("hold-{n}") }))
                .collect();
            serde_json::json!({ "doors": { "unreached": doors, "more": "3" } })
        }
        "quoted" => serde_json::json!({
            "doors": { "unreached": [{ "registration": "hold-5", "seat": "review/a `b` c" }], "more": "0" }
        }),
        _ => serde_json::json!({}),
    };
    if let (Some(fields), Value::Object(changes)) = (health.as_object_mut(), changes) {
        fields.extend(changes);
    }
    health
}

/// Refuses a call in the space `renamed` `foreign_host`, as a development server reached by
/// another name than `127.0.0.1` or `localhost` does, before any route; any other it lets by.
///
/// # Errors
///
/// `foreign_host`, for a call in the space `renamed`.
pub fn renamed(call: &Call<'_>) -> Result<(), Unanswered> {
    if call.space.as_str() == "renamed" {
        return Err(Unanswered::Refused {
            refusal: Box::new(wire::Refusal::foreign_host()),
            kept: false,
        });
    }
    Ok(())
}

/// Returns the refusal `unavailable`, as a server whose store does not answer refuses.
pub fn unavailable() -> Unanswered {
    Unanswered::Refused {
        refusal: Box::new(wire::Refusal::unavailable()),
        kept: false,
    }
}
