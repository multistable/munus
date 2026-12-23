// SPDX-License-Identifier: Apache-2.0
//! Replaying one vector: a fresh space under the head's settings; then, for each step, its
//! input with every name replaced by what it is bound to, the step taken, its observation
//! compared (the outcome, the refusal and the receipt where they are stated, the entries), and
//! every read stated so far asked again and compared with its answer as last stated. Reads
//! stand: so a difference that no answer of a step shows is caught at the step that makes it.
//!
//! Within a step, names bind in the order the observation is compared, and then in the order
//! the reads are asked: those the step lists, in the order listed, then the others, in the
//! order they were first stated.

use serde_json::{Map, Value};

use crate::driver::{Built, Driver, Fault, Observation};
use crate::form::{Query, Recorded, Vector};
use crate::names::{Mismatch, Names, canonical};

/// What became of a vector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replayed {
    /// Every observation of every step, and every standing read after it, was the same.
    Passed {
        /// How many steps it holds.
        steps: usize,
    },
    /// At the first difference, or where the driver raised.
    Failed {
        /// The line of the file of the step it failed at; 1 for the head.
        line: usize,
        /// Where, and what was expected and what came.
        mismatch: Mismatch,
    },
    /// At the first input or read that the driver answered as not built, with no difference
    /// before it.
    OutOfScope {
        /// The line of the file of the step.
        line: usize,
        /// Where: the step, and the read.
        at: String,
        /// What the driver has not built, in its own words.
        not_built: String,
    },
}

/// How a step's replay stopped before its end.
enum Stop {
    Failed(Mismatch),
    OutOfScope(String, String),
}

impl From<Mismatch> for Stop {
    fn from(mismatch: Mismatch) -> Self {
        Self::Failed(mismatch)
    }
}

/// A read stated so far: its text, its query and its answer as last stated.
struct Standing {
    key: String,
    query: Value,
    answer: Value,
}

/// Replays `vector` through `driver`.
pub fn vector<D: Driver>(driver: &mut D, vector: &Vector) -> Replayed {
    let mut state = match driver.new(&vector.head.settings) {
        Ok(Built::Answered(state)) => state,
        Ok(Built::NotBuilt(what)) => {
            return Replayed::OutOfScope {
                line: 1,
                at: "new".to_owned(),
                not_built: what,
            };
        }
        Err(fault) => {
            return Replayed::Failed {
                line: 1,
                mismatch: raised("new", &fault),
            };
        }
    };
    let mut names = Names::default();
    let mut standing: Vec<Standing> = Vec::new();
    for recorded in &vector.steps {
        match step(driver, state, recorded, &mut names, &mut standing) {
            Ok(next) => state = next,
            Err(Stop::Failed(mismatch)) => {
                return Replayed::Failed {
                    line: recorded.line,
                    mismatch,
                };
            }
            Err(Stop::OutOfScope(at, not_built)) => {
                return Replayed::OutOfScope {
                    line: recorded.line,
                    at,
                    not_built,
                };
            }
        }
    }
    Replayed::Passed {
        steps: vector.steps.len(),
    }
}

/// Takes one step and compares what it observed, then asks every standing read again.
fn step<D: Driver>(
    driver: &mut D,
    state: D::State,
    recorded: &Recorded,
    names: &mut Names,
    standing: &mut Vec<Standing>,
) -> Result<D::State, Stop> {
    let at = format!("step {}", recorded.number);
    let input = match names.substitute(&Value::Object(recorded.input.clone()), &at)? {
        Value::Object(input) => input,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    };
    let (state, observed) = match driver.step(state, &input) {
        Ok(Built::Answered(taken)) => taken,
        Ok(Built::NotBuilt(what)) => return Err(Stop::OutOfScope(at, what)),
        Err(fault) => return Err(Stop::Failed(raised(&at, &fault))),
    };
    if input.get("do").and_then(Value::as_str) == Some("restore") {
        let wanted = recorded
            .expect
            .get("entries")
            .cloned()
            .unwrap_or(Value::Null);
        names.restored(&wanted, &Value::Array(observed.entries.clone()), &at)?;
    }
    observation(names, &recorded.expect, &observed, &at)?;
    let order = stand(standing, &recorded.expect);
    for index in order {
        let Some(read) = standing.get(index) else {
            continue;
        };
        let place = format!("{at} read {}", read.key);
        let query =
            Query::try_from(names.substitute(&read.query, &place)?).map_err(|why| Mismatch {
                at: place.clone(),
                why,
            })?;
        match driver.read(&state, &query) {
            Ok(Built::Answered(came)) => names.matches(&read.answer, &came, &place)?,
            Ok(Built::NotBuilt(what)) => return Err(Stop::OutOfScope(place, what)),
            Err(fault) => return Err(Stop::Failed(raised(&place, &fault))),
        }
    }
    Ok(state)
}

/// Compares a step's observation with what it expects.
fn observation(
    names: &mut Names,
    expect: &Map<String, Value>,
    observed: &Observation,
    at: &str,
) -> Result<(), Mismatch> {
    let wanted = |key: &str| expect.get(key).cloned().unwrap_or(Value::Null);
    names.matches(
        &wanted("outcome"),
        &Value::String(observed.outcome.clone()),
        &format!("{at} outcome"),
    )?;
    for (key, came) in [
        ("refusal", &observed.refusal),
        ("receipt", &observed.receipt),
    ] {
        if expect.contains_key(key) {
            let came = came.clone().unwrap_or(Value::Null);
            names.matches(&wanted(key), &came, &format!("{at} {key}"))?;
        }
    }
    names.matches(
        &wanted("entries"),
        &Value::Array(observed.entries.clone()),
        &format!("{at} entries"),
    )
}

/// Adds the reads a step lists to those standing, or gives a stated one its new answer, and
/// returns the order in which to ask them: those listed, then the others.
fn stand(standing: &mut Vec<Standing>, expect: &Map<String, Value>) -> Vec<usize> {
    let mut order = Vec::new();
    let listed = expect
        .get("reads")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    for read in listed {
        let query = read.get("read").cloned().unwrap_or(Value::Null);
        let answer = read.get("answer").cloned().unwrap_or(Value::Null);
        let key = canonical(&query);
        let index = if let Some(index) = standing.iter().position(|stated| stated.key == key) {
            if let Some(stated) = standing.get_mut(index) {
                stated.answer = answer;
            }
            index
        } else {
            standing.push(Standing { key, query, answer });
            standing.len() - 1
        };
        if !order.contains(&index) {
            order.push(index);
        }
    }
    let others: Vec<usize> = (0..standing.len())
        .filter(|index| !order.contains(index))
        .collect();
    order.extend(others);
    order
}

/// The difference of a driver that could not answer.
fn raised(at: &str, fault: &Fault) -> Mismatch {
    Mismatch {
        at: at.to_owned(),
        why: format!("the driver raised: {}", fault.0),
    }
}
