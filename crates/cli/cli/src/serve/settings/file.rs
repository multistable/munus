// SPDX-License-Identifier: Apache-2.0
//! The settings file, read strictly: a TOML document whose every key is a setting of the table, or
//! a table that holds settings, and whose every value is of the kind its setting takes. A key that
//! no setting names, a value of another kind, a file that is missing or unreadable and a text that
//! is no TOML are each refused `settings_refused`, naming the key, or `config` for the file.

use std::path::Path;

use serde_json::{Map, Value};
use toml::de::{DeTable, DeValue};
use wire::Refusal;

use super::refused;
use super::table::{setting, tables};
use super::{Kind, Source};

/// The longest settings file read, in bytes: far past any file the table can fill, so a larger
/// one is no settings file.
const LONGEST: u64 = 1 << 20;

/// Returns each setting that the file at `path` gives, by its path, in the file's order.
///
/// # Errors
///
/// `settings_refused` naming `config` where the file is missing, unreadable, too long or no TOML;
/// naming the key where it is a key no setting names, or holds a value of another kind than its
/// setting takes.
pub(super) fn read(path: &Path) -> Result<Vec<(&'static str, Value)>, Box<Refusal>> {
    let shown = path.display();
    let unread = |why: String| refused("config", Source::Flag, &why);
    let long = std::fs::metadata(path)
        .map_err(|error| {
            unread(format!(
                "Name a settings file that this user can read: `{shown}` cannot be read ({error})."
            ))
        })?
        .len();
    if long > LONGEST {
        return Err(unread(format!(
            "Name a settings file of at most {LONGEST} bytes: `{shown}` holds {long}."
        )));
    }
    let text = std::fs::read_to_string(path).map_err(|error| {
        unread(format!(
            "Name a settings file that this user can read, in UTF-8: `{shown}` cannot be read ({error})."
        ))
    })?;
    let document = DeTable::parse(&text).map_err(|error| {
        unread(format!(
            "Mend `{shown}`, which is no TOML document: {}",
            error.message()
        ))
    })?;
    let mut given = Vec::new();
    walked(document.get_ref(), "", &mut given)?;
    Ok(given)
}

/// Adds to `given` each setting that `table` holds under `within`, a table's path or nothing at
/// the top.
fn walked(
    table: &DeTable<'_>,
    within: &str,
    given: &mut Vec<(&'static str, Value)>,
) -> Result<(), Box<Refusal>> {
    for (key, value) in table {
        let key = match key.get_ref().as_ref() {
            "" => "\"\"",
            key => key,
        };
        let path = if within.is_empty() {
            key.to_owned()
        } else {
            format!("{within}.{key}")
        };
        match (setting(&path), value.get_ref()) {
            (Some(known), held) => {
                let valued = valued(held);
                let read = valued.as_ref().and_then(|value| known.kind.value(value));
                let read = read.ok_or_else(|| {
                    let change = match (&valued, known.kind) {
                        (Some(given), Kind::Limits) => known.kind.wants(Some(given)),
                        _ => format!("Give `{}` {}.", known.path, known.kind.takes()),
                    };
                    refused(known.path, Source::File, &change)
                })?;
                given.push((known.path, read));
            }
            (None, DeValue::Table(inner)) if within.is_empty() && tables().contains(&&*path) => {
                walked(inner, &path, given)?;
            }
            (None, _) => return Err(unknown(&path)),
        }
    }
    Ok(())
}

/// Returns a TOML value as JSON where it is a text, an integer or a boolean, the kinds a setting
/// takes, or a list or a table of them, as the issuers are; none for any other.
fn valued(value: &DeValue<'_>) -> Option<Value> {
    match value {
        DeValue::String(text) => Some(Value::from(text.as_ref())),
        DeValue::Integer(number) => i64::from_str_radix(number.as_str(), number.radix())
            .ok()
            .map(Value::from),
        DeValue::Array(values) => (values.iter())
            .map(|value| valued(value.get_ref()))
            .collect::<Option<Vec<Value>>>()
            .map(Value::Array),
        DeValue::Table(table) => (table.iter())
            .map(|(key, value)| Some((key.get_ref().to_string(), valued(value.get_ref())?)))
            .collect::<Option<Map<String, Value>>>()
            .map(Value::Object),
        DeValue::Boolean(truth) => Some(Value::from(*truth)),
        DeValue::Float(_) | DeValue::Datetime(_) => None,
    }
}

/// Returns the refusal of the key at `path`, which no setting names.
fn unknown(path: &str) -> Box<Refusal> {
    let known: Vec<String> = super::table::SETTINGS
        .iter()
        .map(|setting| format!("`{}`", setting.path))
        .collect();
    refused(
        path,
        Source::File,
        &format!(
            "Remove `{path}`, which no setting names: the settings are {}.",
            known.join(", ")
        ),
    )
}
