// SPDX-License-Identifier: Apache-2.0
//! An act whose answer was lost, kept in its session's file: written there before the act's first
//! attempt, under what the act says, and removed once an answer decides it. The same line run
//! again finds it by what it says, and `munus again` by its id; both send its literal retry,
//! never a new act, so an act is never made twice. A run that picks an act up so marks it, and an
//! act that reached no server is given up only while no other run has.

use std::collections::BTreeMap;

use client::{Retry, Server};
use serde_json::{Map, Value, json};

/// An act whose answer was lost: its id, what it says, its literal retry, and, for a start, the
/// session that its take begins once it lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The act's id.
    pub id: String,
    /// What the act says: its leaf's path and its arguments, its id aside ([`says`]).
    pub says: String,
    /// The act's literal retry, which holds its bytes whole, its content among them.
    pub retry: Retry,
    /// For the take that starts a session, the session it begins, its hold aside, as the
    /// session's file writes it.
    pub start: Option<Value>,
    /// Whether a run that did not make the act has picked it up, to send its retry again: from
    /// then on the act may land by that run, whatever the one that made it met.
    pub again: bool,
}

impl Kept {
    /// Returns its JSON value, as the session's file writes it.
    #[must_use]
    pub fn value(&self) -> Value {
        json!({
            "id": self.id,
            "says": self.says,
            "retry": serde_json::to_value(&self.retry).unwrap_or(Value::Null),
            "start": self.start,
            "again": self.again,
        })
    }

    /// Returns the act that the JSON value `value` keeps, or none where it keeps none. One that says
    /// nothing of another run, as an earlier release wrote it, was picked up by none.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let start = value.get("start").filter(|start| !start.is_null()).cloned();
        Some(Self {
            id: value.get("id")?.as_str()?.to_owned(),
            says: value.get("says")?.as_str()?.to_owned(),
            retry: serde_json::from_value(value.get("retry")?.clone()).ok()?,
            start,
            again: (value.get("again").and_then(Value::as_bool)).unwrap_or(false),
        })
    }
}

/// An act whose answer was lost that an earlier release kept for a server whose host is not plain,
/// which no client of this release sends: its id, what it says, and that server, as written. It is
/// read from the session's file and never written back: only a start at its key, which gives it up,
/// rewrites the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stranded {
    /// The act's id.
    pub id: String,
    /// What the act says ([`says`]).
    pub says: String,
    /// The server its retry names, as the file holds it.
    pub server: String,
}

impl Stranded {
    /// Returns the act that the JSON value `value` keeps for a server whose host is not plain;
    /// none where it keeps none, or keeps one for a plain host.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let server = value.get("retry")?.get("server")?.as_str()?;
        if server.parse::<Server>().is_ok() {
            return None;
        }
        Some(Self {
            id: value.get("id")?.as_str()?.to_owned(),
            says: value.get("says")?.as_str()?.to_owned(),
            server: server.to_owned(),
        })
    }
}

/// Returns what the leaf at `path` says with `args`: its path and its arguments, each by its
/// name in order, so that the same line, its options in any order, says the same.
///
/// # Examples
///
/// ```
/// use serde_json::{Map, Value, json};
///
/// let one: Map<String, Value> = serde_json::from_value(json!({ "task": "t1", "text": "ok" }))?;
/// let two: Map<String, Value> = serde_json::from_value(json!({ "text": "ok", "task": "t1" }))?;
/// assert_eq!(munus_cli::session::says("answer", &one), munus_cli::session::says("answer", &two));
/// assert_ne!(munus_cli::session::says("answer", &one), munus_cli::session::says("refuse", &one));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[must_use]
pub fn says(path: &str, args: &Map<String, Value>) -> String {
    let ordered: BTreeMap<&String, &Value> = args.iter().collect();
    json!({ "leaf": path, "args": ordered }).to_string()
}
