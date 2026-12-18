// SPDX-License-Identifier: Apache-2.0
//! The profile: the command line's own settings, for the person or the agent who runs it: the
//! server a session reaches by its URL, where its credential comes from, and the form of the
//! output. It is read at each command, from the user's own file and the environment, so a change
//! takes effect at the next one.
//!
//! Each value is read in layers, each over the one before: its default, the profile's file, its
//! variable, then the line, where a flag gives it (`--server`, `--human`). The file is
//! `MUNUS_PROFILE` where it is set, else `profile.toml` under `$XDG_CONFIG_HOME/munus`, else
//! under `~/.config/munus`; a file at neither is no profile. It is read strictly: a TOML table of
//! `server`, the URL `http://<host>:<port>`; `space`, the space a session's start reaches, as
//! `MUNUS_SPACE` and `--space` name it too; `credential`, the command that prints a credential
//! for the server, as a list of words, run with no shell; `credential_wait`, the most seconds that
//! command runs; and `output`, `json` or `human`. A key of another name, a value of another kind, a
//! variable's value not understood, or a file that is no TOML is refused `invalid_setting`, at
//! every command, as `MUNUS_OUTPUT` is.
//!
//! No credential is ever written in the file: it names a command that prints one, or
//! `MUNUS_TOKEN` holds one, which this module never reads; whether it is set alone. Since the
//! `credential` key is where one written by mistake would be, its value is never shown in a
//! refusal: `invalid_setting` gives its kind alone; and its first word is shown only where it names a
//! program ([`Source::shown`]). A user and a password in a server's URL are never shown either.
//! Getting it is `credential`'s; the form that the
//! line, the variable and the profile ask for is `form`'s.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use client::Server;
use toml::de::{DeTable, DeValue};
use wire::{Refusal, Text};

use crate::bound::{ARGUMENT, cut};
use form::{Form, OUTPUT};

pub(crate) mod credential;
pub(crate) mod form;

/// The variable that names the profile's file.
pub const PROFILE: &str = "MUNUS_PROFILE";

/// The variable that names the server a session reaches by its URL.
pub const SERVER: &str = "MUNUS_SERVER";

/// The variable that names the space a session's start reaches, as a server's start reads it for
/// the space it serves.
pub const SPACE: &str = "MUNUS_SPACE";

/// The variable that holds a served munus's credential itself, which nothing prints.
pub const TOKEN: &str = "MUNUS_TOKEN";

/// The profile's key that names the command that prints a credential.
pub const CREDENTIAL: &str = "credential";

/// The folders a program is looked for in by its name where `PATH` is unset, as the system does.
const FOLDERS: &str = "/usr/bin:/bin";

/// The longest profile read, in bytes: far past any profile of three keys.
const LONGEST: u64 = 1 << 16;

/// What a server's URL takes, as a refusal says it.
const URL: &str = "a URL `http://<host>:<port>`";

/// The keys of the file, in the order the page gives them.
const KEYS: [&str; 5] = ["server", "space", CREDENTIAL, "credential_wait", "output"];

/// The most seconds the credential command runs where the profile does not say: long enough for a
/// platform's command line to mint a credential, short enough that a command that hangs is soon
/// refused.
pub const WAIT: u16 = 30;

/// The most seconds a profile lets the credential command run.
const LONGEST_WAIT: u16 = 600;

/// What `credential_wait` takes, as a refusal says it.
const WAITED: &str = "a whole number of seconds from 1 to 600";

/// Where a value of the profile came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Its default.
    Default,
    /// The profile's file.
    File,
    /// Its variable.
    Environment,
    /// Its flag on the line.
    Line,
}

impl Origin {
    /// Each origin's word, in the order the layers are read.
    pub const WORDS: [&'static str; 4] = ["default", "file", "environment", "line"];

    /// Returns the origin's word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::File => "file",
            Self::Environment => "environment",
            Self::Line => "line",
        }
    }
}

/// A value of a setting that is not understood: the setting, as it is named, the value as it was
/// set, and what the setting takes, which `invalid_setting` carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// The setting, as it is named: a variable, or a key of the profile's file after its path.
    pub setting: String,
    /// The value, as it was set.
    pub value: String,
    /// What the setting takes.
    pub expected: String,
}

impl Unread {
    /// Returns the refusal `invalid_setting` of this value, each text cut.
    ///
    /// # Errors
    ///
    /// A fault where a text is empty, which no reading gives.
    pub fn refusal(self) -> Result<Refusal, wire::Error> {
        Ok(Refusal::invalid_setting(
            &Text::new(&cut(&self.setting))?,
            &Text::new(&cut(&self.value))?,
            &Text::new(&self.expected)?,
        ))
    }
}

/// Whether a profile's file was read where it is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    /// A file was there, and read.
    Read,
    /// No file is there, which is no profile.
    Absent,
}

/// Where a served munus's credential comes from: `MUNUS_TOKEN`, or the profile's command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// `MUNUS_TOKEN`, set and not empty.
    Variable,
    /// The command the profile's `credential` names.
    Command {
        /// Its words: its program, then its arguments.
        words: Vec<String>,
        /// Whether its first word names a program: a file by its path, or by its name in a folder of
        /// `PATH`.
        found: bool,
    },
}

impl Source {
    /// Returns the command of `words`, its program looked for as the system does that starts it: by
    /// its path, or by its name in the folders of `path`, what `PATH` holds, or of [`FOLDERS`] where
    /// it is unset.
    fn command(words: Vec<String>, path: Option<OsString>) -> Self {
        let found = words.first().is_some_and(|program| {
            if program.contains('/') {
                return Path::new(program).is_file();
            }
            let folders = path.unwrap_or_else(|| FOLDERS.into());
            std::env::split_paths(&folders).any(|folder| folder.join(program).is_file())
        });
        Self::Command { words, found }
    }

    /// Returns what it is shown as, in a refusal or by `config show`: `MUNUS_TOKEN`; the command's
    /// program; or the profile's key, [`CREDENTIAL`], where the command's first word names no
    /// program, as that word may be the credential itself, written there by mistake.
    #[must_use]
    pub fn shown(&self) -> &str {
        match self {
            Self::Variable => TOKEN,
            Self::Command { words, found: true } => {
                words.first().map_or(CREDENTIAL, String::as_str)
            }
            Self::Command { found: false, .. } => CREDENTIAL,
        }
    }
}

/// The profile, as one command reads it: each value with where it came from, and no credential.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Where its file is looked for, with where that path came from, and whether a file was read
    /// there; none where no variable names a place.
    file: Option<(PathBuf, Origin, Read)>,
    /// The server, from `MUNUS_SERVER` or the file.
    server: Option<(Server, Origin)>,
    /// The space a session's start reaches, from `MUNUS_SPACE` or the file.
    space: Option<(String, Origin)>,
    /// Where the credential comes from, from `MUNUS_TOKEN` or the file.
    source: Option<(Source, Origin)>,
    /// The most seconds the credential command runs, from the file; none for [`WAIT`].
    wait: Option<u16>,
    /// The form of the output, from `MUNUS_OUTPUT` or the file.
    output: Option<(Form, Origin)>,
}

impl Profile {
    /// Returns the profile that `variable`, which returns a variable's value by its name, and the
    /// file it names give. An empty variable is no value.
    ///
    /// # Errors
    ///
    /// [`Unread`] for `MUNUS_OUTPUT` or `MUNUS_SERVER` not understood, a `MUNUS_PROFILE` that
    /// names no file this user can read, or a file that is no profile.
    pub fn read(variable: &dyn Fn(&str) -> Option<OsString>) -> Result<Self, Unread> {
        let text = |name: &str| {
            variable(name)
                .map(|value| value.to_string_lossy().into_owned())
                .filter(|value| !value.is_empty())
        };
        let output = text(OUTPUT)
            .map(|value| {
                let form = Form::named(&value).ok_or_else(|| Unread {
                    setting: OUTPUT.to_owned(),
                    value: value.clone(),
                    expected: Form::expected(),
                })?;
                Ok((form, Origin::Environment))
            })
            .transpose()?;
        let server = text(SERVER)
            .map(|value| Ok((served(SERVER, &value)?, Origin::Environment)))
            .transpose()?;
        let space = text(SPACE)
            .map(|value| Ok((spaced(SPACE, &value)?, Origin::Environment)))
            .transpose()?;
        let source = text(TOKEN).map(|_| (Source::Variable, Origin::Environment));
        let mut profile = Self {
            file: None,
            server,
            space,
            source,
            wait: None,
            output,
        };
        let Some((path, origin)) = located(variable) else {
            return Ok(profile);
        };
        let Some(file) = filed(&path, origin)? else {
            profile.file = Some((path, origin, Read::Absent));
            return Ok(profile);
        };
        profile.file = Some((path, origin, Read::Read));
        profile.server = profile
            .server
            .or(file.server.map(|one| (one, Origin::File)));
        profile.space = (profile.space).or(file.space.map(|one| (one, Origin::File)));
        profile.source = (profile.source).or(file.command.map(|words| {
            let command = Source::command(words, variable("PATH"));
            (command, Origin::File)
        }));
        profile.wait = file.wait;
        profile.output = profile
            .output
            .or(file.output.map(|one| (one, Origin::File)));
        Ok(profile)
    }

    /// Returns where its file is looked for, with where that path came from, and whether a file
    /// was read there.
    #[must_use]
    pub fn file(&self) -> Option<(&Path, Origin, Read)> {
        (self.file.as_ref()).map(|(path, origin, read)| (path.as_path(), *origin, *read))
    }

    /// Returns the server a session reaches by its URL, with where it came from.
    #[must_use]
    pub const fn server(&self) -> Option<&(Server, Origin)> {
        self.server.as_ref()
    }

    /// Returns the space a session's start reaches, with where it came from; none for the
    /// default, the space a server serves where it is told none.
    #[must_use]
    pub const fn space(&self) -> Option<&(String, Origin)> {
        self.space.as_ref()
    }

    /// Returns where the credential comes from, with where that was said.
    #[must_use]
    pub const fn source(&self) -> Option<&(Source, Origin)> {
        self.source.as_ref()
    }

    /// Returns the most seconds the credential command runs, with where that came from: the
    /// file, or [`WAIT`] by default.
    #[must_use]
    pub fn wait(&self) -> (u16, Origin) {
        self.wait
            .map_or((WAIT, Origin::Default), |wait| (wait, Origin::File))
    }

    /// Returns the form of the output it asks for, with where it came from; none for the default.
    #[must_use]
    pub const fn output(&self) -> Option<(Form, Origin)> {
        self.output
    }
}

/// Returns the server that `value`, the setting `setting`'s, names.
///
/// # Errors
///
/// [`Unread`] where it is no URL a client calls.
pub fn served(setting: &str, value: &str) -> Result<Server, Unread> {
    value.parse::<Server>().map_err(|_| Unread {
        setting: setting.to_owned(),
        value: shown(&nameless(value)),
        expected: URL.to_owned(),
    })
}

/// Returns `url` with the user and the password before its host, where it holds any, written as
/// [`postgres_address::HIDDEN`], as one in a database's address is.
fn nameless(url: &str) -> String {
    let Some((before, host)) = url.rsplit_once('@') else {
        return url.to_owned();
    };
    let scheme =
        (before.split_once("://")).map_or(String::new(), |(scheme, _)| format!("{scheme}://"));
    format!("{scheme}{}@{host}", postgres_address::HIDDEN)
}

/// Returns the space that `value`, the setting `setting`'s, names: a text of 1 to
/// [`ARGUMENT`] characters, as a server's `space` takes.
///
/// # Errors
///
/// [`Unread`] where it is longer.
fn spaced(setting: &str, value: &str) -> Result<String, Unread> {
    let count = value.chars().count();
    if (1..=ARGUMENT).contains(&count) {
        return Ok(value.to_owned());
    }
    Err(Unread {
        setting: setting.to_owned(),
        value: shown(value),
        expected: named(),
    })
}

/// Returns what `space` takes, as a refusal says it.
fn named() -> String {
    format!("a text of 1 to {ARGUMENT} characters")
}

/// Returns a text as a refusal shows it, an empty one in words, since a refusal's value is never
/// empty.
fn shown(text: &str) -> String {
    if text.is_empty() {
        "an empty text".to_owned()
    } else {
        text.to_owned()
    }
}

/// Returns where the profile's file is, and where that path came from: `MUNUS_PROFILE`, else
/// under `$XDG_CONFIG_HOME`, where it is an absolute path, else under `$HOME`; none where no
/// variable gives one.
fn located(variable: &dyn Fn(&str) -> Option<OsString>) -> Option<(PathBuf, Origin)> {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    if let Some(named) = set(PROFILE) {
        return Some((PathBuf::from(named), Origin::Environment));
    }
    let config = set("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some((config.join("munus").join("profile.toml"), Origin::Default))
}

/// What the profile's file gives.
#[derive(Default)]
struct Filed {
    /// Its `server`.
    server: Option<Server>,
    /// Its `space`.
    space: Option<String>,
    /// Its `credential` command.
    command: Option<Vec<String>>,
    /// Its `credential_wait`.
    wait: Option<u16>,
    /// Its `output`.
    output: Option<Form>,
}

/// Returns what the file at `path` gives, none where no file is there and its path is the
/// default's.
///
/// # Errors
///
/// [`Unread`] naming `MUNUS_PROFILE` where it names no file this user can read; naming the file
/// where it is too long, unreadable or no TOML; naming the key where it is no key of a profile or
/// holds a value it does not take.
fn filed(path: &Path, origin: Origin) -> Result<Option<Filed>, Unread> {
    let shown = path.display().to_string();
    let whole = |why: &str| Unread {
        setting: shown.clone(),
        value: why.to_owned(),
        expected: format!("a TOML table of {}", listed()),
    };
    let length = match std::fs::metadata(path) {
        Ok(found) => found.len(),
        Err(_) if origin == Origin::Default => return Ok(None),
        Err(_) => {
            return Err(Unread {
                setting: PROFILE.to_owned(),
                value: shown,
                expected: "the path of a profile file that this user can read".to_owned(),
            });
        }
    };
    if length > LONGEST {
        return Err(whole(&format!("a file of {length} bytes")));
    }
    let text = std::fs::read_to_string(path)
        .map_err(|_| whole("a file this user cannot read as UTF-8"))?;
    let document = DeTable::parse(&text).map_err(|error| whole(error.message()))?;
    let mut file = Filed::default();
    for (key, value) in document.get_ref() {
        let key = key.get_ref().as_ref();
        let unread = |value: String, expected: &str| Unread {
            setting: format!("{shown}: {key}"),
            value,
            expected: expected.to_owned(),
        };
        let as_set = || written(value.get_ref());
        match key {
            "server" => {
                let Some(url) = texted(value.get_ref()) else {
                    return Err(unread(as_set(), URL));
                };
                let server = served(&format!("{shown}: {key}"), url)?;
                file.server = Some(server);
            }
            "space" => {
                let Some(named) = texted(value.get_ref()) else {
                    return Err(unread(as_set(), &named()));
                };
                file.space = Some(spaced(&format!("{shown}: {key}"), named)?);
            }
            CREDENTIAL => {
                let words = command(value.get_ref()).ok_or_else(|| {
                    unread(
                        kind(value.get_ref()),
                        "a list of words, the program first, none empty, as `[\"<program>\", \"<argument>\"]`; never the credential itself",
                    )
                })?;
                file.command = Some(words);
            }
            "credential_wait" => {
                let wait = waited(value.get_ref()).ok_or_else(|| unread(as_set(), WAITED))?;
                file.wait = Some(wait);
            }
            "output" => {
                let form = texted(value.get_ref()).and_then(Form::named);
                file.output = Some(form.ok_or_else(|| unread(as_set(), &Form::expected()))?);
            }
            other => {
                return Err(Unread {
                    setting: format!("{shown}: {other}"),
                    value: other.to_owned(),
                    expected: format!("a key of a profile: {}", listed()),
                });
            }
        }
    }
    Ok(Some(file))
}

/// Returns the profile's keys, each quoted, as a refusal lists them.
fn listed() -> String {
    let quoted: Vec<String> = KEYS.iter().map(|key| format!("`{key}`")).collect();
    quoted.join(", ")
}

/// Returns the words of a credential command: a list of texts, the first the program, none empty.
fn command(value: &DeValue<'_>) -> Option<Vec<String>> {
    let DeValue::Array(words) = value else {
        return None;
    };
    let words: Vec<String> = (words.iter())
        .map(|word| {
            texted(word.get_ref())
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
        })
        .collect::<Option<_>>()?;
    (!words.is_empty()).then_some(words)
}

/// Returns the text a TOML value holds; none where it holds another kind.
fn texted<'a>(value: &'a DeValue<'_>) -> Option<&'a str> {
    match value {
        DeValue::String(text) => Some(text),
        DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_)
        | DeValue::Table(_) => None,
    }
}

/// Returns the seconds a TOML value holds, a whole number from 1 to [`LONGEST_WAIT`]; none where
/// it holds another.
fn waited(value: &DeValue<'_>) -> Option<u16> {
    let DeValue::Integer(number) = value else {
        return None;
    };
    let seconds = u16::from_str_radix(number.as_str(), number.radix()).ok()?;
    (1..=LONGEST_WAIT).contains(&seconds).then_some(seconds)
}

/// Returns a TOML value's kind alone, as a refusal shows a value it never shows: the
/// `credential` key's, where a credential written by mistake would be.
fn kind(value: &DeValue<'_>) -> String {
    match value {
        DeValue::String(_) => "a text",
        DeValue::Integer(_) => "a whole number",
        DeValue::Float(_) => "a number with a fraction",
        DeValue::Boolean(_) => "true or false",
        DeValue::Datetime(_) => "a date",
        DeValue::Array(_) => "a list",
        DeValue::Table(_) => "a table",
    }
    .to_owned()
}

/// Returns a TOML value as a refusal shows it: a text as it is, any other kind by its kind.
fn written(value: &DeValue<'_>) -> String {
    match value {
        DeValue::String(text) => shown(text),
        DeValue::Integer(number) => number.as_str().to_owned(),
        DeValue::Float(_) => "a number with a fraction".to_owned(),
        DeValue::Boolean(yes) => yes.to_string(),
        DeValue::Datetime(_) => "a date".to_owned(),
        DeValue::Array(_) => "a list".to_owned(),
        DeValue::Table(_) => "a table".to_owned(),
    }
}
