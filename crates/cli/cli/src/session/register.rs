// SPDX-License-Identifier: Apache-2.0
//! The leaf `register`: a session's start at its key. It reads the server's token
//! from its data directory, takes the seat `<role>/<key>` in its own name as the principal
//! `<key>` under a new act's id, which starts the registration anew and fences any earlier one at
//! the key (`spec:276`), or, with `--incarnation`, joins the live one as a replica does; and writes
//! the session's file: a new turn nonce, no turn named or open,
//! and the acts an earlier session at the key left unsure, kept for the next start to settle. A
//! second start at the same key so repoints the seat to itself. The take's retry is kept before
//! its first attempt, as every act's is ([`super::act`]).

use std::num::NonZeroU32;
use std::path::{Path as FilePath, PathBuf};

use serde_json::{Map, Value, json};
use wire::{Act, ActName, Effect, Leaf, MadeAs, NextAction, Path, Reason, Refusal, Text};

use super::act::{keep, kept_first};
use super::file::{Session, Sessions, state_directory};
use super::kept::says;
use super::key::{KEY_LONGEST, Origin, key, worktree};
use super::{Stopped, ran};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::{nonce, options_alone};
use crate::serve::{FILE, PORT, SPACE, Token};
use crate::{Command, Error, Ran, Tree, World, act_id};

/// The leaf's path.
const PATH: &str = "register";

/// The role whose seat a session takes where the line names none.
const ROLE: &str = "agent";

/// The reasons that only a running server relays, a lost answer gives, or a worktree's name
/// gives, which no line that `cli::run` runs in the census's one world can provoke: the plane's
/// refusals of the take, an answer lost, and a key at which no session can be kept.
const UNPROVOKED: [Reason; 8] = [
    Reason::NotHolder,
    Reason::BuiltIn,
    Reason::NotEligible,
    Reason::Undeclared,
    Reason::Superseded,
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
            "munus register --data <data> [--key <key>] [--role <role>] [--incarnation <incarnation>] [--port <port>] [--space <space>]",
        )?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(result())?;
    for example in [
        "munus register --data data",
        "munus register --data data --key bo --role agent --port 7117 --space dev",
        "munus register --data data --key deals --role prebind --incarnation 1",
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
    let mut schema = json!({
        "type": "object",
        "properties": {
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
            "incarnation": {
                "description": "The live incarnation of the registration at the seat, which a replica presents to join it, sharing its door; not given, the take starts the registration anew, which fences every runtime of the one it replaces. A replica reads it from the registration with `munus read hold <hold>`.",
                "type": "integer",
                "minimum": 1,
                "maximum": u64::MAX
            }
        },
        "required": ["data"],
        "additionalProperties": false
    });
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.extend(reaching());
    }
    schema
}

/// Returns the schemas of the options by which a leaf reaches a running server as a start does:
/// `--data`, its data directory, whose token each call reads, and `--port` and `--space`, each
/// with its default.
pub(super) fn reaching() -> Map<String, Value> {
    let options = json!({
        "data": {
            "description": "The data directory of the `munus serve` it calls, whose token each call reads; never the token itself.",
            "type": "string",
            "minLength": 1,
            "maxLength": DIRECTORY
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
            "default": SPACE
        }
    });
    options.as_object().cloned().unwrap_or_default()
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
pub(super) fn option<'a>(args: &'a Map<String, Value>, name: &str, default: &'a str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or(default)
}

/// A running server that a leaf reaches by its line's `--data`, `--port` and `--space`, as a start
/// does: its URL, its space, its data directory, the sessions of the world's state directory, and
/// the token, read at this call.
pub(super) struct Reached {
    /// The server's URL, `http://127.0.0.1:<port>`.
    pub server: String,
    /// The space it serves.
    pub space: String,
    /// Its data directory.
    pub data: PathBuf,
    /// The sessions of the world's state directory.
    pub sessions: Sessions,
    /// Its token.
    pub token: Token,
}

impl Reached {
    /// Returns the server `args` name in `world`, its token read from its data directory.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `token_unreadable`, its path, where the token is missing or
    /// unreadable to this user; [`Error::Session`] where the state directory is none or cannot
    /// be made.
    pub(super) fn by(world: &World, args: &Map<String, Value>) -> Result<Self, Stopped> {
        let port = args
            .get("port")
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(PORT));
        let data = world.resolved(FilePath::new(option(args, "data", "")));
        let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
        let Some(token) = Token::read_kept(&data, sessions.owner()?) else {
            let path = Text::new(&crate::bound::cut(&data.join(FILE).to_string_lossy()))?;
            return Err(Stopped::Refused(Box::new(Refusal::token_unreadable(&path))));
        };
        Ok(Self {
            server: format!("http://127.0.0.1:{port}"),
            space: option(args, "space", SPACE).to_owned(),
            data,
            sessions,
            token,
        })
    }

    /// Returns a file at `key` for this server, calling as `principal` at `seat`, holding no hold,
    /// no turn and no act, its turns named by `nonce`, in `worktree`, under the `MUNUS_SESSION`
    /// that `world` sets, where it sets one.
    pub(super) fn file(
        &self,
        world: &World,
        (key, principal, seat): (&str, &str, &str),
        worktree: Option<PathBuf>,
        nonce: String,
    ) -> Session {
        Session {
            key: key.to_owned(),
            server: self.server.clone(),
            space: self.space.clone(),
            data: self.data.clone(),
            principal: principal.to_owned(),
            seat: seat.to_owned(),
            hold: None,
            worktree,
            session: (world.variable(super::key::SESSION))
                .filter(|set| !set.is_empty())
                .map(|set| set.to_string_lossy().into_owned()),
            nonce,
            count: 0,
            open: None,
            named: Vec::new(),
            shown: Vec::new(),
            taken: Vec::new(),
            unsure: Vec::new(),
            pulled: Vec::new(),
            owed: Vec::new(),
        }
    }
}

/// Starts the session that `args` name in `world`, and returns what the leaf prints of it. The
/// take's retry is kept in the file at the key before its first attempt, with the session it
/// begins: in the session kept there, where one is, or in a file of its own until the take lands;
/// the same line run again sends that retry again.
fn registered(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let key = key(world, args.get("key").and_then(Value::as_str))?;
    let role = option(args, "role", ROLE);
    let reached = Reached::by(world, args)?;
    let seat = format!("{role}/{}", key.text.as_str());
    let at = match &key.origin {
        Origin::Worktree(path) => Some(path.clone()),
        Origin::Given | Origin::Variable => worktree(world),
    };
    let name = key.text.as_str();
    let start = reached.file(world, (name, name, &seat), at, nonce(world.random())?);
    let Reached {
        sessions, token, ..
    } = reached;
    let (receipt, kept) = kept_first(
        world,
        (&sessions, &key, &token),
        says(PATH, args),
        |found| Ok(found.unwrap_or_else(|| start.clone())),
        |says| {
            let mut act = Act::new(
                act_id(world.random())?,
                ActName::Take,
                MadeAs::Seat(Text::new(&seat)?),
            );
            act.declared = vec![json!(seat)];
            if let Some(incarnation) = args.get("incarnation").and_then(Value::as_u64) {
                act.declared
                    .push(json!(["incarnation", incarnation.to_string()]));
            }
            let kept = keep(&start, says, &act, Some(start.value()))?;
            Ok((act, kept))
        },
    )?;
    let begun = (kept.start.as_ref())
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
