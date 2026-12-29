// SPDX-License-Identifier: Apache-2.0
//! The leaf `rule`: the space's owner declares a role, as a fleet's setup does before its first
//! session starts, so that every session's start takes a seat of it. It is made as `owner`, called
//! as the space's owner, `--owner` (`owner`, as `munus serve` names it by default), at the server
//! whose `--port` and `--data` it names, or at a served munus by its URL with the profile's
//! credential, whose principal must be the space's owner, as `register` finds one. No fix has an
//! agent make one: it says to tell the person who runs munus.
//!
//! The act's retry is kept before its first attempt, as every act's is ([`super::super::act`]): in
//! a file of the owner's own, at its principal among the owners' files of the state directory,
//! apart from every agent's session, so that none sits where it is kept; the file lives only while
//! the act is unsure. A lost answer names `munus again <id> --owner <owner>` as what follows, and
//! the same line run again sends that retry again. `redrive` made as the owner shares both: how the
//! act is made and kept ([`as_owner`]), and that line ([`answered_as_owner`]).

use std::num::NonZeroU32;
use std::path::Path as FilePath;

use serde_json::{Map, Value, json};
use wire::{Act, ActName, Effect, Leaf, MadeAs, NextAction, Path, Reason, Receipt, Refusal, Text};

use super::super::act::{keep, kept_first};
use super::super::file::{Sessions, state_directory};
use super::super::kept::says;
use super::super::key::key;
use super::super::register::{Reached, option};
use super::super::{Stopped, receipted};
use super::owning;
use crate::bound::ARGUMENT;
use crate::serve::OWNER;
use crate::{Command, Error, Ran, Tree, World, act_id, shell};

/// The leaf's path.
pub(crate) const PATH: &str = "rule";

/// The seat the owner's file names: no seat, the owner's own.
const OWNED: &str = "owner";

/// The leaf's template.
const TEMPLATE: &str = "munus rule <role> [--data <data>] [--server <server>] [--eligible <eligible>]… [--lease <lease>] [--match <match>] [--scope <scope>] [--owner <owner>] [--port <port>] [--space <space>]";

/// The reasons that only a running server relays, a lost answer or a profile's credential gives,
/// which no line that `cli::run` runs in the census's one world, which holds a credential, can
/// provoke: the plane's refusals of the rule, a server's of a role its settings declare, a
/// development server's of a call that names another host than `127.0.0.1` or `localhost`, the
/// transport's, an answer lost, a credential none names, the command could not get or the server
/// did not take, a server the client cannot trust with the token, and an owner's file kept for a
/// server whose host is not plain.
const UNPROVOKED: [Reason; 14] = [
    Reason::NotHolder,
    Reason::BuiltIn,
    Reason::Chartered,
    Reason::IdConflict,
    Reason::ForeignHost,
    Reason::Unauthenticated,
    Reason::UnknownSpace,
    Reason::NotBuilt,
    Reason::Unsure,
    Reason::NoCredential,
    Reason::CredentialUnusable,
    Reason::CredentialRefused,
    Reason::ServerUntrusted,
    Reason::ServerNotPlain,
];

/// The longest it runs, in seconds, as an act's leaf does.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

impl Sessions {
    /// Returns the owners' files of `state`, `state/owners/sessions`, made as [`Sessions::at`]
    /// makes its own: each the file of a space's owner whose act's answer was lost, at the owner's
    /// principal, apart from every agent's session, so that none sits where it is kept.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when it cannot be made.
    pub fn owners(state: &FilePath) -> Result<Self, Error> {
        Self::at(&state.join("owners"))
    }
}

/// Returns the leaf `rule`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Declares a role, as the space's owner, at a development server, by its `--port` and `--data`, or at a served munus: a fleet's setup, before its sessions start.",
        )?,
        Text::new(TEMPLATE)?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.declare(serde_json::from_value(parameters())?)?;
    leaf.result = serde_json::from_str(wire::RECEIPT_SCHEMA)?;
    for example in [
        "munus rule agent --data data --eligible any --scope key",
        "munus rule review --data data --eligible any --lease none --match prefix --scope key",
        "munus rule agent --data data --owner owner --port 7117 --space dev",
        "munus rule agent --server http://127.0.0.1:7117 --eligible any --scope key",
        "munus rule runner --data data --eligible runner-1 --lease none --match prefix --scope key",
        "munus rule review --data data --eligible ana --eligible bo --scope key",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::TokenUnreadable, "munus rule agent --data nowhere"),
        (Reason::NotRunning, "munus rule agent --data data --port 1"),
        (
            Reason::UnknownOption,
            "munus rule agent --data data --region all",
        ),
        (Reason::NoServer, "munus rule agent"),
        (
            Reason::InvalidValue,
            "munus rule agent --data data --lease 90",
        ),
        (Reason::InvalidUsage, "munus rule agent desk --data data"),
    ];
    Command::listing_unprovoked(leaf, resolve, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of the leaf's options: the role and `--data` required, each other with its
/// default where it has one.
fn parameters() -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "role": {
                "description": "The role it declares.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            },
            "eligible": {
                "description": "Who may take the role's seats: `any`, given alone, every principal; or a principal, the option given once for each, so that those alone may take them, as a runtime that is only rung is named by its own. `any` beside a principal is refused. Not stated in a role's first `rule`, the role admits its declarer alone, and others where offered a seat, where `--scope key` is stated, and every principal where it is not; not stated in a later `rule`, what the role admits is kept; stated there, it replaces what the role admitted and ends no hold, so a principal it leaves out keeps the holds it has until they end.",
                "type": "array",
                "items": {
                    "type": "string",
                    "minLength": 1,
                    "maxLength": ARGUMENT
                }
            },
            "lease": {
                "description": "The silence after which a hold of the role lapses: `none`, so that it never lapses by silence and ends only by its release, as a runtime that is only rung registers. Not stated, the role has none either.",
                "type": "string",
                "enum": ["none"]
            },
            "match": {
                "description": "How a take's seat covers the role's seats: `exact`, that seat alone; or `prefix`, that seat and every seat under its key by whole segments, so that one registration of `<role>/<key>` covers every `<role>/<key>/...`. Not stated in a role's first `rule`, `exact`; in a later one, what the role has is kept.",
                "type": "string",
                "enum": ["exact", "prefix"]
            },
            "scope": {
                "description": "How the role's seats are named: `key`, one for each key, as a session's start takes `<role>/<key>`. Not stated in a role's first `rule`, the role has no scope: a message sent to `<role>/<key>` is accepted and waits there, but no session can register there, `munus register` being refused `not_eligible`, until a later `rule` states `key`; in a later one, what the role has is kept.",
                "type": "string",
                "enum": ["key"]
            }
        },
        "required": ["role"],
        "additionalProperties": false
    });
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.extend(owning());
        if let Some(owner) = properties.get_mut("owner").and_then(Value::as_object_mut) {
            owner.insert("default".to_owned(), Value::from(OWNER));
        }
    }
    schema
}

/// Reads exactly one word after the path, as the role.
fn resolve(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [role] => Ok(Map::from_iter([("role".to_owned(), Value::from(*role))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Declares the role `args` name, and gives the act's receipt, as [`answered_as_owner`] answers it.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let owner = option(&args, "owner", OWNER).to_owned();
    let came = ruled(tree.world(), &args);
    answered_as_owner(PATH, args, came, &owner)
}

/// Returns what the leaf at `path` ran to with `args` where it made an act as the space's owner
/// `owner`: the act's receipt, or its refusal; where its answer was lost, followed by `munus again
/// <id> --owner <owner>` ([`again_as_owner`]), which sends it again from the owner's own file.
pub(in crate::session) fn answered_as_owner(
    path: &str,
    args: Map<String, Value>,
    came: Result<Receipt, Stopped>,
    owner: &str,
) -> Ran {
    let lost = match &came {
        Err(Stopped::Refused(refusal))
            if refusal.reason() == &wire::Open::Known(Reason::Unsure) =>
        {
            refusal
                .details()
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (refusal, id))
        }
        _ => None,
    };
    if let Some((refusal, id)) = lost {
        return Ok(crate::answer::followed(
            Some(args),
            (**refusal).clone(),
            vec![again_as_owner(id, owner)?],
        ));
    }
    receipted(path, args, came)
}

/// Returns `munus again <id> --owner <owner>`, which sends the act kept under `id` in the owner's
/// own file again: the one line that follows a lost answer of an act made as the owner, whether
/// first made by its leaf or sent again by `again --owner`. The owner's word is the caller's, so it
/// is written as the literal retry writes a word ([`shell::line`]).
///
/// # Errors
///
/// [`Error`] where the line is one no next action can be, a fault of the program.
pub(in crate::session) fn again_as_owner(id: &str, owner: &str) -> Result<NextAction, Error> {
    let words = ["again", id].map(str::to_owned).into_iter();
    Ok(NextAction::new(
        Text::new(&shell::line(words.chain(shell::option("owner", owner))))?,
        Text::new("Send the owner's act again under its id")?,
    ))
}

/// What `--eligible` takes, said where `any` is given beside a principal.
const ANY_ALONE: &str = "`any` given alone, or principals without it, the option given once for each: state `any` alone, or name principals";

/// Makes the owner's `rule` that `args` name: the role, then `eligible`, `lease`, `match` and
/// `scope`, in the order of their names, each where it is stated.
fn rule(args: &Map<String, Value>, id: Text) -> Act {
    let mut act = Act::new(id, ActName::Rule, MadeAs::Owner);
    act.declared = vec![Value::from(option(args, "role", ""))];
    for name in ["eligible", "lease", "match", "scope"] {
        match args.get(name) {
            Some(Value::Array(named)) => act.declared.push(json!([name, eligible(named)])),
            Some(Value::String(value)) => act.declared.push(json!([name, value])),
            Some(_) | None => {}
        }
    }
    act
}

/// Returns what a `rule` states as `eligible` of the words `named`: `any` where it is the one
/// word, since it admits every principal, and the list of the principals they name otherwise.
fn eligible(named: &[Value]) -> Value {
    match named {
        [word] if word == "any" => Value::from("any"),
        _ => Value::Array(named.to_vec()),
    }
}

/// Checks that `--eligible` gives `any` alone where it gives it: on the wire a list is always
/// principals, so `any` beside one names neither every principal nor a list.
///
/// # Errors
///
/// `invalid_value` of `--eligible`, whose value is `any`, where it is given beside a principal.
fn alone(args: &Map<String, Value>) -> Result<(), Stopped> {
    match args.get("eligible") {
        Some(Value::Array(named)) if named.len() > 1 && named.iter().any(|name| name == "any") => {
            let refusal = Refusal::invalid_value(
                &Text::new("--eligible")?,
                &Text::new("any")?,
                &Text::new(ANY_ALONE)?,
            );
            Err(Stopped::Refused(Box::new(refusal)))
        }
        Some(_) | None => Ok(()),
    }
}

/// Declares the role that `args` name in `world`, as the space's owner, and returns its receipt,
/// as [`as_owner`] makes an act. `any` beside a principal is refused first, before any act is
/// kept, as [`alone`] says.
fn ruled(world: &World, args: &Map<String, Value>) -> Result<Receipt, Stopped> {
    alone(args)?;
    as_owner(world, args, (PATH, TEMPLATE), |id| rule(args, id))
}

/// Makes the act that `make` makes under a new id, as the space's owner that `args` name, `--owner`
/// or [`OWNER`], at the server they reach, for the leaf at `path` of the template `usage`, and
/// returns its receipt. The act's retry is kept first in the owner's own file, among the owners'
/// files apart from every agent's session, made for this line's server, space and owner, whatever
/// another act kept there names; the same line run again sends that retry again.
///
/// # Errors
///
/// The refusals and faults of [`key`], [`Reached::by`] and [`kept_first`].
pub(in crate::session) fn as_owner(
    world: &World,
    args: &Map<String, Value>,
    (path, usage): (&str, &str),
    make: impl FnOnce(Text) -> Act,
) -> Result<Receipt, Stopped> {
    let owner = option(args, "owner", OWNER);
    let key = key(world, Some(owner))?;
    let reached = Reached::by(world, args, usage)?;
    let file = reached.file(world, (owner, owner, OWNED), None, String::new());
    let owners = Sessions::owners(&state_directory(world).ok_or(Error::Session)?)?;
    let (receipt, _) = kept_first(
        world,
        (&owners, &key, &reached.credential),
        says(path, args),
        |found| Ok(found.unwrap_or_else(|| file.clone())),
        |says| {
            let act = make(act_id(world.random())?);
            let kept = keep(&file, says, &act, None)?;
            Ok((act, kept))
        },
    )?;
    Ok(receipt)
}
