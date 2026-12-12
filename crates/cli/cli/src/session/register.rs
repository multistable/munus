// SPDX-License-Identifier: Apache-2.0
//! The leaf `register`: a session's start at its key. It reads the server's token
//! from its data directory, takes the seat `<role>/<key>` in its own name as the principal
//! `<key>` under a new act's id, which starts the registration anew and fences any earlier one at
//! the key (`spec:276`), and writes the session's file: a new turn nonce, no turn named or open,
//! and the acts an earlier session at the key left unsure, kept for the next start to settle. A
//! second start at the same key so repoints the seat to itself. The take's retry is kept before
//! its first attempt, as every act's is ([`super::act`]).

use std::num::NonZeroU32;
use std::path::Path as FilePath;

use serde_json::{Map, Value, json};
use wire::{Act, ActName, Effect, Leaf, MadeAs, NextAction, Path, Reason, Refusal, Text};

use super::act::{Sent, keep, send, settled};
use super::file::{Change, Session, Sessions, state_directory};
use super::kept::says;
use super::key::{KEY_LONGEST, Origin, key, worktree};
use super::{Stopped, ran};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::{nonce, options_alone};
use crate::serve::{FILE, PORT, Token};
use crate::{Command, Error, Ran, Tree, World, act_id};

/// The leaf's path.
const PATH: &str = "register";

/// The role whose seat a session takes where the line names none.
const ROLE: &str = "agent";

/// The reasons that only a running server relays, a lost answer gives, or a worktree's name
/// gives, which no line that `cli::run` runs in the census's one world can provoke: the plane's
/// refusals of the take, an answer lost, and a key at which no session can be kept.
const UNPROVOKED: [Reason; 5] = [
    Reason::NotHolder,
    Reason::BuiltIn,
    Reason::Unauthenticated,
    Reason::Unsure,
    Reason::KeyUnusable,
];

/// The longest a start's take takes, in seconds: the client's deadline and its answer's.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `register`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Starts a session: takes the seat `<role>/<key>` at the server whose `--data` it names.",
        )?,
        Text::new(
            "munus register --data <data> [--key <key>] [--role <role>] [--port <port>] [--space <space>]",
        )?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(result())?;
    for example in [
        "munus register --data data",
        "munus register --data data --key bo --role agent --port 7117 --space dev",
    ] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::TokenUnreadable, "munus register --data nowhere"),
        (Reason::NotRunning, "munus register --data data --port 1"),
        (
            Reason::UnknownOption,
            "munus register --data data --host 0.0.0.0",
        ),
        (Reason::MissingOption, "munus register"),
        (
            Reason::InvalidValue,
            "munus register --data data --port 65536",
        ),
        (Reason::InvalidUsage, "munus register --data data seat"),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of the leaf's options: `--data` required, each other with its default.
fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "data": {
                "description": "The data directory of the `munus serve` the session calls, whose token each call reads; never the token itself.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "key": {
                "description": format!("The key the session is kept at, and its seat's key, at most {KEY_LONGEST} characters: by default `MUNUS_KEY`, else the worktree's name."),
                "type": "string",
                "minLength": 1,
                "maxLength": KEY_LONGEST
            },
            "role": {
                "description": "The role whose seat at the key the session takes.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": ROLE
            },
            "port": {
                "description": "The server's port on `127.0.0.1`.",
                "type": "integer",
                "minimum": 1,
                "maximum": u16::MAX,
                "default": PORT
            },
            "space": {
                "description": "The space the server serves.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT,
                "default": crate::serve::SPACE
            }
        },
        "required": ["data"],
        "additionalProperties": false
    })
}

/// Returns the schema of the leaf's result: the session it started.
fn result() -> Value {
    json!({
        "type": "object",
        "properties": {
            "register": {
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "seat": { "type": "string" },
                    "principal": { "type": "string" },
                    "hold": { "type": "string" },
                    "server": { "type": "string" },
                    "space": { "type": "string" }
                },
                "required": ["key", "seat", "principal", "hold", "server", "space"],
                "additionalProperties": false
            }
        },
        "required": ["register"],
        "additionalProperties": false
    })
}

/// Starts the session that `args` name, and gives it as the result, `munus session` next.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = registered(tree.world(), &args);
    let next = vec![NextAction::new(
        Text::new("munus session")?,
        Text::new("Show the session")?,
    )];
    ran(PATH, args, came, next)
}

/// Returns the option `name` of `args` as text, or `default` where it is not given.
fn option<'a>(args: &'a Map<String, Value>, name: &str, default: &'a str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or(default)
}

/// Starts the session that `args` name in `world`, and returns what the leaf prints of it. The
/// take's retry is kept in the file at the key before its first attempt, with the session it
/// begins: in the session kept there, where one is, or in a file of its own until the take lands;
/// the same line run again sends that retry again.
fn registered(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let key = key(world, args.get("key").and_then(Value::as_str))?;
    let (role, space) = (
        option(args, "role", ROLE),
        option(args, "space", crate::serve::SPACE),
    );
    let port = args
        .get("port")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from(PORT));
    let data = world.resolved(FilePath::new(option(args, "data", "")));
    let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
    let token_path = data.join(FILE);
    let Some(token) = Token::read_kept(&data, sessions.owner()?) else {
        let path = Text::new(&crate::bound::cut(&token_path.to_string_lossy()))?;
        return Err(Stopped::Refused(Box::new(Refusal::token_unreadable(&path))));
    };
    let seat = format!("{role}/{}", key.text.as_str());
    let start = Session {
        key: key.text.as_str().to_owned(),
        server: format!("http://127.0.0.1:{port}"),
        space: space.to_owned(),
        data,
        principal: key.text.as_str().to_owned(),
        seat: seat.clone(),
        hold: None,
        worktree: match &key.origin {
            Origin::Worktree(path) => Some(path.clone()),
            Origin::Given | Origin::Variable => worktree(world),
        },
        session: (world.variable(super::key::SESSION))
            .filter(|set| !set.is_empty())
            .map(|set| set.to_string_lossy().into_owned()),
        nonce: nonce(world.random())?,
        count: 0,
        open: None,
        named: Vec::new(),
        shown: Vec::new(),
        pulled: Vec::new(),
        owed: Vec::new(),
        taken: Vec::new(),
        unsure: Vec::new(),
    };
    let says = says(PATH, args);
    let sending = sessions.change(key.text.as_str(), world.random(), |found| {
        let mut file = found.unwrap_or_else(|| start.clone());
        if let Some(kept) = file.unsure.iter().find(|kept| kept.says == says) {
            return Ok((Change::Keep, Sent::Again(kept.clone())));
        }
        let mut act = Act::new(
            act_id(world.random())?,
            ActName::Take,
            MadeAs::Seat(Text::new(&seat)?),
        );
        act.declared = vec![json!(seat)];
        let kept = keep(&start, says, &act, Some(start.value()))?;
        file.unsure.push(kept.clone());
        Ok((
            Change::Write(Box::new(file)),
            Sent::First(Box::new(act), kept),
        ))
    })?;
    let came = send(world, &token, &sending);
    let receipt = settled(world, &sessions, &key, sending.kept(), came)?;
    let begun = (sending.kept().start.as_ref())
        .and_then(Session::read)
        .unwrap_or(start);
    let hold = receipt.opened.first().ok_or(Error::Plane)?.fact.as_str();
    Ok(json!({ "register": {
        "key": begun.key,
        "seat": begun.seat,
        "principal": begun.principal,
        "hold": hold,
        "server": begun.server,
        "space": begun.space,
    }}))
}
