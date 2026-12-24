// SPDX-License-Identifier: Apache-2.0
//! The leaf `session`: reads the session's file at its key alone, and prints its seat, its turn and
//! the ids of its unsure acts. It calls no server and reads no token. A file that is another
//! session's, as `MUNUS_SESSION` or the worktree's path tells, is answered as none.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, NextAction, Path, Reason, Refusal, Text};

use super::file::{Sessions, state_directory};
use super::key::{KEY_LONGEST, key, own};
use super::record::shared;
use super::{Stopped, ran};
use crate::command::options_alone;
use crate::describe::told::described;
use crate::{Command, Error, Ran, Tree, World, shell};

/// The leaf's path.
const PATH: &str = "session";

/// The longest a read of the file takes, in seconds.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(5) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `session`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Shows the session at its key, from its file alone: its seat, its server, its turn and its unsure acts.",
        )?,
        Text::new("munus session [--key <key>]")?,
        Effect::Read,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "key": {
                "description": format!("The key the session is kept at, at most {KEY_LONGEST} characters: by default `MUNUS_KEY`, else the worktree's name."),
                "type": "string",
                "minLength": 1,
                "maxLength": KEY_LONGEST
            }
        },
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_value(result())?;
    for example in ["munus session", "munus session --key bo"] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::NoSession, "munus session --key nobody"),
        (
            Reason::InvalidValue,
            "munus session --key nineteen-characters",
        ),
        (Reason::UnknownOption, "munus session --seat agent/ana"),
        (Reason::InvalidUsage, "munus session ana"),
    ];
    let unprovoked = [Reason::KeyUnusable, Reason::ServerNotPlain];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &unprovoked)
}

/// Returns the schema of the leaf's result: the session as its file keeps it, the token aside.
fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "session": {
                "type": "object",
                "description": "The session as its file keeps it, the token aside.",
                "properties": {
                    "key": shared("key"),
                    "seat": shared("seat"),
                    "principal": {
                        "description": "The principal it states, its key, at a development server; none at a served munus, whose credential names it.",
                        "type": "string"
                    },
                    "server": shared("server"),
                    "space": shared("space"),
                    "turn": {
                        "type": "object",
                        "description": "Its turn: the nonce its turns are named by, how many it has named, and the one that is open.",
                        "properties": {
                            "nonce": described(json!({ "type": "string" }), "The nonce its turns are named by, 64 random bits as hexadecimal digits."),
                            "count": described(json!({ "type": "integer", "minimum": 0 }), "How many turns it has named."),
                            "open": described(json!({ "type": ["string", "null"] }), "The turn that is open, by its name, `<nonce>-<count>`, which an act names unless it says `--turn none`; none where no turn is open.")
                        },
                        "required": ["nonce", "count", "open"],
                        "additionalProperties": false
                    },
                    "unsure": described(json!({ "type": "array", "items": { "type": "string" } }), "The ids of its acts whose answer was lost, each kept with its literal retry until an answer decides it.")
                },
                "required": ["key", "seat", "server", "space", "turn", "unsure"],
                "additionalProperties": false
            }
        },
        "required": ["session"],
        "additionalProperties": false
    })
}

/// Reads the session at the key, and gives it as the result.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = shown(tree.world(), &args);
    ran(PATH, args, came, Vec::new())
}

/// Returns the session at the key in `world`, as the leaf prints it.
fn shown(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let key = key(world, args.get("key").and_then(Value::as_str))?;
    let none = || Stopped::Refused(Box::new(Refusal::no_session(&key.text)));
    let state = state_directory(world).ok_or_else(none)?;
    let session = Sessions::of(&state)
        .read(key.text.as_str())?
        .filter(|session| own(world, &key, session))
        .ok_or_else(none)?;
    session.plain(key.text.as_str())?;
    let principal = session
        .principal()
        .map(|principal| ("principal", json!(principal)));
    let shown: Map<String, Value> = [("key", json!(session.key)), ("seat", json!(session.seat))]
        .into_iter()
        .chain(principal)
        .chain([
            ("server", json!(session.server)),
            ("space", json!(session.space)),
            (
                "turn",
                json!({ "nonce": session.nonce, "count": session.count, "open": session.open }),
            ),
            (
                "unsure",
                json!(
                    session
                        .unsure
                        .iter()
                        .map(|kept| kept.id.as_str())
                        .collect::<Vec<&str>>()
                ),
            ),
        ])
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    Ok(json!({ "session": shown }))
}

/// Returns `munus session --key <started>`, which shows the session a start kept at `started`
/// from any directory and under any `MUNUS_KEY`; where a command with no `--key` would find another
/// key in `world`, its description says that the commands that act find the session only where
/// `MUNUS_KEY` names it.
pub(crate) fn at(world: &World, started: &str) -> Result<NextAction, Error> {
    let found = key(world, None).ok().map(|found| found.text);
    let description = if found.as_ref().map(Text::as_str) == Some(started) {
        format!("Show the session at `{started}`")
    } else {
        format!(
            "Show the session at `{started}`; the commands that act find it only where `MUNUS_KEY` is `{started}`"
        )
    };
    Ok(NextAction::new(
        Text::new(&shell::line(
            ["session".to_owned()]
                .into_iter()
                .chain(shell::option("key", started)),
        ))?,
        Text::new(&description)?,
    ))
}
