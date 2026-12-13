// SPDX-License-Identifier: Apache-2.0
//! Where a server keeps what it serves ([`Storage`]): in memory, in a data directory, or on
//! Postgres ([`Postgres`]), as its settings name it; how a start writes it in its value and reads
//! it back; and the address of a database a store on Postgres is given, with the CA bundle that
//! `store.ca` names written into it as `verify-full`.
//!
//! No password is written anywhere: a start says only where its store's password is given, its
//! file or the environment ([`Password`]), and the program reads it there.

use std::path::{Path, PathBuf};

use postgres_address::redacted;
use serde_json::{Map, Value, json};

use super::settings::Settings;
use crate::Error;
use crate::command::{PASSWORD, Password, Postgres};

/// Where a server keeps what it serves.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Storage::Memory.name(), "memory");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Storage {
    /// In memory: nothing is kept once it stops.
    Memory,
    /// In this directory, which keeps the token and what is served across a restart.
    Directory(PathBuf),
    /// On Postgres, its anchor and the start's lock in a directory of its own.
    Postgres(Box<Postgres>),
}

impl Storage {
    /// Every storage's name, in the order of the sum.
    pub const NAMES: [&'static str; 3] = ["memory", "directory", "postgres"];

    /// Returns the storage's name, as a start says it.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Directory(_) => "directory",
            Self::Postgres(_) => "postgres",
        }
    }

    /// Returns the directory it keeps the start's token or lock in, and its store or its anchor:
    /// none in memory.
    #[must_use]
    pub fn directory(&self) -> Option<&Path> {
        match self {
            Self::Memory => None,
            Self::Directory(directory) => Some(directory),
            Self::Postgres(postgres) => Some(&postgres.data),
        }
    }
}

impl Postgres {
    /// Returns the store on Postgres that `settings` name, which their check has passed.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] where a setting it reads has no value of its kind, which the check and the
    /// table give every one, so a fault of the program.
    pub fn of(settings: &Settings) -> Result<Self, Error> {
        let text = |path: &str| settings.text(path).map(str::to_owned).ok_or(Error::Json);
        let number = |path: &str| (settings.value(path).and_then(Value::as_u64)).ok_or(Error::Json);
        let ca = settings.text("store.ca");
        let url = verified(&text("store.url")?, ca);
        let migrate_url = (settings.text("store.migrate_url"))
            .map_or_else(|| url.clone(), |direct| verified(direct, ca));
        let password = match settings.text("store.password_file") {
            Some(file) => Some(Password::File(PathBuf::from(file))),
            None => settings
                .value("store.password")
                .map(|_| Password::Environment),
        };
        Ok(Self {
            url,
            migrate_url,
            password,
            schema: text("store.schema")?,
            pool: number("store.pool")?,
            timeout: number("store.timeout")?,
            data: PathBuf::from(text("store.data")?),
        })
    }

    /// Returns it as a start's value writes it.
    fn value(&self) -> Value {
        let mut value = Map::new();
        value.insert("url".to_owned(), json!(redacted(&self.url)));
        value.insert("migrate_url".to_owned(), json!(redacted(&self.migrate_url)));
        match &self.password {
            Some(Password::File(file)) => {
                value.insert("password_file".to_owned(), json!(shown(file)));
            }
            Some(Password::Environment) => {
                value.insert("password".to_owned(), json!(PASSWORD));
            }
            None => {}
        }
        value.insert("schema".to_owned(), json!(self.schema));
        value.insert("pool".to_owned(), json!(self.pool));
        value.insert("timeout".to_owned(), json!(self.timeout));
        Value::Object(value)
    }

    /// Returns the store on Postgres that `value`, as a start's value writes it, gives, its anchor
    /// in `data`.
    fn read(value: &Value, data: PathBuf) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let password = match (value.get("password_file"), value.get("password")) {
            (Some(file), _) => Some(Password::File(PathBuf::from(file.as_str()?))),
            (None, Some(_)) => Some(Password::Environment),
            (None, None) => None,
        };
        Some(Self {
            url: text("url")?,
            migrate_url: text("migrate_url")?,
            password,
            schema: text("schema")?,
            pool: value.get("pool")?.as_u64()?,
            timeout: value.get("timeout")?.as_u64()?,
            data,
        })
    }

    /// Returns the schema of its value in a start's result.
    pub(super) fn schema() -> Value {
        let text = json!({ "type": "string", "minLength": 1 });
        json!({
            "type": "object",
            "properties": {
                "url": text,
                "migrate_url": text,
                "password_file": text,
                "password": { "const": PASSWORD },
                "schema": text,
                "pool": { "type": "integer", "minimum": 1 },
                "timeout": { "type": "integer", "minimum": 1 }
            },
            "required": ["url", "migrate_url", "schema", "pool", "timeout"],
            "additionalProperties": false
        })
    }
}

/// Returns `url` with the CA bundle `ca`, where there is one, written into its query as
/// `sslmode=verify-full&sslrootcert=<ca>`, the bundle's path encoded as an address's query is.
fn verified(url: &str, ca: Option<&str>) -> String {
    let Some(ca) = ca else {
        return url.to_owned();
    };
    let joint = if url.contains('?') { '&' } else { '?' };
    format!(
        "{url}{joint}sslmode=verify-full&sslrootcert={}",
        encoded(ca)
    )
}

/// Returns `text` with each byte but a letter, a digit, `-`, `.`, `_`, `~` and `/` written as
/// `%XX`, as an address's query takes a path.
fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Writes into `value` where `storage` keeps what is served: `storage`, the directory as
/// `data`, and a store on Postgres as `postgres`.
pub(super) fn stored(value: &mut Map<String, Value>, storage: &Storage) {
    value.insert("storage".to_owned(), json!(storage.name()));
    if let Some(directory) = storage.directory() {
        value.insert("data".to_owned(), json!(shown(directory)));
    }
    if let Storage::Postgres(postgres) = storage {
        value.insert("postgres".to_owned(), postgres.value());
    }
}

/// Returns where a start's value `start` says it keeps what it serves.
///
/// # Errors
///
/// [`Error::Json`] where it is not of the value's shape, which a start never writes.
pub(super) fn read(start: &Value) -> Result<Storage, Error> {
    let text = |key: &str| (start.get(key).and_then(Value::as_str)).ok_or(Error::Json);
    let data = || text("data").map(PathBuf::from);
    Ok(match text("storage")? {
        "directory" => Storage::Directory(data()?),
        "postgres" => {
            let value = start.get("postgres").ok_or(Error::Json)?;
            Storage::Postgres(Box::new(Postgres::read(value, data()?).ok_or(Error::Json)?))
        }
        _ => Storage::Memory,
    })
}

/// Returns `path` as a text, each byte it cannot spell replaced.
pub(super) fn shown(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use postgres_address::HIDDEN;

    use crate::command::Postgres;

    /// A start says no credential of its store's addresses, even of one the settings' check would
    /// have refused.
    ///
    /// Scenario: a store on Postgres whose `url` holds the password `planted-pw-7` in its user's
    /// part, and whose `migrate_url` holds it as `?PassWord=`.
    ///
    /// Expected behavior:
    /// - the start's value holds no `planted-pw-7`, each address's password `(hidden)`.
    #[test]
    fn a_start_says_no_credential_of_its_addresses() {
        let planted = "planted-pw-7";
        let postgres = Postgres {
            url: format!("postgresql://munus:{planted}@db/munus"),
            migrate_url: format!("postgresql://munus@db/munus?PassWord={planted}"),
            password: None,
            schema: "munus".to_owned(),
            pool: 4,
            timeout: 5,
            data: PathBuf::from("/var/lib/munus"),
        };

        let said = postgres.value();

        assert_eq!(
            (&said["url"], &said["migrate_url"]),
            (
                &serde_json::json!(format!("postgresql://munus:{HIDDEN}@db/munus")),
                &serde_json::json!("postgresql://munus@db/munus?PassWord=(hidden)")
            )
        );
        assert!(!said.to_string().contains(planted));
    }
}
