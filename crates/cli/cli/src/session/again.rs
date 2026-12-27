// SPDX-License-Identifier: Apache-2.0
//! The leaf `again`: sends the act whose answer was lost, kept in the session's file under its
//! id, again, through its literal retry, its digest the same, and the start it is made under its
//! session's latest where that session started anew since: the server answers it as it was recorded,
//! or, where it never landed, decides it now. It prints the act's receipt, and offers what follows
//! it, as the act's leaf would have, an apply whose plan's pass failed answered as its leaf answers
//! it; and a start that lands begins its session.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Path, Reason, Refusal, Text};

use super::act::{Sent, Through, credential, picked_up, send, settled, through};
use super::acts::redrive;
use super::acts::{RELAYED, WORLDLY, apply, waits};
use super::file::{AsSeat, Session, Sessions, state_directory};
use super::kept::Kept;
use super::key::{KEY_LONGEST, Key, key};
use super::{Stopped, late, receipted_then};
use crate::bound::ARGUMENT;
use crate::{Command, Error, Ran, Tree, World};

/// The leaf's path.
pub(crate) const PATH: &str = "again";

/// The id the census's world keeps a retry under, whose act lands when it is sent again.
pub(crate) const KEPT: &str = "0123456789abcdef0123456789abcdef";

/// The reasons only a running server relays about the act sent again, beside [`RELAYED`]: those
/// of every act's leaf, a redrive's among them, and of a start's take.
const RELAYED_TOO: [Reason; 16] = [
    Reason::PlanDigest,
    Reason::PlanEnded,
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
    Reason::NoSuchFact,
    Reason::NoPower,
    Reason::NotSetAside,
    Reason::Malformed,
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
        Text::new("Sends an act whose answer was lost again, under its id and its digest.")?,
        Text::new("munus again <id> [--owner <owner>]")?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.declare(serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "id": {
                "description": "The id of the act, as `unsure` gives it and `munus session` lists it.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            },
            "owner": {
                "description": format!("The space's owner whose act it is, kept in the owner's own file while its answer is lost, as `munus rule`'s `unsure` names it, at most {KEY_LONGEST} characters; with none, the act is the session's at its key."),
                "type": "string",
                "minLength": 1,
                "maxLength": KEY_LONGEST
            }
        },
        "required": ["id"],
        "additionalProperties": false
    }))?)?;
    leaf.result = serde_json::from_str(wire::RECEIPT_SCHEMA)?;
    leaf.examples
        .push(Text::new(&format!("munus again {KEPT}"))?);
    let refusing = [
        (
            Reason::NothingToSendAgain,
            "munus again ffffffffffffffffffffffffffffffff",
        ),
        (
            Reason::NothingToSendAgain,
            "munus again ffffffffffffffffffffffffffffffff --owner owner",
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
    Command::listing_unprovoked(leaf, id_word, run, &refusing, &unprovoked)
}

/// Reads the one word after the path as its `id`: the act's, here, and what `wait` waits on.
pub(super) fn id_word(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [id] => Ok(Map::from_iter([("id".to_owned(), Value::from(*id))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Sends the act kept under the id again, and gives its receipt, with what the act's leaf offers:
/// the read of its task where it came too late, and, for a send or an apply, what it offers by what
/// its receipt names; or, for an apply whose plan's pass failed, the refusal its leaf answers.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let (came, says, made) = match sent_again(tree.world(), &args) {
        Ok((receipt, kept, made)) => (Ok(receipt), kept.says, made),
        Err(stopped) => (Err(stopped), String::new(), AsSeat::Another),
    };
    if let Ok(receipt) = &came
        && let Some((refusal, next)) = apply::ended(receipt)?
    {
        return Ok(crate::answer::followed(Some(args), refusal, next));
    }
    let task = task(&says);
    let redriven = redriven(&says).then_some(task.as_deref()).flatten();
    receipted_then(PATH, args, came, |receipt| {
        let mut next: Vec<_> = late(receipt, task.as_deref())?.into_iter().collect();
        next.extend(waits::again(receipt, &says, made)?);
        next.extend(redrive::after(redriven)?);
        Ok(next)
    })
}

/// Returns the task that a kept act says it is on, where it says one.
fn task(says: &str) -> Option<String> {
    let says: Value = serde_json::from_str(says).ok()?;
    Some(says.get("args")?.get("task")?.as_str()?.to_owned())
}

/// Returns whether a kept act is a redrive made from a session, whose leaf offers the read of its
/// task once its receipt answers it; a redrive made as the owner offers nothing.
fn redriven(says: &str) -> bool {
    let says: Value = serde_json::from_str(says).unwrap_or_default();
    says.get("leaf").and_then(Value::as_str) == Some(redrive::PATH)
        && (says.get("args")).is_some_and(|args| args.get("owner").is_none())
}

/// Sends again the act kept under the id `args` give: in the file of the space's owner that
/// `--owner` names, where it names one, else in the session at the world's key; with what was kept,
/// and whose seat it was made as ([`Session::made`]).
fn sent_again(
    world: &World,
    args: &Map<String, Value>,
) -> Result<(wire::Receipt, Kept, AsSeat), Stopped> {
    let id = args.get("id").and_then(Value::as_str).unwrap_or_default();
    let (sessions, key, session) = if let Some(owner) = args.get("owner").and_then(Value::as_str) {
        owned(world, owner)?
    } else {
        let Through {
            sessions,
            key,
            session,
        } = through(world)?;
        (sessions, key, Some(session))
    };
    let none = || match Text::new(&crate::bound::cut(id)) {
        Ok(id) => Stopped::Refused(Box::new(Refusal::nothing_to_send_again(&id))),
        Err(fault) => Stopped::from(fault),
    };
    let session = session
        .filter(|session| session.unsure.iter().any(|kept| kept.id == id))
        .ok_or_else(none)?;
    let credential = credential(world, &sessions, &session)?;
    let kept = picked_up(world, (&sessions, &key), id)?.ok_or_else(none)?;
    let came = send(world, &credential, &Sent::Again(kept.clone()));
    let receipt = settled(world, &sessions, &key, &kept, came)?;
    let made = session.made(&kept);
    Ok((receipt, kept, made))
}

/// Returns the owners' files of `world`'s state directory, the key `owner`, and the owner's file
/// kept there, where one is.
fn owned(world: &World, owner: &str) -> Result<(Sessions, Key, Option<Session>), Stopped> {
    let key = key(world, Some(owner))?;
    let owners = Sessions::owners(&state_directory(world).ok_or(Error::Session)?)?;
    let session = owners.called(key.text.as_str())?;
    Ok((owners, key, session))
}
