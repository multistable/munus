// SPDX-License-Identifier: Apache-2.0
//! The leaves `config check` and `config show`: a server's settings, as `munus serve` reads them
//! from the same file that `--config` names and the same variables, with no server. They take no
//! other option: a deployment gives its settings in a file and variables, and `serve`'s other
//! options are for a person's line.
//!
//! `config check` reads and checks them as `serve` does, through the same two functions
//! (`super::settled`), so it passes what `serve` starts and refuses what `serve` refuses, with
//! the same `settings_refused`. `config show` reads them alone (`super::layered`) and gives each
//! setting's value and where it came from, so that a whole its mode refuses can still be read: a
//! value that no setting takes is refused there too.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Outcome, Path, Reason, Text};

use super::settings::{MODES, SETTINGS, Source};
use super::{config, layered, settled};
use crate::command::{Ran, options_alone};
use crate::{Command, Error, Tree, answer};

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
        Text::new(&format!("munus {CHECK} [--config <config>]"))?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(options())?;
    leaf.result = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "config": {
                "type": "object",
                "properties": {
                    "mode": { "enum": MODES },
                    "check": { "const": "passed" }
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
            "munus config check --config /nonexistent/munus.toml",
        ),
        (Reason::UnknownOption, "munus config check --port 0"),
        (
            Reason::InvalidUsage,
            "munus config check --config a.toml --config b.toml",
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
            "Shows each setting of a server as `munus serve` reads it, and where its value came from: default, mode, file, environment or line.",
        )?,
        Text::new(&format!("munus {SHOW} [--config <config>]"))?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(options())?;
    leaf.result = serde_json::from_value(shown())?;
    leaf.examples.push(Text::new(&format!("munus {SHOW}"))?);
    let refusing = [
        (
            Reason::SettingsRefused,
            "munus config show --config /nonexistent/munus.toml",
        ),
        (Reason::UnknownOption, "munus config show --mode production"),
        (
            Reason::InvalidUsage,
            "munus config show --config a.toml --config b.toml",
        ),
    ];
    Command::listing_unprovoked(leaf, options_alone, showing, &refusing, &[])
}

/// Returns the schema of the options both leaves take: `--config` alone. The mode and every other
/// setting come from the file and the variables, as a deployment gives them.
fn options() -> Value {
    json!({
        "type": "object",
        "properties": { "config": config() },
        "additionalProperties": false
    })
}

/// Returns the schema of `config show`'s result: each setting by its path, its value of its kind
/// or null, and its source.
fn shown() -> Value {
    let properties: Map<String, Value> = (SETTINGS.iter())
        .map(|setting| {
            let held = json!({
                "type": "object",
                "properties": {
                    "value": { "anyOf": [setting.kind.schema(), { "type": "null" }] },
                    "source": { "enum": Source::WORDS }
                },
                "required": ["value", "source"],
                "additionalProperties": false
            });
            (setting.path.to_owned(), held)
        })
        .collect();
    let paths: Vec<&str> = SETTINGS.iter().map(|setting| setting.path).collect();
    json!({
        "type": "object",
        "properties": {
            "config": {
                "type": "object",
                "properties": properties,
                "required": paths,
                "additionalProperties": false
            }
        },
        "required": ["config"],
        "additionalProperties": false
    })
}

/// Reads and checks the settings, and gives the mode they run in.
fn checked(tree: &Tree, args: Map<String, Value>) -> Ran {
    match settled(tree.world(), &args) {
        Ok(settings) => {
            let result = json!({ "config": { "mode": settings.mode().word(), "check": "passed" } });
            Ok((Outcome::Result { args, result }, Vec::new()))
        }
        Err(refusal) => answer::helped(CHECK, Some(args), *refusal),
    }
}

/// Reads the settings, and gives each one's value and source.
fn showing(tree: &Tree, args: Map<String, Value>) -> Ran {
    match layered(tree.world(), &args) {
        Ok(settings) => {
            let result = json!({ "config": settings.shown() });
            Ok((Outcome::Result { args, result }, Vec::new()))
        }
        Err(refusal) => answer::helped(SHOW, Some(args), *refusal),
    }
}
