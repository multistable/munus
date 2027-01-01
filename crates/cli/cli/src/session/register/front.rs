// SPDX-License-Identifier: Apache-2.0
//! The leaf `front`: a runtime that attends a munus address for an agent that speaks another
//! protocol, run beside that agent. Its run checks the line, finds the agent's credential's file
//! readable where one is named, and takes the seat `<role>/<key>` as `register` does, its session kept at the key;
//! its result is the start, [`Fronting`], which carries no credential. [`crate::run`] prints it as
//! any leaf's result; the program, [`crate::main`], hands it to its [`Front`], the connector that
//! speaks to the agent, which this tree imports none of, and prints the front's log in its place:
//! `front.ready` once it has read the agent's card, `front.failed` for a task it could not carry,
//! `front.through` for an act munus took that a limit had held back, and `front.stopped` after a
//! signal. A start whose agent it cannot front prints one refusal,
//! `agent_unfit`, instead.

use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, Natural, NextAction, Path, Reason, Refusal, Text};

use crate::bound::{ARGUMENT, DIRECTORY};
use crate::command::Noting;
use crate::describe::told::described;
use crate::serve::{Logs, Why};
use crate::session::record::shared;
use crate::session::{self, Stopped, ran};
use crate::{Answered, Command, Error, Ran, Tree, World};

/// The leaf's path.
pub(crate) const PATH: &str = "front";

/// The leaf's template.
const TEMPLATE: &str = "munus front <card> --role <role> --state <state> [--agent-token <agent_token>] [--data <data>] [--server <server>] [--key <key>] [--port <port>] [--space <space>] [--allow <allow>] [--at-once <at_once>]";

/// How many of its tasks the front holds at the agent at once where the line says nothing.
pub const AT_ONCE: u16 = 4;

/// The most it may hold at once, so that a seat that takes work fast cannot flood the agent's
/// server.
const AT_ONCE_MOST: u16 = 64;

/// The longest the start's run takes, in seconds: the take of its seat, as `register`'s. What it
/// serves after `front.ready` runs until it is stopped.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What fronts a start that the leaf `front` checked: the program's connector to the agent, which
/// [`crate::main`] is given and hands every start the line asks for.
pub trait Front: Sync {
    /// Fronts `start` until `SIGINT` or `SIGTERM`, telling `log` what it does: `front.ready` once
    /// it has read the agent's card, `front.failed` for each task it could not carry,
    /// `front.through` for each act munus took that a limit had held back, and `front.stopped` last; and returns which signal stopped it. `noting` is told what the log
    /// cannot say, since it writes nothing before `front.ready`: that munus does not answer, and
    /// the start tries again.
    ///
    /// # Errors
    ///
    /// [`Error::Unfronted`] with `agent_unfit` where the agent cannot be fronted, `invalid_value`
    /// where the state file cannot be kept, or munus's own refusal where it lost its credential or
    /// its seat; any other [`Error`] for a fault of the program.
    fn front(
        &self,
        start: &Fronting,
        log: Arc<dyn Logs>,
        noting: Arc<Noting>,
    ) -> Result<Why, Error>;
}

/// How long a call of the front tries again while munus's address refuses it: half a second, for a
/// listener being started again, and no more. A one-shot command tries for ten seconds, since its
/// person has nothing else to watch; the front has its own loop, which says once that munus is out
/// of reach and tries again with a pause that grows to thirty seconds, so each call hands back soon
/// and the loop paces the rest.
const REFUSED_WITHIN: std::time::Duration = std::time::Duration::from_millis(500);

/// A start of `front`, checked: the agent's card, where its session is kept, its files and its
/// bounds. It holds no credential: munus's is got for each client it makes, the agent's read from
/// its file at each call.
#[derive(Clone, Debug)]
pub struct Fronting {
    /// The URL of the agent's card, as the operator gave it.
    pub card: String,
    /// The key the session is kept at.
    pub key: String,
    /// The seat it attends.
    pub seat: String,
    /// The registration its seat was taken under, whose card it states: what the agent's card
    /// says, read at start.
    pub hold: String,
    /// The incarnation of it that its session's file keeps, which each of its acts says it is made
    /// under: the one the start was answered with, or, where munus said none, the one kept of that
    /// hold before; none where none was kept.
    pub incarnation: Option<Natural>,
    /// The server its seat was taken at, munus's, as a note names it.
    pub server: String,
    /// The space it serves in.
    pub space: String,
    /// The file it keeps which of the agent's tasks answers which of munus's in.
    pub state: PathBuf,
    /// The file the agent's credential is read from, at each call; none where the line names
    /// none, which a card that asks for a credential refuses at start.
    pub agent_token: Option<PathBuf>,
    /// The ranges that are not public that its calls may reach, beside those the card's host
    /// resolved to at start.
    pub allow: Vec<String>,
    /// How many of its tasks it holds at the agent at once.
    pub at_once: u16,
    /// The world its session is kept in.
    world: World,
}

impl Fronting {
    /// Returns a client of munus at the session's seat, with its space: its credential read or
    /// got at this call, never kept.
    ///
    /// # Errors
    ///
    /// The refusal the session's credential or file meets: `no_session`, `token_unreadable`,
    /// `no_credential`, `credential_unusable`; `internal_error` for a fault of the program.
    ///
    /// The client ends a call half a second after its first refused connection.
    pub fn munus(&self) -> Result<(client::Client, Text), Box<Refusal>> {
        let (client, space) =
            session::seated(&self.world, &self.key).map_err(|stopped| match stopped {
                Stopped::Refused(refusal) => refusal,
                Stopped::Fault(_) => Box::new(Refusal::internal_error()),
            })?;
        Ok((client.refused_within(REFUSED_WITHIN), space))
    }
}

/// Returns the leaf `front`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    // jscpd:ignore-start: a leaf's declaration, in the form every leaf's is written
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Attends the seat `<role>/<key>` for the agent whose card is at `<card>`, beside it: each task sent there is sent on to the agent, and the agent's answer is the task's.",
        )?,
        Text::new(TEMPLATE)?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.declare(serde_json::from_value(parameters())?)?;
    leaf.result = serde_json::from_value(result())?;
    // jscpd:ignore-end
    leaf.examples.push(Text::new(
        "munus front https://agents.example/.well-known/agent-card.json --role agent --data data --key translator --state translator.state --agent-token agent.token",
    )?);
    let refusing = [
        (
            Reason::AgentUnfit,
            "munus front https://agents.example/card --role agent --data data --state s --agent-token nowhere",
        ),
        (
            Reason::TokenUnreadable,
            "munus front https://agents.example/card --role agent --data nowhere --state s --agent-token agent.token",
        ),
        (
            Reason::NotRunning,
            "munus front https://agents.example/card --role agent --data data --port 1 --state s --agent-token agent.token",
        ),
        (
            Reason::NoServer,
            "munus front https://agents.example/card --role agent --state s --agent-token agent.token",
        ),
        (
            Reason::UnknownOption,
            "munus front https://agents.example/card --role agent --data data --state s --agent-token agent.token --host 0.0.0.0",
        ),
        (
            Reason::MissingOption,
            "munus front https://agents.example/card --role agent --data data --agent-token agent.token",
        ),
        (
            Reason::InvalidValue,
            "munus front ftp://agents.example/card --role agent --data data --state s --agent-token agent.token",
        ),
        (
            Reason::InvalidUsage,
            "munus front https://agents.example/card https://agents.example/other --role agent --data data --state s --agent-token agent.token",
        ),
    ];
    // The reasons it names unprovoked are those of `register`'s take, whose seat it takes as
    // `register` does, which only a running server, a lost answer or a profile's credential gives.
    // `agent_unfit` it states a line for, its credential's file: the program alone reads the card.
    Command::listing_unprovoked(leaf, card_alone, run, &refusing, &session::UNPROVOKED_TAKE)
}

/// Reads the one word after the path as the card's URL.
fn card_alone(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    match words {
        [card] => Ok(Map::from_iter([("card".to_owned(), Value::from(*card))])),
        _ => Err(Box::new(Refusal::invalid_usage(&leaf.template))),
    }
}

/// Returns the schema of the leaf's arguments, each option's default where it has one.
fn parameters() -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "card": {
                "description": "The URL of the agent's card, `https://` or, for an agent on an address `--allow` names, `http://`: read once, at start.",
                "type": "string",
                "minLength": 8,
                "maxLength": ARGUMENT
            },
            "state": {
                "description": "The file the front keeps which of the agent's tasks answers which of munus's in, made where it is missing; it holds no credential.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "agent_token": {
                "description": "The file the agent's credential is read from, at each call; never the credential itself. Needed where the agent's card asks for a credential, and read only then.",
                "type": "string",
                "minLength": 1,
                "maxLength": DIRECTORY
            },
            "key": {
                "description": "The key the session is kept at, and its seat's key: by default `MUNUS_KEY`, else the worktree's name.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            },
            "role": {
                "description": "The role whose seat at the key the front attends.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            },
            "allow": {
                "description": "Ranges that are not public that a call to the agent may reach, beside the addresses the card's host resolves to at start, separated by commas, each in CIDR or one address; a call is in `http` only to an address of this machine or a private network among them, and to any other over `https` alone, NAT64's prefix among them; a cloud's metadata service is never reached.",
                "type": "string",
                "pattern": "^[0-9A-Fa-f:./,]+$",
                "maxLength": ARGUMENT
            },
            "at_once": {
                "description": "How many of its tasks the front holds at the agent at once; one more waits at munus until one ends.",
                "type": "integer",
                "minimum": 1,
                "maximum": AT_ONCE_MOST,
                "default": AT_ONCE
            }
        },
        "required": ["card", "role", "state"],
        "additionalProperties": false
    });
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.extend(session::reaching());
    }
    schema
}

/// Returns the schema of the leaf's result: the start, with no credential.
fn result() -> Value {
    let text = json!({ "type": "string" });
    json!({
        "type": "object",
        "properties": {
            "front": {
                "type": "object",
                "description": "The start, with no credential.",
                "properties": {
                    "card": described(text.clone(), "The URL of the agent's card, as the operator gave it."),
                    "key": shared("key"),
                    "seat": shared("seat"),
                    "hold": shared("hold"),
                    "server": shared("server"),
                    "space": shared("space"),
                    "state": described(text.clone(), "The file it keeps which of the agent's tasks answers which of munus's in."),
                    "agent_token": described(text.clone(), "The file the agent's credential is read from, at each call; none where the line names none, which a card that asks for a credential refuses at start."),
                    "allow": described(json!({ "type": "array", "items": text }), "The ranges that are not public that its calls may reach, beside those the card's host resolved to at start."),
                    "at_once": described(json!({ "type": "integer" }), "How many of its tasks it holds at the agent at once.")
                },
                "required": ["card", "key", "seat", "hold", "server", "space", "state", "allow", "at_once"],
                "additionalProperties": false
            }
        },
        "required": ["front"],
        "additionalProperties": false
    })
}

/// Checks the start, takes its seat, and gives the start as the result.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = checked(tree.world(), &args);
    ran(PATH, args, came, Vec::<NextAction>::new())
}

/// Returns the start `args` give in `world`, once the agent's credential's file, where the line
/// names one, is found readable and the seat taken as `register` takes it.
fn checked(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let text = |name: &str| args.get(name).and_then(Value::as_str).unwrap_or_default();
    let card = text("card");
    if !(card.starts_with("https://") || card.starts_with("http://")) {
        return Err(Stopped::Refused(Box::new(Refusal::invalid_value(
            &Text::new("card")?,
            &Text::new(&crate::bound::cut(card))?,
            &Text::new("a URL of `https://`, or `http://` to an address `--allow` names")?,
        ))));
    }
    let token = (args.get("agent_token").and_then(Value::as_str))
        .map(|named| world.resolved(std::path::Path::new(named)));
    if (token.as_ref()).is_some_and(|token| std::fs::File::open(token).is_err()) {
        // The option, never what it was given, which may be the credential itself.
        return Err(Stopped::Refused(Box::new(Refusal::agent_unfit(
            &Text::new("credential")?,
            &Text::new("--agent-token")?,
        ))));
    }
    let state = world.resolved(std::path::Path::new(text("state")));
    let registered = session::registered(world, args)?;
    let shown = registered.get("register").cloned().unwrap_or_default();
    let allow: Vec<&str> = (text("allow").split(','))
        .filter(|range| !range.is_empty())
        .collect();
    let at_once = args
        .get("at_once")
        .and_then(Value::as_u64)
        .unwrap_or(AT_ONCE.into());
    let mut front = json!({
        "card": text("card"),
        "key": shown.get("key"),
        "seat": shown.get("seat"),
        "hold": shown.get("hold"),
        "server": shown.get("server"),
        "space": shown.get("space"),
        "state": state.to_string_lossy(),
        "allow": allow,
        "at_once": at_once,
    });
    if let Some(fields) = front.as_object_mut() {
        fields
            .extend(token.map(|token| ("agent_token".to_owned(), json!(token.to_string_lossy()))));
    }
    Ok(json!({ "front": front }))
}

/// Returns the start that `answered` gives in `world` where it is the leaf's own result; none for
/// any other answer.
///
/// # Errors
///
/// [`Error::Json`] where the result is of another shape than the leaf's, which its run never
/// gives.
pub(crate) fn started(answered: &Answered, world: &World) -> Result<Option<Fronting>, Error> {
    let Some(start) = crate::serve::own(answered, PATH, "front") else {
        return Ok(None);
    };
    let text = |name: &str| {
        (start.get(name).and_then(Value::as_str))
            .map(str::to_owned)
            .ok_or(Error::Json)
    };
    let allow = (start
        .get("allow")
        .and_then(Value::as_array)
        .ok_or(Error::Json)?)
    .iter()
    .map(|range| range.as_str().map(str::to_owned).ok_or(Error::Json))
    .collect::<Result<_, _>>()?;
    let at_once = (start.get("at_once").and_then(Value::as_u64))
        .and_then(|n| u16::try_from(n).ok())
        .ok_or(Error::Json)?;
    let (key, hold) = (text("key")?, text("hold")?);
    Ok(Some(Fronting {
        card: text("card")?,
        incarnation: session::incarnation(world, &key, &hold).map(Natural::from),
        key,
        seat: text("seat")?,
        hold,
        server: text("server")?,
        space: text("space")?,
        state: PathBuf::from(text("state")?),
        agent_token: (start.get("agent_token").and_then(Value::as_str)).map(PathBuf::from),
        allow,
        at_once,
        world: world.clone(),
    }))
}
