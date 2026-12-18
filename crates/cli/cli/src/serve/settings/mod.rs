// SPDX-License-Identifier: Apache-2.0
//! The settings of `munus serve`: how the process runs, never what a space holds, which its store
//! keeps; but for the roles the owner declares through them ([`Charter`]), each applied at a start
//! as a `rule` in the ledger. Each setting is a row of one table ([`SETTINGS`]).
//!
//! A start reads them in layers, each over the one before ([`Settings::layered`]):
//! 1. each setting's default;
//! 2. its mode's own, where production's differs;
//! 3. the TOML file that `--config` names, read strictly (`file`);
//! 4. the variables `MUNUS_*`;
//! 5. the line's options.
//!
//! The mode is read first, through the same layers, so that its own defaults apply. Then the
//! whole is checked against its mode ([`Settings::check`]). A value that no setting takes, and a
//! whole that its mode does not serve, are each refused `settings_refused`, which names the
//! setting, where its value came from, and the change it needs.
//!
//! `munus serve`, `munus config check` and `munus config show` read through the same layers, and
//! the first two check through the same check, so none takes what another refuses.

mod a2a;
mod charter;
mod file;
mod issuers;
mod kind;
mod limits;
mod once;
mod postgres;
pub mod schema;
mod table;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use wire::{Refusal, Text};

pub use charter::{Charter, Eligible, Role};
pub use issuers::Issuer;
pub use table::{
    CLOCKS, IDENTITIES, ISSUER, ISSUERS, Kind, LOOPBACK, Line, MODES, SETTINGS, STORES, Setting,
};

/// What `munus config show` says in place of a secret's value where one is set, and of a path to a
/// secret that names no file, as it may be the secret itself.
pub const HIDDEN: &str = "(hidden)";

/// The mode a server runs in.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::settings::Mode::Production.word(), "production");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// On this machine alone, believing the principal each call states.
    Development,
    /// For a cluster: listening where its settings say, each call's principal named by an
    /// issuer's token.
    Production,
}

impl Mode {
    /// Returns the mode's word, as `mode` takes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Production => "production",
        }
    }
}

/// Where a setting's value came from: the layer that gave it.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::settings::Source::Environment.word(), "environment");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The setting's default.
    Default,
    /// Its mode's own default.
    Mode,
    /// The settings file.
    File,
    /// A variable `MUNUS_*`.
    Environment,
    /// An option of the line.
    Flag,
}

impl Source {
    /// Every source's word, in the order of the layers.
    pub const WORDS: [&'static str; 5] = [
        Self::Default.word(),
        Self::Mode.word(),
        Self::File.word(),
        Self::Environment.word(),
        Self::Flag.word(),
    ];

    /// Returns the source's word, as a refusal and `munus config show` say it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Mode => "mode",
            Self::File => "file",
            Self::Environment => "environment",
            Self::Flag => "flag",
        }
    }
}

/// What a run reads of the files its settings name, which [`Settings::readable`] holds: a server's
/// run, `serve` and `config check`, reads the workload token's file and the password's; a
/// migration's reads the password's alone, since it rings no door.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::settings::Reading;
///
/// assert!(Reading::Serving.reads("doors.token"));
/// assert!(!Reading::Migrating.reads("doors.token"));
/// assert!(Reading::Migrating.reads("store.password_file"));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    /// `serve` and `config check`: each bell carries the token, and the store gives the password.
    Serving,
    /// `munus migrate`: the store gives the password, and no bell is rung.
    Migrating,
}

impl Reading {
    /// Whether the run reads the file that the setting `path` names.
    #[must_use]
    pub fn reads(self, path: &str) -> bool {
        match self {
            Self::Serving => true,
            Self::Migrating => path != "doors.token",
        }
    }
}

/// Where a start reads its settings from, beside their defaults: the line's options, `config`
/// among them, the process's variables, and the working directory a relative `config` is in.
pub struct Layers<'a> {
    /// The line's options, as the reader has checked them against the leaf.
    pub options: &'a Map<String, Value>,
    /// The process's variables, by name.
    pub variables: &'a dyn Fn(&str) -> Option<OsString>,
    /// The working directory, where one is known.
    pub directory: Option<&'a Path>,
}

/// The settings a start runs with: each setting's value, or none, and where it came from, in the
/// table's order.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::settings::{Layers, Settings, Source};
///
/// let options = serde_json::Map::new();
/// let layers = Layers { options: &options, variables: &|_| None, directory: None };
/// let settings = Settings::layered(&layers).map_err(|refusal| refusal.message().to_owned())?;
/// assert_eq!(settings.text("listen.address"), Some("127.0.0.1"));
/// assert_eq!(settings.source("listen.address"), Some(Source::Default));
/// assert!(settings.check().is_ok());
/// # Ok::<(), String>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Each setting, its value, and where it came from.
    values: Vec<(&'static Setting, Option<Value>, Source)>,
}

impl Settings {
    /// Returns the settings that `layers` give over their defaults.
    ///
    /// # Errors
    ///
    /// `settings_refused` where the file is missing, unreadable or no TOML, or holds a key no
    /// setting names or a value of another kind than its setting takes, and where a variable
    /// holds such a value.
    pub fn layered(layers: &Layers<'_>) -> Result<Self, Box<Refusal>> {
        let file = match layers.options.get("config").and_then(Value::as_str) {
            Some(named) => file::read(&within(layers.directory, named))?,
            None => Vec::new(),
        };
        let mode = match table::setting("mode") {
            Some(mode) => layer(mode, None, &file, layers)?.0,
            None => None,
        };
        let production = mode.as_ref().and_then(Value::as_str) == Some(Mode::Production.word());
        let mut values = Vec::with_capacity(SETTINGS.len());
        for setting in &SETTINGS {
            let (value, source) = layer(setting, Some(production), &file, layers)?;
            values.push((setting, value, source));
        }
        a2a::ported(&mut values);
        Ok(Self { values })
    }

    /// Returns the setting's value at `path`, where it has one.
    #[must_use]
    pub fn value(&self, path: &str) -> Option<&Value> {
        self.held(path).and_then(|(_, value, _)| value.as_ref())
    }

    /// Returns the setting's value at `path` as a text, where it has one that is a text.
    #[must_use]
    pub fn text(&self, path: &str) -> Option<&str> {
        self.value(path).and_then(Value::as_str)
    }

    /// Returns where the setting at `path` came from.
    #[must_use]
    pub fn source(&self, path: &str) -> Option<Source> {
        self.held(path).map(|(_, _, source)| *source)
    }

    /// Returns the mode the settings run in.
    #[must_use]
    pub fn mode(&self) -> Mode {
        if self.text("mode") == Some(Mode::Production.word()) {
            Mode::Production
        } else {
            Mode::Development
        }
    }

    /// Returns the ranges of addresses that are not public which a door's bell may reach, as
    /// `doors.allow` names them, in its order.
    #[must_use]
    pub fn allowed(&self) -> Vec<String> {
        (self.value("doors.allow").and_then(Value::as_array)).map_or_else(Vec::new, |ranges| {
            (ranges.iter().filter_map(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
    }

    /// Holds that each file `reading` reads, of those `doors.token` and `store.password_file`
    /// name, where they name one, is one this process can read and that holds what it is for, its
    /// path read from `directory` where it is relative: a bell carries the token read from the
    /// first at every bell, and the store gives the password read from the second at each new
    /// connection; one that holds none would be refused by every door, or by the database. A
    /// migration reads the second alone: it rings no door.
    ///
    /// # Errors
    ///
    /// `settings_refused` naming the first that is not, where its value came from, and the change.
    pub fn readable(&self, directory: Option<&Path>, reading: Reading) -> Result<(), Box<Refusal>> {
        let files = [
            (
                "doors.token",
                "Name the file of the workload's token, one this server can read and that holds the token, or remove the setting: each bell carries the token read from that file.",
            ),
            (
                "store.password_file",
                "Name the file of the database user's password, one this server can read and that holds the password, or remove the setting: the store reads the password from that file at each new connection.",
            ),
        ];
        for (path, change) in files {
            if !reading.reads(path) {
                continue;
            }
            let Some(named) = self.text(path) else {
                continue;
            };
            match std::fs::read_to_string(within(directory, named)) {
                Ok(held) if !held.trim().is_empty() => {}
                Ok(_) | Err(_) => {
                    let source = self.source(path).unwrap_or(Source::Default);
                    return Err(refused(path, source, change));
                }
            }
        }
        Ok(())
    }

    /// Returns the address the settings listen on.
    #[must_use]
    pub fn address(&self) -> Ipv4Addr {
        (self
            .text("listen.address")
            .and_then(|text| text.parse().ok()))
        .unwrap_or(Ipv4Addr::LOCALHOST)
    }

    /// Returns the issuers that `identity.issuers` names, in its order; none where it names none.
    #[must_use]
    pub fn issuers(&self) -> Vec<Issuer> {
        let Some(Value::Array(issuers)) = self.value("identity.issuers") else {
            return Vec::new();
        };
        issuers.iter().filter_map(Issuer::read).collect()
    }

    /// Returns the roles that `charter.roles` declares, in the order of their names, and the lines
    /// `charter.limits` sets; none where they name none.
    #[must_use]
    pub fn charter(&self) -> Charter {
        Charter::read(self.value("charter.roles")).limiting(self.value("charter.limits"))
    }

    /// Returns how many seconds a server stopped by `SIGTERM` serves on: `listen.drain`, `0`
    /// where none could be read, which the table's default never leaves.
    #[must_use]
    pub fn drain(&self) -> u64 {
        (self.value("listen.drain").and_then(Value::as_u64)).unwrap_or_default()
    }

    /// Returns the port the settings listen on.
    #[must_use]
    pub fn port(&self) -> u16 {
        (self.value("listen.port").and_then(Value::as_u64))
            .and_then(|port| u16::try_from(port).ok())
            .unwrap_or_default()
    }

    /// Checks the whole against its mode, each rule in the table's order: development listens on
    /// `127.0.0.1` alone; a store in a directory names it, and one in memory names none;
    /// production takes no held clock, no store in memory and no development identity; `oidc`
    /// names its issuers, and development's identity none; no two issuers share a prefix or an
    /// `iss`; each issuer's keys are read over `https`, or `http` on this machine; and with `oidc`
    /// the owner is a principal an issuer's token names; and A2A's settings, as `a2a` holds them.
    ///
    /// # Errors
    ///
    /// `settings_refused` naming the first setting that breaks a rule, with the change it needs.
    pub fn check(&self) -> Result<(), Box<Refusal>> {
        let mut broken = rules(self).into_iter().flatten();
        broken.next().map_or(Ok(()), Err)
    }

    /// Returns each setting, its value or null, and where it came from, by its path, in the
    /// table's order: what `munus config show` prints. A secret's value is never shown: it is
    /// [`HIDDEN`] where it is set, as is the path to a secret's file where no file is there, a
    /// relative path read in `directory`, since the secret itself may have been written in its place;
    /// and an address of a database is shown with every credential in it redacted, as it may hold
    /// one before the check refuses it.
    #[must_use]
    pub fn shown(&self, directory: Option<&Path>) -> Value {
        let shown: Map<String, Value> = (self.values.iter())
            .map(|(setting, value, source)| {
                let value = match (setting.kind, value) {
                    (Kind::Secret, Some(_)) => Value::from(HIDDEN),
                    (Kind::SecretFile, Some(Value::String(named)))
                        if !within(directory, named).is_file() =>
                    {
                        Value::from(HIDDEN)
                    }
                    (Kind::Database, Some(Value::String(address))) => {
                        Value::from(postgres_address::redacted(address))
                    }
                    (_, value) => value.clone().unwrap_or(Value::Null),
                };
                let held = json!({ "value": value, "source": source.word() });
                (setting.path.to_owned(), held)
            })
            .collect();
        Value::Object(shown)
    }

    /// Returns the setting at `path`, with its value and source.
    fn held(&self, path: &str) -> Option<&(&'static Setting, Option<Value>, Source)> {
        self.values
            .iter()
            .find(|(setting, _, _)| setting.path == path)
    }
}

/// Returns each rule's refusal where the settings break it, in the order they are checked.
fn rules(settings: &Settings) -> [Option<Box<Refusal>>; 11] {
    let at = |path: &str, change: &str| {
        let source = settings.source(path).unwrap_or(Source::Default);
        Some(refused(path, source, change))
    };
    let production = settings.mode() == Mode::Production;
    let store = settings.text("store.kind");
    let data = settings.value("store.data").is_some();
    let issuers = settings.issuers();
    [
        (settings.mode() == Mode::Development && settings.text("listen.address") != Some(LOOPBACK))
            .then(|| at("listen.address", "Set it to `127.0.0.1`, or remove it: development listens on this machine's loopback address alone, which no other machine reaches."))
            .flatten(),
        match (store, data) {
            (Some("directory"), false) => at(
                "store.data",
                "Name the directory that keeps the store, or set `store.kind` to `memory`.",
            ),
            (Some("postgres"), false) => at(
                "store.data",
                "Name the directory that keeps the anchor beside the store on Postgres, and the start's lock.",
            ),
            (Some("memory"), true) => at(
                "store.data",
                "Remove it, or set `store.kind` to `directory`: a store in memory keeps no directory.",
            ),
            _ => None,
        },
        postgres::broken(settings).and_then(|(path, change)| at(path, &change)),
        (production && settings.text("clock") == Some("held"))
            .then(|| at("clock", "Set it to `system`, or remove it: a held clock, which only a call moves, is development's alone."))
            .flatten(),
        (production && store == Some("memory"))
            .then(|| at("store.kind", "Keep the store in a directory, or serve in development: a store in memory loses all it holds at a stop, which development alone allows."))
            .flatten(),
        (production && settings.text("identity.kind") == Some("development"))
            .then(|| at("identity.kind", "Set it to `oidc`, naming the issuers in `identity.issuers`, or serve in development: development's identity believes the principal a call states, which production never does."))
            .flatten(),
        match (settings.text("identity.kind"), issuers.is_empty()) {
            (Some("oidc"), true) => at(
                "identity.issuers",
                "Name the issuers whose tokens `oidc` takes, each a table `[[identity.issuers]]` of `issuer`, `jwks`, `audience` and `prefix`, and `org` for a platform's, or set `identity.kind` to `development`.",
            ),
            (Some("development"), false) => at(
                "identity.issuers",
                "Remove it, or set `identity.kind` to `oidc`: development's identity reads no issuer.",
            ),
            _ => None,
        },
        issuers::twice(&issuers).and_then(|change| at("identity.issuers", &change)),
        issuers::unpinned(&issuers).and_then(|change| at("identity.issuers", &change)),
        issuers::unnamed(settings, &issuers).and_then(|change| at("owner", &change)),
        a2a::broken(settings).and_then(|(path, change)| at(path, change)),
    ]
}

/// Returns the value of `setting`, and its source, from the layers over its default: production's
/// own default where `production` says so, the file's, the variable's and the line's.
fn layer(
    setting: &'static Setting,
    production: Option<bool>,
    file: &[(&'static str, Value)],
    layers: &Layers<'_>,
) -> Result<(Option<Value>, Source), Box<Refusal>> {
    let defaulted = |text: &str| setting.kind.text(text);
    let mut chosen = (setting.default.and_then(defaulted), Source::Default);
    if production == Some(true)
        && let Some(own) = setting.production
    {
        chosen = (defaulted(own), Source::Mode);
    }
    if let Some((_, value)) = file.iter().find(|(path, _)| *path == setting.path) {
        chosen = (Some(value.clone()), Source::File);
    }
    if let Some(variable) = (layers.variables)(setting.variable) {
        let text = variable.to_string_lossy();
        let read = setting.kind.text(&text).ok_or_else(|| {
            let change = setting.kind.unset(setting.variable, &text);
            refused(setting.path, Source::Environment, &change)
        })?;
        chosen = (Some(read), Source::Environment);
    }
    let given = match setting.line {
        Line::None => None,
        Line::Takes(option) => layers.options.get(option).cloned(),
        Line::Implied(option, value) => layers.options.get(option).map(|_| Value::from(value)),
    };
    if let Some(given) = given {
        let read = setting.kind.value(&given).ok_or_else(|| {
            let change = setting.kind.wants(Some(&given));
            refused(setting.path, Source::Flag, &change)
        })?;
        chosen = (Some(read), Source::Flag);
    }
    Ok(chosen)
}

/// Returns `named`, a path the line gives, within `directory` where it is relative.
fn within(directory: Option<&Path>, named: &str) -> PathBuf {
    let named = Path::new(named);
    match directory {
        Some(directory) if named.is_relative() => directory.join(named),
        Some(_) | None => named.to_path_buf(),
    }
}

/// Returns the refusal `settings_refused` of the setting at `path`, whose value came from
/// `source`, with `change`, the change it needs.
fn refused(path: &str, source: Source, change: &str) -> Box<Refusal> {
    // A text is refused only empty, and none of these is: a key the file leaves empty is named
    // `""` (`file::walked`).
    Box::new(
        match (Text::new(path), Text::new(source.word()), Text::new(change)) {
            (Ok(path), Ok(source), Ok(change)) => {
                Refusal::settings_refused(&path, &source, &change)
            }
            _ => Refusal::internal_error(),
        },
    )
}
