// SPDX-License-Identifier: Apache-2.0
//! The leaf `again`: sends the act whose answer was lost, kept in the session's file under its
//! id, again, byte for byte, through its literal retry: the server answers it as it was recorded,
//! or, where it never landed, decides it now. It prints the act's receipt, as the act's leaf would
//! have; and a start that lands begins its session.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Path, Reason, Refusal, Text};

use super::act::{Sent, Through, send, settled, through_at, token};
use super::acts::{RELAYED, WORLDLY};
use super::key::KEY_LONGEST;
use super::{Stopped, ran};
use crate::bound::ARGUMENT;
use crate::{Command, Error, Ran, Tree, World};

/// The leaf's path.
pub(crate) const PATH: &str = "again";

/// The id the census's world keeps a retry under, whose act lands when it is sent again.
pub(crate) const KEPT: &str = "0123456789abcdef0123456789abcdef";

/// The reasons only a running server relays about the act sent again, beside [`RELAYED`]: those
/// of every act's leaf, and of a start's take.
const RELAYED_TOO: [Reason; 10] = [
    Reason::Repeat,
    Reason::Pair,
    Reason::TurnEnded,
    Reason::NoSuchTurn,
    Reason::NotCustodian,
    Reason::NotOwed,
    Reason::BuiltIn,
    Reason::Closed,
    Reason::NotEligible,
    Reason::Undeclared,
];

/// The longest it runs, in seconds, as an act's leaf does.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `again`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new("Sends an act whose answer was lost again, under its id, byte for byte.")?,
        Text::new("munus again <id> [--key <key>]")?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "id": {
                "description": "The id of the act, as `unsure` gives it and `munus session` lists it.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            },
            "key": {
                "description": format!("The key the act is kept at, at most {KEY_LONGEST} characters: by default `MUNUS_KEY`, else the worktree's name; `owner` for an act of the space's owner, as `unsure` names it."),
                "type": "string",
                "minLength": 1,
                "maxLength": KEY_LONGEST
            }
        },
        "required": ["id"],
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_str(wire::RECEIPT_SCHEMA)?;
    leaf.examples
        .push(Text::new(&format!("munus again {KEPT}"))?);
    let refusing = [
        (
            Reason::UnknownName,
            "munus again ffffffffffffffffffffffffffffffff",
        ),
        (
            Reason::Unsure,
            "munus again 11111111111111111111111111111111",
        ),
        (
            Reason::NotRunning,
            "munus again 22222222222222222222222222222222",
        ),
        (Reason::InvalidUsage, "munus again"),
        (
            Reason::UnknownOption,
            "munus again 11111111111111111111111111111111 --text ready",
        ),
    ];
    let unprovoked: Vec<Reason> = (WORLDLY.iter().chain(&RELAYED).chain(&RELAYED_TOO))
        .copied()
        .collect();
    Command::listing_unprovoked(leaf, resolve, run, &refusing, &unprovoked)
}

/// Reads the one word after the path as the act's id.
fn resolve(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [id] => Ok(Map::from_iter([("id".to_owned(), Value::from(*id))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Sends the act kept under the id again, and gives its receipt.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = sent_again(tree.world(), &args).and_then(|receipt| {
        serde_json::to_value(&receipt).map_err(|_| Stopped::Fault(Error::Json))
    });
    ran(PATH, args, came, Vec::new())
}

/// Sends again the act that the session at the world's key keeps under the id `args` give.
fn sent_again(world: &World, args: &Map<String, Value>) -> Result<wire::Receipt, Stopped> {
    let id = args.get("id").and_then(Value::as_str).unwrap_or_default();
    let Through {
        sessions,
        key,
        session,
    } = through_at(world, args.get("key").and_then(Value::as_str))?;
    let kept =
        (session.unsure.iter().find(|kept| kept.id == id).cloned()).ok_or_else(
            || match Text::new(&crate::bound::cut(id)) {
                Ok(id) => Stopped::Refused(Box::new(Refusal::unknown_name(&id))),
                Err(fault) => Stopped::from(fault),
            },
        )?;
    let token = token(&sessions, &session)?;
    let came = send(world, &token, &Sent::Again(kept.clone()));
    settled(world, &sessions, &key, &kept, came)
}
