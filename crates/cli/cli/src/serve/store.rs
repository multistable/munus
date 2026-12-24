// SPDX-License-Identifier: Apache-2.0
//! Where a server keeps what it serves ([`Storage`]): in memory, in a data directory, or on
//! Postgres ([`Postgres`]), as its settings name it; how a start writes it in its value and reads
//! it back; and the address of a database a store on Postgres is given, with the CA bundle that
//! `store.ca` names written into it as `verify-full`; the leaf that copies the store it names,
//! `backup` (`backup`); and the leaf that puts a copy back, `restore` (`restore`).
//!
//! No password is written anywhere: a start says only where its store's password is given, its
//! file or the environment ([`Password`]), and the program reads it there.

pub(crate) mod backup;
mod copied;
pub(crate) mod restore;

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use postgres_address::redacted;
use serde_json::{Map, Value, json};

use super::parameters;
use super::settings::Settings;
use super::settings::schema::restating;
use crate::command::{PASSWORD, Password, Postgres, Ran};
use crate::{Error, answer};

/// The options of `serve` that `backup` and `restore` take: those that say where the store is
/// kept.
const KEPT: [&str; 3] = ["config", "mode", "data"];

/// The longest `backup` or `restore` takes, in seconds: the store read, and its copy written or
/// put back. Each call these commands make of a store on Postgres waits for its answer as long.
pub const OPERATED: NonZeroU32 = match NonZeroU32::new(300) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the schema of the options of `backup` or `restore`: `serve`'s that say where the store
/// is kept, and `added`, of which those `required` names must be given.
fn kept_options(added: Map<String, Value>, required: &[&str]) -> Value {
    let mut options = parameters();
    if let Some(properties) = options.get_mut("properties").and_then(Value::as_object_mut) {
        properties.retain(|name, _| KEPT.contains(&name.as_str()));
        properties.extend(added);
    }
    if let Some(object) = options.as_object_mut() {
        object.insert("required".to_owned(), json!(required));
    }
    options
}

/// Returns what the leaf at `path` answers for `error`: its refusal, with the leaf's help, or the
/// fault.
fn refused(path: &str, args: Map<String, Value>, error: Error) -> Ran {
    match error.clone().refusal() {
        Some(refusal) => answer::helped(path, Some(args), refusal),
        None => Err(error),
    }
}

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

    /// Returns where the start that `settings` give, which their check has passed, keeps what it
    /// serves.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] where a setting it reads has no value of its kind, which the check and the
    /// table give every one, so a fault of the program.
    pub fn of(settings: &Settings) -> Result<Self, Error> {
        Ok(match settings.text("store.kind") {
            Some("directory") => Self::Directory(PathBuf::from(
                settings.text("store.data").ok_or(Error::Json)?,
            )),
            Some("postgres") => Self::Postgres(Box::new(Postgres::of(settings)?)),
            Some(_) | None => Self::Memory,
        })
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

    /// Returns it as the start's line says it: each address as a person reads it, `redacted`'s.
    fn value(&self) -> Value {
        self.written(redacted)
    }

    /// Returns it as a start's value keeps it for [`Postgres::read`] to read back: each address as
    /// the settings name it, which the start connects with, never a rendering made for a person.
    fn whole(&self) -> Value {
        self.written(str::to_owned)
    }

    /// Returns it as a start writes it, each address as `addressed` gives it.
    fn written(&self, addressed: fn(&str) -> String) -> Value {
        let mut value = Map::new();
        value.insert("url".to_owned(), json!(addressed(&self.url)));
        value.insert(
            "migrate_url".to_owned(),
            json!(addressed(&self.migrate_url)),
        );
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
            "description": "The store on Postgres, as its settings name it: the database's address, with its TLS, and the one `munus migrate` uses; where its password is given; its schema; how many connections the server holds and how long one is waited for.",
            "properties": {
                "url": restating(text.clone(), "store.url"),
                "migrate_url": restating(text.clone(), "store.migrate_url"),
                "password_file": restating(text.clone(), "store.password_file"),
                "password": restating(json!({ "const": PASSWORD }), "store.password"),
                "schema": restating(text, "store.schema"),
                "pool": restating(json!({ "type": "integer", "minimum": 1 }), "store.pool"),
                "timeout": restating(json!({ "type": "integer", "minimum": 1 }), "store.timeout")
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

/// Writes into `value` where `storage` keeps what is served, as [`stored`] does, but each address
/// of a store on Postgres as its settings name it: what the start's value keeps for [`read`] to read
/// back, since the start connects with it; the start's line says them through [`stored`].
pub(super) fn kept(value: &mut Map<String, Value>, storage: &Storage) {
    stored(value, storage);
    if let Storage::Postgres(postgres) = storage {
        value.insert("postgres".to_owned(), postgres.whole());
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
    use serde_json::{Map, Value};

    use super::{Storage, kept, read};
    use crate::Error;
    use crate::command::Postgres;

    /// A start's line says no credential of its store's addresses, even of one the settings' check
    /// would have refused.
    ///
    /// Scenario: a store on Postgres whose `url` holds a password the run makes in its user's
    /// part, and whose `migrate_url` holds it as `?PassWord=`.
    ///
    /// Expected behavior:
    /// - the line's value holds no password, each address's `(hidden)`.
    #[test]
    fn a_start_says_no_credential_of_its_addresses() {
        let planted = ["planted", "word"].join("-");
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
        assert!(!said.to_string().contains(&planted));
    }

    /// A start keeps each address of its store as its settings name it, for the start to read back
    /// and connect with, though an `@` stands in its query, its database's name or its bundle's
    /// path, and though its line gives one by its scheme alone.
    ///
    /// Scenario: a store on Postgres at `?application_name=me@corp`, at the database `mu@nus`, and
    /// with `sslrootcert=/etc/a@b.pem`, its `migrate_url` a host and port with no user before
    /// `?user=me@corp`; each written as a start's value keeps it, then read back; and each written
    /// as the start's line says it.
    ///
    /// Expected behavior:
    /// - each reads back as the store it was, its addresses as the settings named them;
    /// - the line gives each `migrate_url` as `postgresql://(hidden)`.
    #[test]
    fn a_start_keeps_its_addresses_as_its_settings_name_them() {
        let at = "postgresql://munus@db:5432";
        let urls = [
            format!("{at}/munus?application_name=me@corp"),
            format!("{at}/mu@nus"),
            format!("{at}/munus?sslmode=verify-full&sslrootcert=/etc/a@b.pem"),
        ];
        let data = PathBuf::from("/var/lib/munus");
        let stores: Vec<Postgres> = (urls.iter())
            .map(|url| Postgres {
                url: url.clone(),
                migrate_url: "postgresql://db:5432/munus?user=me@corp".to_owned(),
                password: None,
                schema: "munus".to_owned(),
                pool: 4,
                timeout: 5,
                data: data.clone(),
            })
            .collect();

        let read: Vec<Result<Storage, Error>> = (stores.iter())
            .map(|store| {
                let mut value = Map::new();
                kept(&mut value, &Storage::Postgres(Box::new(store.clone())));
                read(&Value::Object(value))
            })
            .collect();
        let said: Vec<Value> = (stores.iter())
            .map(|store| store.value()["migrate_url"].clone())
            .collect();

        let expected: Vec<Result<Storage, Error>> = (stores.into_iter())
            .map(|store| Ok(Storage::Postgres(Box::new(store))))
            .collect();
        assert_eq!(read, expected);
        assert_eq!(said, vec![serde_json::json!("postgresql://(hidden)"); 3]);
    }
}
