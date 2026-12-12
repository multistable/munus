// SPDX-License-Identifier: Apache-2.0
//! The leaf `pull`: what a session shows in its open turn. A pull of new work reads the seat's
//! `waiting` and takes each task new to the session, each through its retry kept first; then it
//! pulls into the open turn every task the session holds there and has not seen ended, as its file
//! names them: a take that lands names its task there, and so does `munus again` once a take whose
//! answer was lost settles as landed. The turn and what the pull names are written into the file
//! before the pull is sent, as a retry is, so a pull whose answer was lost, or that no server
//! heard, is made again naming the same tasks, and any taken since. A take that loses a race fails
//! nothing: a task another holds, or one that has ended, is passed over, and one the session holds
//! already is named, since its file names it. `munus pull <task>` pulls the task named, which
//! shows it whole again.
//!
//! A turn is named `<nonce>-<count>`: the session's 64 random bits, drawn at its start, then a
//! count, so no two sessions share a name. A pull with nothing to name calls nothing, and answers
//! the open turn, or the name the next pull opens, with nothing shown. A task a pull named and its
//! answer leaves out has ended, or is no longer the session's, so no later pull names it; a pull
//! refused `not_held` is made again a task at a time, as that reason's fix says, each task refused
//! given up, then once more naming the rest.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{
    AgentSeat, Effect, Leaf, MadeAs, Path, Pull, Read, Reason, Refusal, Seen, Signal, Signalled,
    Text, Thing,
};

use super::act::{Through, acted, called, joined, through, token};
use super::acts::{RELAYED, WORLDLY};
use super::file::{Change, Session, Sessions};
use super::reads::task_word;
use super::{Stopped, made, ran};
use crate::bound::ARGUMENT;
use crate::serve::Token;
use crate::{Call, Command, Error, Ran, Tree, World};

/// The leaf's path.
const PATH: &str = "pull";

/// The longest a pull runs, in seconds: a read, the takes, and the pulls.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `pull`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Pulls new work into the open turn, taking each new task first; or shows a task again.",
        )?,
        Text::new("munus pull [<task>]")?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": {
            "task": {
                "description": "A task the session holds, pulled to show it whole again; with none, new work.",
                "type": "string",
                "minLength": 1,
                "maxLength": ARGUMENT
            }
        },
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_str(wire::SIGNALLED_SCHEMA)?;
    for example in ["munus pull", "munus pull task-1"] {
        leaf.examples.push(Text::new(example)?);
    }
    let refusing = [
        (Reason::Unavailable, "munus pull task-lost"),
        (Reason::NotRunning, "munus pull task-gone"),
        (Reason::InvalidUsage, "munus pull task-1 task-2"),
        (Reason::UnknownOption, "munus pull task-1 --text ready"),
    ];
    let relayed = [
        Reason::NotHeld,
        Reason::TurnEnded,
        Reason::FetchUnnamed,
        Reason::NoSuchTurn,
        Reason::NotCustodian,
        Reason::Unsure,
    ];
    let unprovoked: Vec<Reason> = (WORLDLY.iter().chain(&RELAYED).chain(&relayed))
        .copied()
        .collect();
    Command::listing_unprovoked(leaf, resolve, run, &refusing, &unprovoked)
}

/// Reads at most one word after the path, as the task pulled.
fn resolve(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    if words.is_empty() {
        return Ok(Map::new());
    }
    task_word(leaf, words)
}

/// Pulls, and gives what the pull kept.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = pulled(tree.world(), &args);
    ran(PATH, args, came, Vec::new())
}

/// Pulls as `args` say in `world`, and returns what it kept.
fn pulled(world: &World, args: &Map<String, Value>) -> Result<Value, Stopped> {
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let token = token(&sessions, &session)?;
    let asked = args.get("task").and_then(Value::as_str).map(str::to_owned);
    if asked.is_none() {
        take_new(world, &session, &token)?;
    }
    let (session, tasks) = sessions.change(key.text.as_str(), world.random(), |found| {
        let mut session =
            found.ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_session(&key.text))))?;
        let tasks = asked.map_or_else(|| session.named.clone(), |task| vec![task]);
        if tasks.is_empty() || session.open.is_some() {
            return Ok((Change::Keep, (session, tasks)));
        }
        session.count += 1;
        session.open = Some(format!("{}-{}", session.nonce, session.count));
        Ok((Change::Write(Box::new(session.clone())), (session, tasks)))
    })?;
    let turn = (session.open.clone())
        .unwrap_or_else(|| format!("{}-{}", session.nonce, session.count + 1));
    if tasks.is_empty() {
        return Ok(json!({ "pull": { "turn": turn, "shown": [] } }));
    }
    let pulling = |tasks: &[String]| pull(world, &sessions, &session, &token, &turn, tasks);
    let signalled = match pulling(&tasks) {
        Err(Stopped::Refused(refusal)) if is(&refusal, Reason::NotHeld) && tasks.len() > 1 => {
            let mut held = Vec::new();
            for task in tasks {
                match pulling(std::slice::from_ref(&task)) {
                    Ok(_) => held.push(task),
                    Err(Stopped::Refused(refusal)) if is(&refusal, Reason::NotHeld) => {}
                    Err(stopped) => return Err(stopped),
                }
            }
            if held.is_empty() {
                return Ok(json!({ "pull": { "turn": turn, "shown": [] } }));
            }
            pulling(&held)?
        }
        came => came?,
    };
    serde_json::to_value(&signalled).map_err(|_| Stopped::Fault(Error::Json))
}

/// Pulls `tasks` into the turn `turn` through `session`, and keeps what came of it in the file: a
/// task it named and the answer shows is shown, and one it named and the answer leaves out, or
/// that is refused `not_held` alone, is no longer named.
fn pull(
    world: &World,
    sessions: &Sessions,
    session: &Session,
    token: &Token,
    turn: &str,
    tasks: &[String],
) -> Result<Signalled, Stopped> {
    let pull = Pull::new(
        AgentSeat::new(Text::new(&session.seat)?),
        Text::new(turn)?,
        (tasks.iter().map(|task| Text::new(task))).collect::<Result<_, _>>()?,
    );
    let came = called(
        &session.server,
        with(session, token, |call| {
            world.plane().signal(call, &Signal::Pull(pull.clone()))
        })?,
    );
    let shown: Vec<String> = match &came {
        Ok(Signalled::Pull(kept)) => (kept.shown.iter())
            .map(|shown| shown.task.as_str().to_owned())
            .collect(),
        Err(Stopped::Refused(refusal)) if is(refusal, Reason::NotHeld) && tasks.len() == 1 => {
            Vec::new()
        }
        Ok(_) => return Err(Stopped::Fault(Error::Plane)),
        Err(_) => return came,
    };
    sessions.change(&session.key, world.random(), |found| {
        let Some(mut kept) = found else {
            return Ok((Change::Keep, ()));
        };
        kept.named
            .retain(|task| !tasks.contains(task) || shown.contains(task));
        joined(&mut kept.shown, &shown);
        Ok((Change::Write(Box::new(kept)), ()))
    })?;
    came
}

/// Returns whether `refusal` is for `reason`.
fn is(refusal: &Refusal, reason: Reason) -> bool {
    *refusal.reason() == wire::Open::Known(reason)
}

/// Runs `call` with the call `session` makes, `token` read for it.
fn with<T>(
    session: &Session,
    token: &Token,
    call: impl FnOnce(&Call<'_>) -> T,
) -> Result<T, Stopped> {
    let server = session.server.parse().map_err(|_| Error::Session)?;
    Ok(call(&Call {
        server: &server,
        token: token.as_str(),
        principal: &Text::new(&session.principal)?,
        space: &Text::new(&session.space)?,
    }))
}

/// Takes each task waiting at the session's seat that it has not taken yet, each through its
/// retry kept first; a take that lands names its task in the session's file. A take that loses a
/// race is passed over: refused as another's or as ended, or as one the session holds already,
/// which its file names. A take whose answer was lost stops the pull, its retry kept, as its
/// `unsure` says.
fn take_new(world: &World, session: &Session, token: &Token) -> Result<(), Stopped> {
    let seat = Text::new(&session.seat)?;
    let read = Read::new(MadeAs::Seat(seat.clone()), Thing::Seat(seat));
    let seen = called(
        &session.server,
        with(session, token, |call| world.plane().read(call, &read))?,
    )?;
    let Seen::Seat(counted) = seen else {
        return Ok(());
    };
    for task in counted.waiting.iter().map(Text::as_str) {
        if session.taken.iter().any(|kept| kept == task) {
            continue;
        }
        let args = Map::from_iter([("task".to_owned(), Value::from(task))]);
        match acted(world, "take", &args, made::take) {
            Err(Stopped::Refused(refusal)) if lost_race(&refusal) => {}
            Err(stopped) => return Err(stopped),
            Ok(_) => {}
        }
    }
    Ok(())
}

/// Returns whether a take refused as `refusal` lost a race, which the pull passes over: the task
/// has ended (`closed`), another holds it, or the session holds it already, which the plane
/// answers as not built; and an id or a seat another act holds. A refusal that says nothing of
/// the task, as one whose answer was lost, that reached no server or no session, stops it.
fn lost_race(refusal: &Refusal) -> bool {
    matches!(
        refusal.reason(),
        wire::Open::Known(
            Reason::Closed
                | Reason::NotCustodian
                | Reason::NotHolder
                | Reason::IdConflict
                | Reason::NotBuilt
        )
    )
}
