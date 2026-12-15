// SPDX-License-Identifier: Apache-2.0
//! How a server rings a registration's door, as its settings name it; written into the start's
//! value, and read back from it.

use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::store::shown;

/// How a server rings a registration's door: the addresses that are not public which a bell may
/// reach, and the file of the token each bell carries, where there is one.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::Doors;
///
/// let doors = Doors { allow: vec!["127.0.0.1".to_owned()], token: None };
/// assert_eq!(doors.allow, ["127.0.0.1"]);
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doors {
    /// The ranges, each an address or a range in CIDR, as `doors.allow` names them.
    pub allow: Vec<String>,
    /// The file of the workload's token, as `doors.token` names it.
    pub token: Option<PathBuf>,
}

impl Doors {
    /// Returns the doors as the start's value writes them: `allow`, and `token` where there is
    /// one.
    pub(super) fn value(&self) -> Value {
        let mut value = Map::new();
        value.insert("allow".to_owned(), json!(self.allow));
        if let Some(token) = &self.token {
            value.insert("token".to_owned(), json!(shown(token)));
        }
        Value::Object(value)
    }

    /// Returns the doors that `value`, as the start's value writes them, gives.
    pub(super) fn read(value: &Value) -> Option<Self> {
        let allow = (value.get("allow")?.as_array()?.iter())
            .map(|range| range.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()?;
        let token = match value.get("token") {
            Some(token) => Some(PathBuf::from(token.as_str()?)),
            None => None,
        };
        Some(Self { allow, token })
    }
}
