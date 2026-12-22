// SPDX-License-Identifier: Apache-2.0
//! The leaf `register`: a session's start at its key. It reaches a development server by its
//! `--data`, whose token it reads from that data directory, and takes the seat `<role>/<key>` in
//! its own name as the principal `<key>`; or a served munus by its URL, `--server`, else
//! `MUNUS_SERVER`, else the profile's `server`, with the profile's credential, which names the
//! principal it takes the seat as. It takes it under a new act's id, which starts the registration anew and fences any earlier one at
//! the key (`spec:276`), or, with `--incarnation`, joins the live one as a replica does; and writes
//! the session's file: a new turn nonce, no turn named or open,
//! whether its first pull shows what the registration holds, as a start anew's does and a
//! replica's does not, and the acts an earlier session at the key left unsure, kept for the next start to settle. A
//! second start at the same key so repoints the seat to itself. The take's retry is kept before
//! its first attempt, as every act's is ([`super::act`]). Beside it, `front`, which takes a seat as
//! it does for a runtime that fronts an agent of another protocol.

pub mod front;
mod stranded;

use std::num::NonZeroU32;
use std::path::{Path as FilePath, PathBuf};

use client::Client;
use serde_json::{Map, Value, json};
use wire::{Act, ActName, AgentSeat, Effect, Leaf, MadeAs, Path, Reason, Refusal, Text};

use super::act::{self, Credential, credential, keep, kept_first};
use super::file::{Reach, Session, Sessions, state_directory};
use super::kept::says;
use super::key::{KEY_LONGEST, Origin, key, worktree};
use super::{Stopped, ran};
use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::{nonce, options_alone};
use crate::profile::{self, Profile};
use crate::serve::{FILE, PORT, SPACE, Token};
use crate::{Command, Error, Ran, Tree, World, act_id};

/// The leaf's path.
const PATH: &str = "register";

/// The role whose seat a session takes where the line names none.
pub(crate) const ROLE: &str = "agent";

/// The leaf's template.
const TEMPLATE: &str = "munus register [--data <data>] [--server <server>] [--key <key>] [--role <role>] [--incarnation <incarnation>] [--port <port>] [--space <space>]";

/// The reasons that only a running server relays, a lost answer gives, a worktree's name or a
/// profile's credential gives, which no line that `cli::run` runs in the census's one world, which
/// holds a credential, can provoke: the plane's refusals of the take, an answer lost, a key at
/// which no session can be kept, a credential none names, the command could not get or the server
/// did not take, and a server the client cannot trust with the token.
pub(crate) const UNPROVOKED: [Reason; 13] = [
    Reason::NotHolder,
    Reason::BuiltIn,
    Reason::NotEligible,
    Reason::Undeclared,
    Reason::Superseded,
    Reason::Unauthenticated,
    Reason::Unsure,
    Reason::KeyUnusable,
    Reason::NoCredential,
    Reason::CredentialUnusable,
    Reason::CredentialRefused,
    Reason::ServerUntrusted,
    Reason::ServerNotPlain,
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
            "Starts a session: takes the seat `<role>/<key>` at the server whose `--data` it names, or at a served munus by its URL.",
        )?,
        Text::new(TEMPLATE)?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(parameters())?;
    leaf.result = serde_json::from_value(result())?;
    for example in [
        "munus register --data data",
        "munus register --data data --key bo --role agent --port 7117 --space dev",
        "munus register --data data --key cases --role review --incarnation 1",
        "munus register --server http://127.0.0.1:7117 --key bo",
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
        (Reason::NoServer, "munus register"),
        (
            Reason::InvalidValue,
            "munus register --data data --port 65536",
        ),
        (
            Reason::InvalidUsage,
            "munus register --data data --server http://127.0.0.1:1",
        ),
    ];
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &UNPROVOKED)
}

/// Returns the schema of the leaf's options, each with its default where it has one.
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
        "additionalProperties": false
    });
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.extend(reaching());
    }
    schema
}

/// Returns the schemas of the options by which a leaf reaches a running server as a start does:
/// `--data`, a development server's data directory, whose token each call reads, with `--port`;
/// or `--server`, a served munus's URL; and `--space`, with its default.
pub(crate) fn reaching() -> Map<String, Value> {
    let options = json!({
        "data": {
            "description": "The data directory of a development server, a `munus serve` on this machine, whose token each call reads; never the token itself. Not with `--server`.",
            "type": "string",
            "minLength": 1,
            "maxLength": DIRECTORY
        },
        "server": {
            "description": "The URL of a served munus, `https://<host>[:<port>]`, or `http://<host>[:<port>]` on this machine or a private network, whose credential the profile names: by default `MUNUS_SERVER`, else the profile's `server`. Not with `--data` or `--port`.",
            "type": "string",
            "minLength": 1,
            "maxLength": ARGUMENT
        },
        "port": {
            "description": "A development server's port on `127.0.0.1`, with `--data`.",
            "type": "integer",
            "minimum": 1,
            "maximum": u16::MAX,
            "default": PORT
        },
        "space": {
            "description": "The space the server serves: by default `MUNUS_SPACE`, else the profile's `space`, else `dev`.",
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
                    "principal": {
                        "description": "The principal it states, its key, at a development server; none at a served munus, whose credential names it.",
                        "type": "string"
                    },
                    "hold": { "type": "string" },
                    "incarnation": {
                        "description": "The incarnation of the hold the session acts under, which a replica presents to join it; none where the server says none.",
                        "type": "string"
                    },
                    "server": { "type": "string" },
                    "space": { "type": "string" },
                    "given_up": {
                        "description": "Where the session kept at the key could not be called, as an earlier release kept it for a server whose host is not plain: each act it kept for that server, given up without being sent, by its id and the line it was. Read what became of each on the plane.",
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "id": { "type": "string" },
                                "says": { "type": "string" }
                            },
                            "required": ["id", "says"],
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["key", "seat", "hold", "server", "space"],
                "additionalProperties": false
            }
        },
        "required": ["register"],
        "additionalProperties": false
    })
}

/// Starts the session that `args` name, and gives it as the result, the session by its key next
/// ([`super::show::at`]).
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = registered(tree.world(), &args);
    let started = (came.as_ref().ok())
        .and_then(|result| result.pointer("/register/key")?.as_str().map(str::to_owned));
    let next = started
        .map(|started| super::show::at(tree.world(), &started))
        .transpose()?;
    ran(PATH, args, came, next.into_iter().collect())
}

/// Returns the space that a start reaches: the line's `--space`, else `MUNUS_SPACE`, else the
/// profile's `space`, else the space a server serves where it is told none.
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_setting` where the profile is not understood.
fn spaced(world: &World, args: &Map<String, Value>) -> Result<String, Stopped> {
    if let Some(space) = args.get("space").and_then(Value::as_str) {
        return Ok(space.to_owned());
    }
    let profile = Profile::read(&|name| world.variable(name)).map_err(act::unread)?;
    Ok(profile
        .space()
        .map_or_else(|| SPACE.to_owned(), |(space, _)| space.clone()))
}

/// Returns the option `name` of `args` as text, or `default` where it is not given.
pub(super) fn option<'a>(args: &'a Map<String, Value>, name: &str, default: &'a str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or(default)
}

/// A running server that a leaf reaches as a start does: a development server by its line's
/// `--data` and `--port`, or a served munus by its URL; its space, the sessions of the world's
/// state directory, and what lets its calls in.
pub(super) struct Reached {
    /// The server's URL: `http://127.0.0.1:<port>` for a development server.
    pub server: String,
    /// The space it serves.
    pub space: String,
    /// A development server's data directory; none for a served munus.
    pub data: Option<PathBuf>,
    /// The sessions of the world's state directory.
    pub sessions: Sessions,
    /// What lets its calls in: a development server's token, read at this call, or the profile's
    /// credential.
    pub credential: Credential,
}

impl Reached {
    /// Returns the server `args` name in `world`: a development server by `--data`, its token read
    /// from its data directory; else a served munus by `--server`, `MUNUS_SERVER` or the profile's
    /// `server`, with the profile's credential. `usage` is the leaf's template.
    ///
    /// # Errors
    ///
    /// [`Stopped::Refused`] with `invalid_usage` where `--server` is given with `--data` or
    /// `--port`; `token_unreadable`, its path, where a development server's token is missing or
    /// unreadable to this user; `invalid_setting` where `--server` or the profile is not
    /// understood; `no_server` where none is named; and the refusals of [`act::got`].
    /// [`Error::Session`] where the state directory is none or cannot be made.
    pub(super) fn by(
        world: &World,
        args: &Map<String, Value>,
        usage: &str,
    ) -> Result<Self, Stopped> {
        let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
        let space = spaced(world, args)?;
        let named = args.get("server").and_then(Value::as_str);
        let Some(data) = args.get("data").and_then(Value::as_str) else {
            if args.contains_key("port") && named.is_some() {
                return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(
                    &Text::new(usage)?,
                ))));
            }
            return Self::served(world, named, sessions, space);
        };
        if named.is_some() {
            return Err(Stopped::Refused(Box::new(Refusal::invalid_usage(
                &Text::new(usage)?,
            ))));
        }
        let port = args
            .get("port")
            .and_then(Value::as_u64)
            .unwrap_or(u64::from(PORT));
        let data = world.resolved(FilePath::new(data));
        let Some(token) = Token::read_kept(&data, sessions.owner()?) else {
            let path = Text::new(&crate::bound::cut(&data.join(FILE).to_string_lossy()))?;
            return Err(Stopped::Refused(Box::new(Refusal::token_unreadable(&path))));
        };
        Ok(Self {
            server: format!("http://127.0.0.1:{port}"),
            space,
            data: Some(data),
            sessions,
            credential: Credential::Kept(token),
        })
    }

    /// Returns the served munus that `named`, the line's `--server`, else `MUNUS_SERVER`, else
    /// the profile's `server` names, with the profile's credential.
    fn served(
        world: &World,
        named: Option<&str>,
        sessions: Sessions,
        space: String,
    ) -> Result<Self, Stopped> {
        let server = if let Some(url) = named {
            profile::served("--server", url).map_err(act::unread)?
        } else {
            let profile = Profile::read(&|name| world.variable(name)).map_err(act::unread)?;
            let (server, _) = (profile.server())
                .ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_server())))?;
            server.clone()
        };
        let credential = Credential::Got(act::got(world)?);
        Ok(Self {
            server: server.to_string(),
            space,
            data: None,
            sessions,
            credential,
        })
    }

    /// Returns a file at `key` for this server, calling as `principal` at `seat` where it is a
    /// development server, and as its credential's principal where it is served, holding no hold,
    /// no turn and no act and inheriting nothing, its turns named by `nonce`, in `worktree`, under the `MUNUS_SESSION`
    /// that `world` sets, where it sets one.
    pub(super) fn file(
        &self,
        world: &World,
        (key, principal, seat): (&str, &str, &str),
        worktree: Option<PathBuf>,
        nonce: String,
    ) -> Session {
        let reach = match &self.data {
            Some(data) => Reach::Local {
                data: data.clone(),
                principal: principal.to_owned(),
            },
            None => Reach::Served,
        };
        Session {
            key: key.to_owned(),
            server: self.server.clone(),
            space: self.space.clone(),
            reach,
            seat: seat.to_owned(),
            hold: None,
            incarnation: None,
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
            inherits: false,
            unsure: Vec::new(),
            stranded: Vec::new(),
            pulled: Vec::new(),
            owed: Vec::new(),
        }
    }
}

/// Starts the session that `args` name in `world`, and returns what the leaf prints of it. The
/// take's retry is kept in the file at the key before its first attempt, with the session it
/// begins: in the session kept there, where one is, or in a file of its own until the take lands;
/// the same line run again sends that retry again. Where the session kept there cannot be called,
/// the start replaces it once its take is answered, and names the acts it gave up as `given_up`
/// ([`stranded`]).
pub(crate) fn registered(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let key = key(world, args.get("key").and_then(Value::as_str))?;
    let role = option(args, "role", ROLE);
    let found = stranded::found(world, &key)?;
    let reached = stranded::reached(Reached::by(world, args, TEMPLATE), found.as_ref())?;
    let seat = format!("{role}/{}", key.text.as_str());
    let at = match &key.origin {
        Origin::Worktree(path) => Some(path.clone()),
        Origin::Given | Origin::Variable => worktree(world),
    };
    let name = key.text.as_str();
    let incarnation = args.get("incarnation").and_then(Value::as_u64);
    let mut start = reached.file(world, (name, name, &seat), at, nonce(world.random())?);
    start.inherits = incarnation.is_none();
    let Reached {
        sessions,
        credential,
        ..
    } = reached;
    let take = || -> Result<Act, Stopped> {
        let mut act = Act::new(
            act_id(world.random())?,
            ActName::Take,
            MadeAs::Seat(Text::new(&seat)?),
        );
        act.declared = vec![json!(seat)];
        if let Some(incarnation) = incarnation {
            act.declared
                .push(json!(["incarnation", incarnation.to_string()]));
        }
        Ok(act)
    };
    let (receipt, begun, given_up) = if let Some(found) = found {
        let act = (take()?, says(PATH, args));
        stranded::begun(world, (&sessions, &credential), found, start, act)?
    } else {
        let (receipt, kept) = kept_first(
            world,
            (&sessions, &key, &credential),
            says(PATH, args),
            |found| Ok(found.unwrap_or_else(|| start.clone())),
            |says| {
                let act = take()?;
                let kept = keep(&start, says, &act, Some(start.value()))?;
                Ok((act, kept))
            },
        )?;
        let begun = (kept.start.as_ref())
            .and_then(Session::read)
            .unwrap_or(start);
        (receipt, begun, Vec::new())
    };
    let hold = receipt.opened.first().ok_or(Error::Plane)?.fact.as_str();
    let principal = begun
        .principal()
        .map(|principal| ("principal", json!(principal)));
    let shown: Map<String, Value> = [("key", json!(begun.key)), ("seat", json!(begun.seat))]
        .into_iter()
        .chain(principal)
        .chain([("hold", json!(hold))])
        .chain((receipt.incarnation.as_ref()).map(|at| ("incarnation", json!(at))))
        .chain([
            ("server", json!(begun.server)),
            ("space", json!(begun.space)),
        ])
        .chain(Some(("given_up", json!(given_up))).filter(|_| !given_up.is_empty()))
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    Ok(json!({ "register": shown }))
}

/// Returns the incarnation that the session kept at `key` in `world` holds `hold` at, as its
/// start was answered; none where it keeps none, or holds another hold.
pub(crate) fn incarnation(world: &World, key: &str, hold: &str) -> Option<u64> {
    let sessions = Sessions::at(&state_directory(world)?).ok()?;
    let session = sessions.read(key).ok()??;
    (session.hold.as_deref() == Some(hold)).then_some(session.incarnation)?
}

/// Returns a client of the server the session at `key` registered at, seated at its seat, with its
/// space: its credential read or got at this call, never kept.
///
/// # Errors
///
/// [`Stopped::Refused`] with `no_session` where none is kept at `key`, and the refusals of a
/// credential; `server_not_plain` where the session's server, or one an act it keeps was sent to,
/// has a host that is not plain; [`Error::Session`] where the state directory is none.
pub(crate) fn seated(world: &World, key: &str) -> Result<(Client, Text), Stopped> {
    let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
    let session = (sessions.called(key)?).ok_or_else(|| match Text::new(key) {
        Ok(key) => Stopped::Refused(Box::new(Refusal::no_session(&key))),
        Err(fault) => Stopped::from(fault),
    })?;
    let given = credential(world, &sessions, &session)?;
    let server: client::Server = session.server.parse().map_err(|_| Error::Session)?;
    let made = match (&session.reach, session.principal()) {
        (Reach::Local { .. }, Some(principal)) => {
            Client::new(server, given.as_str(), &Text::new(principal)?)
        }
        (Reach::Local { .. } | Reach::Served, _) => Client::issued(server, given.as_str()),
    };
    let client = made.map_err(|_| Error::Session)?;
    let seat = AgentSeat::new(Text::new(&session.seat)?);
    Ok((client.seated(seat), Text::new(&session.space)?))
}
