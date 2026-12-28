// SPDX-License-Identifier: Apache-2.0
//! The leaf `attend`: ends the session's open turn, once the runtime's duty before it is met from
//! the session's file ([`super::duty`]). First each take whose answer was lost is settled through
//! `again`; then, where pulls of the turn went unanswered, the session pulls again, naming what
//! they named that it still holds, a task at a time once one is refused `not_held`, until one is
//! answered, at most eight times in a row unanswered. Those pulls show the agent nothing: where
//! one lists a task the session holds and no leaf has printed, the attend answers with those
//! tasks, as a pull would, and makes no cursor and no attend; the agent attends after handling
//! them. Otherwise it reports a cursor for each task printed to the agent, but for one the session
//! answered, refused or gave back, or may have, in the order printed, up to the first report that
//! comes to no answer, and none begun later than ten seconds into the run, and makes the `attend`,
//! its retry kept first; then the session's file stops naming only the tasks the attend ended,
//! which a read of each printed task finds closed. With nothing owed, it attends at once.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{
    Act, ActName, AgentSeat, Cursor, Effect, Leaf, MadeAs, Open, Path, Position, PullKept, Read,
    Reason, Receipt, Refusal, Seen, Shown, Signal, Signalled, Text, Thing,
};

use super::act::{
    Credential, Sent, Through, acted, called, calling, credential, on_task, picked_up, send,
    settled, through,
};
use super::acts::{RELAYED, WORLDLY};
use super::duty::{is, listed, pull};
use super::file::Session;
use super::{Stopped, ran, receipted};
use crate::command::options_alone;
use crate::{Command, Error, Ran, Tree, Unanswered, World};

/// The leaf's path.
const PATH: &str = "attend";

/// How many pulls in a row may go unanswered while the duty is met, before the attend gives up.
pub const DUTY: usize = 8;

/// The longest an attend runs, in seconds: the settled takes, the pulls again, the cursors and the
/// attend.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// How long after the run began a report may still begin, in seconds, by the world's clock: the
/// rest of [`TIMEOUT`], 35 seconds, is kept for that report and the attend, so that no number of
/// tasks shown keeps the attend from being made. A call runs at most 30 seconds before the client
/// gives it up, whether its server is slow or gone, which leaves the attend 5.
const REPORTING: u64 = 10;

/// Returns the leaf `attend`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Ends the open turn, once what it owes is pulled again and its unsure takes are settled; answers, as a pull, any task held and not yet shown, and ends nothing then.",
        )?,
        Text::new("munus attend")?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.declare(serde_json::from_value(json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    }))?)?;
    leaf.result = serde_json::from_value(either(&[wire::RECEIPT_SCHEMA, wire::SIGNALLED_SCHEMA])?)?;
    leaf.examples.push(Text::new("munus attend")?);
    let refusing = [
        (Reason::InvalidUsage, "munus attend now"),
        (Reason::UnknownOption, "munus attend --turn none"),
    ];
    let own = [
        Reason::NoSuchTurn,
        Reason::TurnEnded,
        Reason::Unsure,
        Reason::Unavailable,
        Reason::NotRunning,
        Reason::NotHeld,
    ];
    let unprovoked: Vec<Reason> = (WORLDLY.iter().chain(&RELAYED).chain(&own))
        .copied()
        .collect();
    Command::listing_unprovoked(leaf, options_alone, run, &refusing, &unprovoked)
}

/// Returns one schema that any of `schemas` meets: their bodies as its `anyOf`, and their
/// definitions, which no two of the wire's schemas name alike, as its own.
fn either(schemas: &[&str]) -> Result<Value, Error> {
    let mut defined = Map::new();
    let mut any = Vec::new();
    let mut dialect = Value::Null;
    for schema in schemas {
        let Value::Object(mut schema) = serde_json::from_str::<Value>(schema)? else {
            return Err(Error::Json);
        };
        if let Some(Value::Object(defs)) = schema.remove("$defs") {
            defined.extend(defs);
        }
        dialect = schema.remove("$schema").unwrap_or(dialect);
        any.push(Value::Object(schema));
    }
    Ok(json!({ "$schema": dialect, "$defs": defined, "anyOf": any }))
}

/// Attends, and gives the attend's receipt, or the tasks the agent has not seen, as a pull answers
/// them.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    match attended(tree.world()) {
        Ok(Attended::Receipt(receipt)) => receipted(PATH, args, Ok(receipt)),
        Ok(Attended::Unseen(signalled)) => {
            let came = printing(tree.world(), &signalled);
            ran(PATH, args, came, Vec::new())
        }
        Err(stopped) => receipted(PATH, args, Err(stopped)),
    }
}

/// Meets the duty before an attend of the session's open turn, then attends it, and closes it in
/// the session's file once the plane says it has ended, by this attend or before.
///
/// # Errors
///
/// [`Stopped::Refused`] with `no_such_turn` where no turn is open; with `unsure` where a take, or
/// the attend, is left unsure; with `unavailable` where [`DUTY`] pulls in a row went unanswered;
/// and whatever the plane refused, relayed.
pub(crate) fn attended(world: &World) -> Result<Attended, Stopped> {
    let began = world.seconds();
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let Some(turn) = session.open.clone() else {
        return Err(Stopped::Refused(Box::new(Refusal::no_such_turn())));
    };
    let credential = credential(world, &sessions, &session)?;
    settle_takes(world, &session, &credential)?;
    let listed = owed_pulls(world, &turn, &credential)?;
    let session = through(world)?.session;
    let unseen: Vec<Shown> = (listed.into_iter())
        .filter(|shown| {
            let task = shown.task.as_str().to_owned();
            session.named.contains(&task) && !session.shown.contains(&task)
        })
        .collect();
    if !unseen.is_empty() {
        return Ok(Attended::Unseen(Signalled::Pull(PullKept::new(
            Text::new(&turn)?,
            unseen,
        ))));
    }
    reported(world, &credential, began)?;
    let args = Map::from_iter([("turn".to_owned(), Value::from(turn))]);
    let came = acted(world, PATH, &args, attend);
    match &came {
        Ok(_) => {
            let ended = ended_tasks(world, &session, &credential);
            sessions.amend(key.text.as_str(), world.random(), |kept| {
                kept.attended(&ended);
            })?;
        }
        Err(Stopped::Refused(refusal))
            if is(refusal, Reason::TurnEnded) || is(refusal, Reason::NoSuchTurn) =>
        {
            sessions.amend(key.text.as_str(), world.random(), Session::ended)?;
        }
        Err(Stopped::Refused(_) | Stopped::Fault(_)) => {}
    }
    came.map(Attended::Receipt)
}

/// Keeps in the session's file that the tasks `signalled` lists are printed to the agent, and
/// returns it as the leaf prints it.
fn printing(world: &World, signalled: &Signalled) -> Result<Value, Stopped> {
    let Through { sessions, key, .. } = through(world)?;
    sessions.amend(key.text.as_str(), world.random(), |kept| {
        kept.printed(&listed(signalled));
    })?;
    serde_json::to_value(signalled).map_err(|_| Stopped::Fault(Error::Json))
}

/// What an attend came to: the attend's receipt, or, where the duty's pulls listed a task the
/// session holds and no leaf printed, those tasks, as a pull answers them, and no attend.
pub(crate) enum Attended {
    /// The attend landed.
    Receipt(Receipt),
    /// Tasks the agent has not seen, which the leaf prints: no attend was made, and no cursor
    /// moved.
    Unseen(Signalled),
}

/// Returns the tasks of the turn that the attend ended: of those printed and still named, each a
/// read finds closed, as an attend completes what was reported and the seat had not taken on.
/// A task whose read goes unanswered stays named, and the next pull, which names it, settles it.
fn ended_tasks(world: &World, session: &Session, credential: &Credential) -> Vec<String> {
    let closed = |task: &String| -> Result<bool, Stopped> {
        let seat = MadeAs::Seat(Text::new(&session.seat)?);
        let read = Read::new(seat, Thing::Task(Text::new(task)?));
        let seen = calling(world, session, credential, |call| {
            world.plane().read(call, &read)
        })?;
        Ok(matches!(seen, Ok(Seen::Task(seen)) if seen.position == Open::Known(Position::Closed)))
    };
    (session.shown.iter())
        .filter(|task| session.named.contains(task) && matches!(closed(task), Ok(true)))
        .cloned()
        .collect()
}

/// Settles each take of the session whose answer was lost, through `again`: a take that lands, or
/// whose answer is lost again, is held, as the wire's words count a take whose answer was lost,
/// and owed a pull where one of the turn named it; a take the plane refused is passed over, and one
/// that another run has settled since. Only a fault of the program stops the attend here.
fn settle_takes(world: &World, session: &Session, credential: &Credential) -> Result<(), Stopped> {
    for kept in &session.unsure {
        let Some(task) = taken_task(&kept.says) else {
            continue;
        };
        let Through { sessions, key, .. } = through(world)?;
        let Some(kept) = picked_up(world, (&sessions, &key), &kept.id)? else {
            continue;
        };
        let came = send(world, credential, &Sent::Again(kept.clone()));
        let settled = settled(world, &sessions, &key, &kept, came);
        if !matches!(&settled, Err(Stopped::Refused(refusal)) if refusal.reason() != &wire::Open::Known(Reason::Unsure))
        {
            sessions.amend(key.text.as_str(), world.random(), |session| {
                session.took(&task);
            })?;
        }
        if let Err(Stopped::Fault(fault)) = settled {
            return Err(Stopped::Fault(fault));
        }
    }
    Ok(())
}

/// Returns the task a kept act takes, where it is a take of a task.
fn taken_task(says: &str) -> Option<String> {
    let says: Value = serde_json::from_str(says).ok()?;
    if says.get("leaf")?.as_str()? != "take" {
        return None;
    }
    Some(says.get("args")?.get("task")?.as_str()?.to_owned())
}

/// Pulls again in the turn `turn` until the duty before its attend is met: a pull names what the
/// session still owes, or once one is refused `not_held`, the first of it alone; an answered pull
/// meets the duty for what it named, and a pull refused `turn_ended` meets the whole of it.
/// Returns what the answered pulls listed, which they fetched and showed no one.
fn owed_pulls(world: &World, turn: &str, credential: &Credential) -> Result<Vec<Shown>, Stopped> {
    let (mut alone, mut unanswered, mut listed) = (false, 0, Vec::new());
    loop {
        let Through {
            sessions, session, ..
        } = through(world)?;
        let owed = session.owed();
        let named = match owed.as_slice() {
            [] => return Ok(listed),
            [first, ..] if alone => vec![first.clone()],
            _ => owed,
        };
        match pull(world, &sessions, &session, credential, turn, &named) {
            Ok(Signalled::Pull(kept)) => listed.extend(kept.shown),
            Ok(_) => {}
            Err(Stopped::Refused(refusal)) if is(&refusal, Reason::TurnEnded) => {
                return Ok(Vec::new());
            }
            Err(Stopped::Refused(refusal)) if is(&refusal, Reason::NotHeld) => alone = true,
            Err(Stopped::Refused(refusal))
                if is(&refusal, Reason::Unavailable) && unanswered + 1 < DUTY =>
            {
                unanswered += 1;
            }
            Err(stopped) => return Err(stopped),
        }
    }
}

/// Reports what the open turn printed, before its attend. A cursor is reported for each task the
/// turn showed, in the order shown, but for one it answered, refused or gave back itself, or may
/// have, and has not taken again; the attend then completes each task so reported that its seat
/// still holds and has not taken on. It may have while the session's file keeps that act unsure:
/// its task may be another's since, and is not reported, though taken again. A cursor whose answer
/// was lost, or that no server took, is the last one made, so that a server that is gone is waited
/// for once: the attend may then end less than it would have, never more.
///
/// So may it where the server is slow: no cursor is begun later than [`REPORTING`] after `began`.
fn reported(world: &World, credential: &Credential, began: u64) -> Result<(), Stopped> {
    let Through { session, .. } = through(world)?;
    let doubted: Vec<String> = (session.unsure.iter())
        .filter_map(|kept| on_task(&kept.says))
        .filter(|(leaf, _)| matches!(leaf.as_str(), "answer" | "refuse" | "release"))
        .map(|(_, task)| task)
        .collect();
    for task in (session.shown.iter()).filter(|task| !doubted.contains(task)) {
        if world.seconds().saturating_sub(began) >= REPORTING {
            break;
        }
        let cursor = Cursor::new(AgentSeat::new(Text::new(&session.seat)?), Text::new(task)?);
        let came = calling(world, &session, credential, |call| {
            world.plane().signal(call, &Signal::Cursor(cursor.clone()))
        })?;
        match came {
            Ok(_) => {}
            Err(Unanswered::Unsure | Unanswered::Unreached) => break,
            Err(other) => return called::<()>(&session.server, Err(other)),
        }
    }
    Ok(())
}

/// Makes an `attend` of the turn `args` name: the turn it ends alone.
pub(crate) fn attend(
    session: &Session,
    args: &Map<String, Value>,
    id: Text,
    _: &World,
) -> Result<Act, Stopped> {
    let mut act = Act::new(id, ActName::Attend, MadeAs::Seat(Text::new(&session.seat)?));
    act.declared = args.get("turn").cloned().into_iter().collect();
    Ok(act)
}
