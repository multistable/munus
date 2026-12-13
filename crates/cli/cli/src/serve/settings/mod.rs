// SPDX-License-Identifier: Apache-2.0
//! The settings of `munus serve`: how the process runs, never what a space holds, which is its
//! charter's. Each setting is a row of one table ([`SETTINGS`]).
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

mod file;
pub mod schema;
mod table;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};
use wire::{Refusal, Text};

pub use table::{
    CLOCKS, IDENTITIES, ISSUER, ISSUERS, Kind, LOOPBACK, Line, MODES, SETTINGS, STORES, Setting,
};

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

/// An issuer whose tokens a server takes, as `identity.issuers` names it.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::settings::Issuer;
///
/// let issuer = Issuer {
///     issuer: "reveal-platform".to_owned(),
///     jwks: "https://api.example/auth/jwks.json".to_owned(),
///     audience: "munus-dev".to_owned(),
///     prefix: "cs".to_owned(),
/// };
/// assert_eq!(issuer.prefix, "cs");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issuer {
    /// Its `iss`, which a token names exactly.
    pub issuer: String,
    /// The address of its keys.
    pub jwks: String,
    /// The audience its tokens must name.
    pub audience: String,
    /// The prefix its subjects are named under.
    pub prefix: String,
}

impl Issuer {
    /// Returns the issuer that `value`, a table of `identity.issuers`, names, where it names
    /// each of its four.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key)?.as_str().map(str::to_owned);
        Some(Self {
            issuer: text("issuer")?,
            jwks: text("jwks")?,
            audience: text("audience")?,
            prefix: text("prefix")?,
        })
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
    /// the owner is a principal an issuer's token names.
    ///
    /// # Errors
    ///
    /// `settings_refused` naming the first setting that breaks a rule, with the change it needs.
    pub fn check(&self) -> Result<(), Box<Refusal>> {
        let mut broken = rules(self).into_iter().flatten();
        broken.next().map_or(Ok(()), Err)
    }

    /// Returns each setting, its value or null, and where it came from, by its path, in the
    /// table's order: what `munus config show` prints.
    #[must_use]
    pub fn shown(&self) -> Value {
        let shown: Map<String, Value> = (self.values.iter())
            .map(|(setting, value, source)| {
                let value = value.clone().unwrap_or(Value::Null);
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
fn rules(settings: &Settings) -> [Option<Box<Refusal>>; 9] {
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
            (Some("memory"), true) => at(
                "store.data",
                "Remove it, or set `store.kind` to `directory`: a store in memory keeps no directory.",
            ),
            _ => None,
        },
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
                "Name the issuers whose tokens `oidc` takes, each a table `[[identity.issuers]]` of `issuer`, `jwks`, `audience` and `prefix`, or set `identity.kind` to `development`.",
            ),
            (Some("development"), false) => at(
                "identity.issuers",
                "Remove it, or set `identity.kind` to `oidc`: development's identity reads no issuer.",
            ),
            _ => None,
        },
        twice(&issuers).and_then(|change| at("identity.issuers", &change)),
        unpinned(&issuers).and_then(|change| at("identity.issuers", &change)),
        unnamed(settings, &issuers).and_then(|change| at("owner", &change)),
    ]
}

/// Returns the change that the owner needs under `oidc` where no issuer's token can name it: a
/// principal `<prefix>:<sub>`, its prefix one of `issuers`', since a call's principal is then its
/// token's alone, and an owner no token names could never act.
fn unnamed(settings: &Settings, issuers: &[Issuer]) -> Option<String> {
    if settings.text("identity.kind") != Some("oidc") || issuers.is_empty() {
        return None;
    }
    let owner = settings.text("owner").unwrap_or_default();
    let named = issuers.iter().any(|issuer| {
        (owner.strip_prefix(issuer.prefix.as_str()))
            .and_then(|rest| rest.strip_prefix(':'))
            .is_some_and(|sub| !sub.is_empty())
    });
    let prefixes: Vec<String> = (issuers.iter())
        .map(|issuer| format!("`{}:`", issuer.prefix))
        .collect();
    (!named).then(|| {
        format!(
            "Name as the owner the principal that an issuer's token names, `<prefix>:<sub>`, under {}: with `oidc` a call's principal is its token's, and no token names `{owner}`.",
            prefixes.join(" or ")
        )
    })
}

/// Returns the change that `issuers` need where two share a prefix, whose subjects would then
/// name one principal, or an `iss`, whose tokens would then have two prefixes.
fn twice(issuers: &[Issuer]) -> Option<String> {
    let mut seen: Vec<&Issuer> = Vec::new();
    for issuer in issuers {
        if seen.iter().any(|other| other.prefix == issuer.prefix) {
            return Some(format!(
                "Give each issuer a prefix of its own: `{}` is given twice, and the subjects of its two issuers would name one principal.",
                issuer.prefix
            ));
        }
        if seen.iter().any(|other| other.issuer == issuer.issuer) {
            return Some(format!(
                "Name each issuer once: `{}` is named twice, and its tokens would have two prefixes.",
                issuer.issuer
            ));
        }
        seen.push(issuer);
    }
    None
}

/// Returns the change that the first of `issuers` whose keys' address is not pinned needs: an
/// address in `https`, or in `http` on this machine's loopback, with no user or password in it.
fn unpinned(issuers: &[Issuer]) -> Option<String> {
    let pinned = |jwks: &str| {
        url::Url::parse(jwks).is_ok_and(|address| {
            let plain = match address.host() {
                Some(url::Host::Ipv4(ip)) => ip == Ipv4Addr::LOCALHOST,
                Some(url::Host::Domain(name)) => name == "localhost",
                Some(url::Host::Ipv6(_)) | None => false,
            };
            let scheme = address.scheme() == "https" && address.host().is_some()
                || address.scheme() == "http" && plain;
            scheme && address.username().is_empty() && address.password().is_none()
        })
    };
    (issuers.iter().find(|issuer| !pinned(&issuer.jwks))).map(|issuer| {
        format!(
            "Give the issuer `{}` a `jwks` address in `https`, or in `http` on `127.0.0.1` or `localhost`, with no user or password: keys read in plain HTTP from another machine could be anyone's.",
            issuer.issuer
        )
    })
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
            let takes = setting.kind.takes();
            let change = format!("Set `{}` to {takes}, or unset it.", setting.variable);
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
            let change = format!("Give it {}.", setting.kind.takes());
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
