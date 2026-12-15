// SPDX-License-Identifier: Apache-2.0
//! A2A's own types, held to what munus writes by them: each value an answer of the edge may hold is
//! read and written back as the same value, so that a new version of them that lost one fails here.

use a2a::{AgentCard, Artifact, GetTaskRequest, Message, Part, SecurityScheme, Task, TaskStatus};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One value, as A2A writes it.
#[derive(Debug, Deserialize)]
struct Case {
    /// What it is.
    #[serde(rename = "case")]
    name: String,
    /// The type it is of.
    #[serde(rename = "type")]
    of: String,
    /// The value.
    json: Value,
}

/// Returns `value`, read from its text as a `T` and written back as a text.
fn through<T: DeserializeOwned + Serialize>(value: &Value) -> Result<Value, serde_json::Error> {
    let read: T = serde_json::from_str(&value.to_string())?;
    serde_json::from_str(&serde_json::to_string(&read)?)
}

/// Every value munus needs is carried whole by A2A's own types.
///
/// Scenario: the values of `carried.ndjson`, one a line: a task in each state, its status with a
/// message and with none, each kind of part with everything a part may have, a message and an
/// artifact with every field, cards with each of their fields, and the calls that read a task.
///
/// Expected behavior:
/// - each is written back as the same value of JSON;
/// - there are 36 of them, of eight types.
#[test]
fn every_value_munus_needs_is_carried_whole() {
    let cases: Vec<Case> = include_str!("carried.ndjson")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();

    let mut types: Vec<&str> = Vec::new();
    for Case { name, of, json } in &cases {
        let back = match of.as_str() {
            "AgentCard" => through::<AgentCard>(json),
            "Artifact" => through::<Artifact>(json),
            "GetTaskRequest" => through::<GetTaskRequest>(json),
            "Message" => through::<Message>(json),
            "Part" => through::<Part>(json),
            "SecurityScheme" => through::<SecurityScheme>(json),
            "Task" => through::<Task>(json),
            "TaskStatus" => through::<TaskStatus>(json),
            other => panic!("`{other}` is no type the edge writes"),
        };
        assert_eq!(back.unwrap(), *json, "{name}");
        if !types.contains(&of.as_str()) {
            types.push(of);
        }
    }
    assert_eq!((cases.len(), types.len()), (36, 8));
}
