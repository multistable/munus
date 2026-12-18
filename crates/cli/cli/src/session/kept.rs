// SPDX-License-Identifier: Apache-2.0
//! An act whose answer was lost, kept in its session's file: written there before the act's first
//! attempt, under what the act says, and removed once an answer decides it. The same line run
//! again finds it by what it says, and `munus again` by its id; both send its literal retry,
//! never a new act, so an act is never made twice.

use std::collections::BTreeMap;

use client::Retry;
use serde_json::{Map, Value, json};
use wire::Act;

use super::record::Session;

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
        })
    }

    /// Returns the act that the JSON value `value` keeps, or none where it keeps none.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let start = value.get("start").filter(|start| !start.is_null()).cloned();
        Some(Self {
            id: value.get("id")?.as_str()?.to_owned(),
            says: value.get("says")?.as_str()?.to_owned(),
            retry: serde_json::from_value(value.get("retry")?.clone()).ok()?,
            start,
        })
    }

    /// Returns it as `session` sends it again, which a start anew at its key began: an act that
    /// says a hold it is made under says the new start's, which goes on with what the one before
    /// it left unsure. Its id, its digest and what it says stay, since none holds the hold.
    #[must_use]
    pub fn gone_on_by(mut self, session: &Session) -> Self {
        if let Ok(mut act) = serde_json::from_str::<Act>(self.retry.body())
            && act.under.is_some()
            && let Some(under) = session.under(&act.made_as)
        {
            act.under = Some(under);
            let (server, principal) = (self.retry.server(), self.retry.principal());
            if let Ok(retry) = Retry::of(server, principal, self.retry.space(), &act) {
                self.retry = retry;
            }
        }
        self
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
