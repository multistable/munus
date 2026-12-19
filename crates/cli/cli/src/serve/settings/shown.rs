// SPDX-License-Identifier: Apache-2.0
//! What `munus config show` gives of the settings: each value and where it came from, but for what
//! holds a credential, or may where a person wrote one in the wrong place.

use std::path::Path;

use postgres_address::HIDDEN;
use serde_json::{Map, Value, json};

use super::kind::Kind;
use super::{Settings, within};
use crate::bound::address;

/// What a path to a secret's file is shown as where no file is there: the secret itself may have
/// been written in its place. It says why, so that whoever misspelt the path, or reads another
/// machine's settings, knows what they see.
const NO_FILE: &str = "(hidden: no such file here)";

/// What an issuer's `jwks` is shown as where it is no URL, and its `issuer` where it is none but
/// holds an `@`.
const NO_ADDRESS: &str = "(hidden: no URL)";

impl Settings {
    /// Returns each setting, its value or null, and where it came from, by its path, in the
    /// table's order: what `munus config show` prints. It hides the value of a secret; the path to
    /// a secret's file where no file is there, a relative path read in `directory`; every
    /// credential in the address of a database; and the user, the password and the query of a URL,
    /// a principal of `a2a.callers` among them, an issuer's `jwks` that is no URL, and its `issuer`
    /// that is none but holds an `@`: a setting may hold one before the check refuses it.
    #[must_use]
    pub fn shown(&self, directory: Option<&Path>) -> Value {
        let shown: Map<String, Value> = (self.values.iter())
            .map(|(setting, value, source)| {
                let value = match (setting.kind, value) {
                    (_, None) => Value::Null,
                    (Kind::Secret, Some(_)) => Value::from(HIDDEN),
                    (Kind::SecretFile, Some(Value::String(named)))
                        if !within(directory, named).is_file() =>
                    {
                        Value::from(NO_FILE)
                    }
                    (Kind::Database, Some(Value::String(address))) => {
                        Value::from(postgres_address::redacted(address))
                    }
                    (Kind::Callers, Some(Value::Object(callers))) => Value::Object(
                        (callers.iter())
                            .map(|(principal, acts)| {
                                let shown = address::redacted(principal);
                                (shown.unwrap_or_else(|| principal.clone()), addressed(acts))
                            })
                            .collect(),
                    ),
                    (_, Some(value)) => addressed(value),
                };
                let held = json!({ "value": value, "source": source.word() });
                (setting.path.to_owned(), held)
            })
            .collect();
        Value::Object(shown)
    }
}

/// Returns `value` with each URL in it, at any depth, as [`address::redacted`] gives it, never as
/// it was set; [`NO_ADDRESS`] for a `jwks` that is none; and an `issuer` as [`issuer`] gives it: as
/// `config show` gives a setting, and the start's line the issuers. Any other text that begins with
/// no scheme is no URL, and is given as it is.
pub(in crate::serve) fn addressed(value: &Value) -> Value {
    match value {
        Value::String(text) => address::redacted(text).map_or_else(|| value.clone(), Value::from),
        Value::Array(values) => values.iter().map(addressed).collect(),
        Value::Object(fields) => Value::Object(
            (fields.iter())
                .map(|(key, value)| {
                    let shown = match (key.as_str(), value.as_str()) {
                        ("jwks", Some(text)) => Value::from(
                            address::redacted(text).unwrap_or_else(|| NO_ADDRESS.to_owned()),
                        ),
                        ("issuer", Some(text)) => Value::from(issuer(text)),
                        _ => addressed(value),
                    };
                    (key.clone(), shown)
                })
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
    }
}

/// Returns an issuer's `issuer` as `config show`, the start's line and the refusals of an issuer give
/// it: a URL as [`address::redacted`] gives it; [`NO_ADDRESS`] where it is none but holds an `@`, as
/// a user and a password before a host do, whatever stands before them; and a name with no `@`, as
/// `platform`, as it is.
pub(super) fn issuer(text: &str) -> String {
    address::redacted(text).unwrap_or_else(|| {
        if text.contains('@') {
            NO_ADDRESS.to_owned()
        } else {
            text.to_owned()
        }
    })
}
