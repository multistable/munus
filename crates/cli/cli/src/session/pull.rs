// SPDX-License-Identifier: Apache-2.0
//! The leaf `pull`: what a session shows in its open turn. A pull of new work reads the seat. The
//! first one of a session that took its registration anew names each task the registration holds
//! there (`held`) that the session's file does not: one that the session before this one took at
//! the address and left open, or that a door took; the plane knows what is held, and the file is
//! only a memory of it. It is the first until one is answered, so a pull that fails is made again
//! whole. No later pull names `held`, nor any of a replica that joined: what else the registration
//! holds is in the hands of another of its runtimes, whose task this session's turn would end.
//! Then the pull takes each task `waiting` that is new to the session, each through its retry kept first; and it pulls into the open turn
//! every task the session holds there and has not seen ended, as its file names them: a take that
//! lands names its task there, and so does `munus again` once a take whose answer was lost settles
//! as landed. The turn and what the pull names are written into the file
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
//! given up, then once more naming the rest. Where the read of the seat shows `nothing`, the session
//! does not hold it, so a pull of new work is refused `not_holder` there, as the server refuses one
//! that names a task: it pulls nothing, opens no turn, and leaves the file as it is. A pull whose
//! take, made now, is refused `not_holder` is refused so too, pulls nothing and opens no turn, though
//! a first pull has by then named in the file what the seat's registration holds: the registration
//! that the take names has ended, and a later start may hold the seat. A take kept from before, its
//! answer lost, is sent again as it was made, and refused so it is passed over. What leads on from a
//! pull refused `not_holder` goes by where it was refused, not by the reason ([`Unpulled`]).

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{Effect, Leaf, MadeAs, Path, Read, Reason, Refusal, Seen, Text, Thing};

use super::act::{Credential, Through, acted, called, calling, credential, through};
use super::acts::{RELAYED, WORLDLY};
use super::duty::{is, listed, pull};
use super::file::{Change, Session, Sessions};
use super::reads::{at_most_a_task, news};
use super::{Stopped, made, ran, says, start_again};
use crate::answer::followed;
use crate::bound::ARGUMENT;
use crate::{Command, Error, Ran, Tree, World};

/// The leaf's path.
const PATH: &str = "pull";

/// The longest a pull runs, in seconds: a read, the takes, and the pulls.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// What stopped a pull, by what leads on from it.
enum Unpulled {
    /// The session's principal attends its seat nowhere: the pull's own read of the seat showed it
    /// `nothing`, or the server refused the pull `not_holder`, which it does for that cause alone
    /// (§4.6). The start that takes the seat follows.
    Unattended(Box<Refusal>),
    /// Anything else, which its reason leads on from ([`ran`]); a take, or an attend of an ended
    /// turn, that is refused `not_holder` among it, since each names the session's own registration,
    /// and a later start of the same principal, which a start here would replace, may hold the seat
    /// (§3.3).
    Stopped(Stopped),
}

impl From<Stopped> for Unpulled {
    fn from(stopped: Stopped) -> Self {
        Self::Stopped(stopped)
    }
}

impl From<wire::Error> for Unpulled {
    fn from(fault: wire::Error) -> Self {
        Self::Stopped(fault.into())
    }
}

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
    leaf.declare(serde_json::from_value(json!({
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
    }))?)?;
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
    Command::listing_unprovoked(leaf, at_most_a_task, run, &refusing, &unprovoked)
}

/// Pulls, and gives what the pull kept, whatever it shows, with the read of the seat's news after
/// it ([`news::waits`]); or its refusal, with the start after it where the session's principal does
/// not attend the seat ([`start_again`]).
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = match pulled(tree.world(), &args) {
        Err(Unpulled::Unattended(refusal)) => {
            return Ok(followed(Some(args), *refusal, vec![start_again()?]));
        }
        Err(Unpulled::Stopped(stopped)) => Err(stopped),
        Ok(kept) => Ok(kept),
    };
    ran(PATH, args, came, vec![news::waits()?])
}

/// Pulls as `args` say in `world`, and returns what it kept.
fn pulled(world: &World, args: &Map<String, Value>) -> Result<Value, Unpulled> {
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let credential = credential(world, &sessions, &session)?;
    let asked = args.get("task").and_then(Value::as_str).map(str::to_owned);
    let first = asked.is_none() && session.inherits;
    if asked.is_none() {
        take_new(world, &sessions, &key.text, &session, &credential)?;
    }
    let pulled = match into_turn(world, &sessions, &key.text, &credential, asked.clone()) {
        Err(Stopped::Refused(refusal)) if is(&refusal, Reason::TurnEnded) => {
            // An attend refused `not_holder` here is not the server's answer to a pull: it leads to no start.
            settle_ended(world)?;
            into_turn(world, &sessions, &key.text, &credential, asked)
        }
        came => came,
    }
    .map_err(|stopped| match stopped {
        Stopped::Refused(refusal) if is(&refusal, Reason::NotHolder) => {
            Unpulled::Unattended(refusal)
        }
        stopped @ (Stopped::Refused(_) | Stopped::Fault(_)) => Unpulled::Stopped(stopped),
    })?;
    if first {
        sessions.amend(key.text.as_str(), world.random(), |kept| {
            // A session started at the key since this one's pull began has its own first pull.
            kept.inherits &= kept.nonce != session.nonce;
        })?;
    }
    Ok(pulled)
}

/// Pulls into the open turn, or the next where none is open, the task `asked` names, or every
/// task the session holds there, and returns what the pull kept.
fn into_turn(
    world: &World,
    sessions: &Sessions,
    key: &Text,
    credential: &Credential,
    asked: Option<String>,
) -> Result<Value, Stopped> {
    let by_name = asked.clone();
    let (session, tasks) = sessions.change(key.as_str(), world.random(), |found| {
        let mut session =
            found.ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_session(key))))?;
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
    let pulling = |tasks: &[String]| pull(world, sessions, &session, credential, &turn, tasks);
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
    let shown = listed(&signalled);
    sessions.amend(key.as_str(), world.random(), |kept| {
        kept.pulled_to_print(&shown, by_name.as_deref());
    })?;
    serde_json::to_value(&signalled).map_err(|_| Stopped::Fault(Error::Json))
}

/// Settles a turn the plane says has ended, whatever its hour, as `munus attend` does, so that
/// the session's file closes it and the pull opens the next: what a pull of new work took is then
/// pulled into a turn that shows it, never kept unshown in one that has ended.
fn settle_ended(world: &World) -> Result<(), Stopped> {
    match super::attend::attended(world) {
        // A turn the plane ended lists nothing to a pull, so its duty finds nothing unseen.
        Ok(_) => Ok(()),
        Err(Stopped::Refused(refusal))
            if is(&refusal, Reason::TurnEnded) || is(&refusal, Reason::NoSuchTurn) =>
        {
            Ok(())
        }
        Err(stopped) => Err(stopped),
    }
}

/// Names in the file of a session that still inherits what its registration held each task that
/// the registration holds at the seat and the file does not name, as one the session took; a server
/// that says none, or that does not say, leaves the file as it is. Then takes each task waiting there that the session has not taken yet, each through its
/// retry kept first; a take that lands names its task in the session's file. A take that loses a
/// race is passed over: refused as another's or as ended, or as one the session holds already,
/// which its file names. A take whose answer was lost stops the pull, its retry kept, as its
/// `unsure` says. A seat that is `nothing` to the session, which its principal attends nowhere,
/// stops it too, refused `not_holder` (§2, §4.6), with no other call made and nothing written. So
/// does a take made now and refused `not_holder`: the read showed the seat, so a later start may
/// hold it. One kept from before and refused so is passed over.
fn take_new(
    world: &World,
    sessions: &Sessions,
    key: &Text,
    session: &Session,
    credential: &Credential,
) -> Result<(), Unpulled> {
    let seat = Text::new(&session.seat)?;
    let read = Read::new(MadeAs::Seat(seat.clone()), Thing::Seat(seat));
    let seen = called(
        &session.server,
        calling(world, session, credential, |call| {
            world.plane().read(call, &read)
        })?,
    )?;
    if matches!(seen, Seen::Nothing(_)) {
        return Err(Unpulled::Unattended(Box::new(Refusal::not_holder())));
    }
    let Seen::Seat(counted) = seen else {
        return Ok(());
    };
    let held = counted.held.iter().map(Text::as_str);
    let unnamed: Vec<&str> = held
        .filter(|task| session.inherits && !session.named.iter().any(|named| named == task))
        .collect();
    if !unnamed.is_empty() {
        sessions.amend(key.as_str(), world.random(), |kept| {
            for task in unnamed {
                kept.took(task);
            }
        })?;
    }
    for task in counted.waiting.iter().map(Text::as_str) {
        if session.taken.iter().any(|kept| kept == task) {
            continue;
        }
        let args = Map::from_iter([("task".to_owned(), Value::from(task))]);
        // A take kept from before is sent again under the hold it was made under, which may be one
        // the session held before: refused `not_holder`, it says nothing of the hold it has now.
        let line = says("take", &args);
        let before = session.unsure.iter().any(|kept| kept.says == line);
        match acted(world, "take", &args, made::take) {
            Err(Stopped::Refused(refusal))
                if lost_race(&refusal) || (before && is(&refusal, Reason::NotHolder)) => {}
            Err(stopped) => return Err(stopped.into()),
            Ok(_) => {}
        }
    }
    Ok(())
}

/// Returns whether a take refused as `refusal` lost a race, which the pull passes over: the task
/// has ended (`closed`), another holds it, or the session holds it already, which the plane
/// answers as not built; and an id another act holds. A refusal that says nothing of the task, as
/// one whose answer was lost, that reached no server or no session, stops it. So does `not_holder`
/// of a take made now: it names a task that the seat's read listed, and no task moves to another
/// seat, so the registration that the take names has ended, or the session was started again
/// meanwhile.
fn lost_race(refusal: &Refusal) -> bool {
    matches!(
        refusal.reason(),
        wire::Open::Known(
            Reason::Closed | Reason::NotCustodian | Reason::IdConflict | Reason::NotBuilt
        )
    )
}
