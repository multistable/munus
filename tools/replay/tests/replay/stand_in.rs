// SPDX-License-Identifier: Apache-2.0
//! A stand-in driver, in the tests alone, with just enough state to pass the tool's own
//! vectors: seats taken, a message and its task, a task taken, the repeats guard, the clock. It
//! makes its own ids (`h-1`, `t-1`, `m-1`), which the vectors' names bind to. What else a step
//! or a read asks it answers as not built.
//!
//! Planted at a step, it moves the first task's custodian to `cy` after that step, with no
//! entry: a change that no answer of a step shows until the task is taken.

use replay::driver::{Built, Driver, Fault, Observation};
use replay::form::{Query, words};
use serde_json::{Map, Value, json};

/// A seat taken.
#[derive(Clone, Debug)]
struct Hold {
    id: String,
    principal: String,
    seat: String,
}

/// A message's task.
#[derive(Clone, Debug)]
struct Task {
    id: String,
    message: String,
    by: String,
    to: String,
    content: String,
    custodian: Option<String>,
}

/// The stand-in's space.
#[derive(Clone, Debug, Default)]
pub struct Space {
    revision: u64,
    time: u64,
    steps: u64,
    holds: Vec<Hold>,
    tasks: Vec<Task>,
}

/// The stand-in driver; `plant` is the step after which it plants its fault.
#[derive(Clone, Copy, Debug, Default)]
pub struct StandIn {
    pub plant: Option<u64>,
}

fn text(step: &Map<String, Value>, key: &str) -> String {
    step.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn admitted(space: &mut Space, by: &Value, act: &str, declared: &Value, effects: &Value) -> Value {
    space.revision += 1;
    json!({"generation": 1, "revision": space.revision, "time": space.time, "author": by, "act": act,
           "declared": declared, "outcome": "admitted", "effects": effects})
}

fn observation(
    outcome: &str,
    refusal: Option<Value>,
    receipt: Option<Value>,
    entries: Vec<Value>,
) -> Observation {
    Observation {
        outcome: outcome.to_owned(),
        refusal,
        receipt,
        entries,
    }
}

impl StandIn {
    /// Takes an act the stand-in knows; `None` for one it has not built.
    fn act(space: &mut Space, step: &Map<String, Value>) -> Option<Observation> {
        let by = text(step, "by");
        let seat = text(step, "as");
        let author = json!({"principal": by, "seat": step.get("as").cloned().unwrap_or(Value::Null), "capacity": null});
        Some(match (text(step, "act").as_str(), step.get("task")) {
            ("take", None) => {
                let wanted = text(step, "seat");
                let (role, point) = wanted.split_once('/').unwrap_or((wanted.as_str(), ""));
                let id = format!("h-{}", space.holds.len() + 1);
                let entry = admitted(
                    space,
                    &author,
                    "take",
                    &json!([role, point]),
                    &json!([{"kind": "hold", "id": id}]),
                );
                space.holds.push(Hold {
                    id: id.clone(),
                    principal: by,
                    seat: wanted,
                });
                observation("admitted", None, Some(json!({"ref": id})), vec![entry])
            }
            ("take", Some(task)) => {
                let task = task.as_str().unwrap_or_default().to_owned();
                let free = space
                    .tasks
                    .iter()
                    .any(|held| held.id == task && held.custodian.is_none());
                if !free {
                    return Some(observation(
                        "refused",
                        Some(json!({"code": "taken"})),
                        None,
                        Vec::new(),
                    ));
                }
                let entry = admitted(
                    space,
                    &author,
                    "take",
                    &json!([]),
                    &json!([{"kind": "task", "id": task}]),
                );
                for held in space.tasks.iter_mut().filter(|held| held.id == task) {
                    held.custodian = Some(by.clone());
                }
                observation("admitted", None, Some(json!({"ref": task})), vec![entry])
            }
            ("send", _) => {
                let (to, content) = (text(step, "to"), text(step, "content"));
                let repeat = space.tasks.iter().any(|task| {
                    task.by == seat
                        && task.to == to
                        && task.content == content
                        && task.custodian.is_none()
                });
                if repeat {
                    let refusal = json!({"code": "repeat", "rule": "repeats"});
                    return Some(observation("refused", Some(refusal), None, Vec::new()));
                }
                let number = space.tasks.len() + 1;
                let (task, message) = (format!("t-{number}"), format!("m-{number}"));
                let effects =
                    json!([{"kind": "message", "id": message}, {"kind": "task", "id": task}]);
                let entry = admitted(space, &author, "send", &json!([to]), &effects);
                space.tasks.push(Task {
                    id: task.clone(),
                    message,
                    by: seat,
                    to,
                    content,
                    custodian: None,
                });
                observation("admitted", None, Some(json!({"ref": task})), vec![entry])
            }
            _ => return None,
        })
    }
}

impl Driver for StandIn {
    type State = Space;

    fn new(&mut self, _settings: &Map<String, Value>) -> Result<Built<Space>, Fault> {
        Ok(Built::Answered(Space::default()))
    }

    fn step(
        &mut self,
        mut space: Space,
        step: &Map<String, Value>,
    ) -> Result<Built<(Space, Observation)>, Fault> {
        let taken = match text(step, "do").as_str() {
            "act" => Self::act(&mut space, step),
            "time" => {
                space.time += step
                    .get("advance")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                Some(observation("ok", None, None, Vec::new()))
            }
            _ => None,
        };
        let Some(observed) = taken else {
            return Ok(Built::NotBuilt(words(step)));
        };
        space.steps += 1;
        if self.plant == Some(space.steps)
            && let Some(task) = space.tasks.first_mut()
        {
            task.custodian = Some("cy".to_owned());
        }
        Ok(Built::Answered((space, observed)))
    }

    fn read(&mut self, space: &Space, query: &Query) -> Result<Built<Value>, Fault> {
        let answer = match query {
            Query::Task(id) => space
                .tasks
                .iter()
                .find(|task| Some(task.id.as_str()) == id.as_str())
                .map(|task| {
                    let position = if task.custodian.is_some() {
                        "taken"
                    } else {
                        "waiting"
                    };
                    json!({"to": task.to, "position": position, "custodian": task.custodian})
                }),
            Query::Message(id) => space
                .tasks
                .iter()
                .find(|task| Some(task.message.as_str()) == id.as_str())
                .map(|task| json!({"author": task.by, "to": task.to})),
            Query::Hold(id) => space
                .holds
                .iter()
                .find(|hold| Some(hold.id.as_str()) == id.as_str())
                .map(|hold| json!({"seat": hold.seat, "holder": hold.principal, "live": true})),
            Query::Set(_)
            | Query::Gated(_)
            | Query::Budget { .. }
            | Query::Head(_)
            | Query::News(_)
            | Query::Door(_)
            | Query::Turn { .. }
            | Query::Seat(_)
            | Query::Wakes(_)
            | Query::Grant(_)
            | Query::Measure { .. }
            | Query::Record(_) => return Ok(Built::NotBuilt(format!("read {}", query.kind()))),
        };
        Ok(Built::Answered(answer.unwrap_or(Value::Null)))
    }
}
