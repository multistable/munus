// SPDX-License-Identifier: Apache-2.0
//! The leaves `config check` and `config show`: a server's settings, as `munus serve` reads them
//! from the same line, the same file that `--config` names and the same variables, with no
//! server. They take exactly `serve`'s options, from the one definition the three share
//! (`super::OPTIONS`, `super::parameters`), so no layer is read by one and not another.
//!
//! `config check` reads and checks them as `serve` does, through the same two functions
//! (`super::settled`), so it passes what `serve` starts and refuses what `serve` refuses, with
//! the same `settings_refused`; what it passes may carry warnings (`super::warning`), which change
//! nothing that is admitted. `config show` reads them alone (`super::layered`) and gives each
//! setting's value and where it came from, so that a whole its mode refuses can still be read: a
//! value that no setting takes is refused there too. It gives the command line's profile beside
//! them (`crate::profile`): where its file is looked for, and the server, the credential's source
//! and the output's form, each with where it came from; never a credential.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Outcome, Path, Reason, Text};

use super::settings::schema::restating;
use super::settings::told::{described, listed};
use super::settings::{MODES, Reading, SETTINGS, Source};
use super::{OPTIONS, Warning, layered, parameters, settled, warning};
use crate::command::{Ran, options_alone};
use crate::profile::{self, Origin, Profile};
use crate::{Command, Error, Form, Tree, answer};

/// The path of the leaf that checks.
const CHECK: &str = "config check";

/// The path of the leaf that shows.
const SHOW: &str = "config show";

/// The longest either run takes, in seconds: it reads a file and the variables.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(5) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `config check`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn check() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(CHECK)?,
        Text::new(
            "Checks a server's settings as `munus serve` reads and checks them, with no server: passed, or refused as `serve` would refuse them.",
        )?,
        Text::new(&format!("munus {CHECK} {OPTIONS}"))?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "config": {
                "type": "object",
                "description": "The settings, read and checked as `munus serve` reads and checks them: the mode they run in, and their warnings where they give any.",
                "properties": {
                    "mode": restating(listed(MODES), "mode"),
                    "check": described(json!({ "const": "passed" }), "The settings passed, as `munus serve` checks them; settings it would refuse are refused as `serve` would refuse them."),
                    "warnings": Warning::listed()
                },
                "required": ["mode", "check"],
                "additionalProperties": false
            }
        },
        "required": ["config"],
        "additionalProperties": false
    }))?;
    leaf.examples.push(Text::new(&format!("munus {CHECK}"))?);
    let refusing = [
        (
            Reason::SettingsRefused,
            "munus config check --mode production",
        ),
        (Reason::UnknownOption, "munus config check --host 0.0.0.0"),
        (Reason::InvalidValue, "munus config check --port 65536"),
        (
            Reason::InvalidUsage,
            "munus config check --space dev --space eng",
        ),
    ];
    Command::listing_unprovoked(leaf, options_alone, checked, &refusing, &[])
}

/// Returns the leaf `config show`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn show() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(SHOW)?,
        Text::new(
            "Shows each setting of `munus serve` and of the profile, and where its value came from.",
        )?,
        Text::new(&format!("munus {SHOW} {OPTIONS}"))?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(shown())?;
    leaf.examples.push(Text::new(&format!("munus {SHOW}"))?);
    let refusing = [
        (
            Reason::SettingsRefused,
            "munus config show --config /nonexistent/munus.toml",
        ),
        (Reason::UnknownOption, "munus config show --host 0.0.0.0"),
        (Reason::InvalidValue, "munus config show --port 65536"),
        (
            Reason::InvalidUsage,
            "munus config show --space dev --space eng",
        ),
    ];
    Command::listing_unprovoked(leaf, options_alone, showing, &refusing, &[])
}

/// What a setting's value is in `config show`, and a value of the profile.
const VALUE: &str = "Its value, of the kind it takes, or none where it has none.";

/// Returns the schema of `config show`'s result: each setting by its path, with what it says and
/// its value of its kind or null, of the one shape of a setting, its value and its source, which
/// is said once under `$defs` with each source and each origin of the profile's values.
fn shown() -> Value {
    let properties: Map<String, Value> = (SETTINGS.iter())
        .map(|setting| {
            let held = json!({
                "$ref": "#/$defs/Setting",
                "description": setting.about,
                "properties": {
                    "value": described(json!({ "anyOf": [setting.kind.schema(), { "type": "null" }] }), VALUE)
                }
            });
            (setting.path.to_owned(), held)
        })
        .collect();
    let paths: Vec<&str> = SETTINGS.iter().map(|setting| setting.path).collect();
    let held = |value: Value, what: &str| {
        json!({
            "type": "object",
            "description": what,
            "properties": {
                "value": described(value, VALUE),
                "source": { "$ref": "#/$defs/Origin" }
            },
            "required": ["value", "source"],
            "additionalProperties": false
        })
    };
    let text = json!({ "type": ["string", "null"] });
    let mut file = held(
        text.clone(),
        "Where the profile's file is looked for, none where no variable names a place; and `read`, whether a file was read there.",
    );
    if let Some(properties) = file.get_mut("properties").and_then(Value::as_object_mut) {
        properties.insert(
            "read".to_owned(),
            json!({ "type": "boolean", "description": "Whether a file was read where the profile's file is looked for." }),
        );
    }
    if let Some(required) = file.get_mut("required").and_then(Value::as_array_mut) {
        required.push(json!("read"));
    }
    json!({
        "type": "object",
        "properties": {
            "config": {
                "type": "object",
                "description": "Each setting of `munus serve`, by its path, with its value and where it came from.",
                "properties": properties,
                "required": paths,
                "additionalProperties": false
            },
            "profile": {
                "type": "object",
                "description": "The command line's profile: where its file is looked for, and the server, the space, where the credential comes from, never the credential, the most seconds its command runs, and the output's form, each with where it came from.",
                "properties": {
                    "file": file,
                    "server": held(text.clone(), "The URL of the served munus a session reaches, none where none is named."),
                    "space": held(text.clone(), "The space a session's start reaches where `--space` names none, none where none is named: the server's default, `dev`."),
                    "credential": held(text, "Where a served munus's credential comes from: `MUNUS_TOKEN`; the program of the profile's `credential` command; or `credential` where the command's first word names no program, as it may be the credential itself; never the credential."),
                    "credential_wait": held(json!({ "type": "integer", "minimum": 1, "maximum": 600 }), "The most seconds the profile's `credential` command runs before it is killed, with every program it started, and the line refused."),
                    "output": held(listed(&Form::TOLD), "The form of the output that `--human` does not ask for.")
                },
                "required": ["file", "server", "space", "credential", "credential_wait", "output"],
                "additionalProperties": false
            }
        },
        "required": ["config", "profile"],
        "additionalProperties": false,
        "$defs": defs()
    })
}

/// Returns the shapes `config show`'s result says once: a setting's, its value and its source, and
/// each source of a setting and each origin of a value of the profile.
fn defs() -> Value {
    json!({
        "Setting": {
            "type": "object",
            "description": "A setting of `munus serve`: its value, and where its value came from.",
            "properties": {
                "value": { "description": VALUE },
                "source": { "$ref": "#/$defs/Source" }
            },
            "required": ["value", "source"],
            "additionalProperties": false
        },
        "Source": described(listed(&Source::TOLD), "Where its value came from: the layer that gave it."),
        "Origin": described(listed(&Origin::TOLD), "Where its value came from: the layer of the profile that gave it.")
    })
}

/// Reads and checks the settings, and gives the mode they run in, and their warnings where they
/// give any.
fn checked(tree: &Tree, args: Map<String, Value>) -> Ran {
    match settled(tree.world(), &args, Reading::Serving) {
        Ok(settings) => {
            let mut config = Map::new();
            config.insert("mode".to_owned(), json!(settings.mode().word()));
            config.insert("check".to_owned(), json!("passed"));
            let warnings = warning::of(&settings);
            if !warnings.is_empty() {
                let listed = warnings.iter().map(Warning::value).collect();
                config.insert("warnings".to_owned(), Value::Array(listed));
            }
            let result = json!({ "config": config });
            Ok((Outcome::Result { args, result }, Vec::new()))
        }
        Err(refusal) => answer::helped(CHECK, Some(args), *refusal),
    }
}

/// Reads the settings and the profile, and gives each one's value and source.
fn showing(tree: &Tree, args: Map<String, Value>) -> Ran {
    let settings = match layered(tree.world(), &args) {
        Ok(settings) => settings,
        Err(refusal) => return answer::helped(SHOW, Some(args), *refusal),
    };
    let profile = match Profile::read(&|name| tree.world().variable(name)) {
        Ok(profile) => profile,
        Err(unread) => return answer::helped(SHOW, Some(args), unread.refusal()?),
    };
    let shown = settings.shown(tree.world().directory());
    let result = json!({ "config": shown, "profile": profiled(&profile) });
    Ok((Outcome::Result { args, result }, Vec::new()))
}

/// Returns each value of `profile` with where it came from: where its file is looked for, the
/// server, where the credential comes from, never the credential, the most seconds its command
/// runs, and the form.
fn profiled(profile: &Profile) -> Value {
    let held = |value: Value, origin: Origin| json!({ "value": value, "source": origin.word() });
    let none = || held(Value::Null, Origin::Default);
    let file = profile.file().map_or_else(
        || json!({ "value": null, "source": Origin::Default.word(), "read": false }),
        |(path, origin, read)| {
            json!({
                "value": path.to_string_lossy(),
                "source": origin.word(),
                "read": read == profile::Read::Read
            })
        },
    );
    let server = (profile.server()).map_or_else(none, |(server, origin)| {
        held(json!(server.to_string()), *origin)
    });
    let credential = profile.source().map_or_else(none, |(source, origin)| {
        held(json!(source.shown()), *origin)
    });
    let space = (profile.space()).map_or_else(none, |(space, origin)| held(json!(space), *origin));
    let (wait, waited) = profile.wait();
    let (form, origin) = profile.output().unwrap_or((Form::Json, Origin::Default));
    let output = held(json!(form.word()), origin);
    json!({
        "file": file,
        "server": server,
        "space": space,
        "credential": credential,
        "credential_wait": held(json!(wait), waited),
        "output": output
    })
}
