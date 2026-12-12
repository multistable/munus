// SPDX-License-Identifier: Apache-2.0
//! The leaf `attend`: ends the session's open turn, once the runtime's duty before it is met from
//! the session's file ([`super::duty`]). First each take whose answer was lost is settled through
//! `again`; then, where pulls of the turn went unanswered, the session pulls again, naming what
//! they named that it still holds, a task at a time once one is refused `not_held`, until one is
//! answered, at most eight times in a row unanswered; then it reports the cursor through the last
//! task shown whole, so that the attend ends nothing unseen; and last it makes the `attend`, its
//! retry kept first. With nothing owed, it attends at once.

use std::num::NonZeroU32;

use serde_json::{Map, Value, json};
use wire::{
    Act, ActName, AgentSeat, Cursor, Effect, Leaf, MadeAs, Path, Reason, Receipt, Refusal, Signal,
    Text,
};

use super::act::{Sent, Through, acted, called, calling, send, settled, through, token};
use super::acts::{RELAYED, WORLDLY};
use super::duty::{is, pull};
use super::file::Session;
use super::{Stopped, receipted};
use crate::command::options_alone;
use crate::serve::Token;
use crate::{Command, Error, Ran, Tree, Unanswered, World};

/// The leaf's path.
const PATH: &str = "attend";

/// How many pulls in a row may go unanswered while the duty is met, before the attend gives up.
pub const DUTY: usize = 8;

/// The longest an attend runs, in seconds: the settled takes, the pulls again, the cursor and the
/// attend.
const TIMEOUT: NonZeroU32 = match NonZeroU32::new(45) {
    Some(seconds) => seconds,
    None => NonZeroU32::MIN,
};

/// Returns the leaf `attend`, with how it reads its words and runs.
///
/// # Errors
///
/// [`Error`] when its declaration is one that the wire refuses, a fault of the program.
pub(crate) fn command() -> Result<Command, Error> {
    let mut leaf = Leaf::new(
        Path::new(PATH)?,
        Text::new(
            "Ends the open turn, once what it owes is pulled again and its unsure takes are settled.",
        )?,
        Text::new("munus attend")?,
        Effect::Act,
        TIMEOUT,
    );
    leaf.parameters = serde_json::from_value(json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    }))?;
    leaf.result = serde_json::from_str(wire::RECEIPT_SCHEMA)?;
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

/// Attends, and gives the attend's receipt.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    receipted(PATH, args, attended(tree.world()))
}

/// Meets the duty before an attend of the session's open turn, then attends it, and closes it in
/// the session's file once the plane says it has ended, by this attend or before.
///
/// # Errors
///
/// [`Stopped::Refused`] with `no_such_turn` where no turn is open; with `unsure` where a take, or
/// the attend, is left unsure; with `unavailable` where [`DUTY`] pulls in a row went unanswered;
/// and whatever the plane refused, relayed.
pub(crate) fn attended(world: &World) -> Result<Receipt, Stopped> {
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let Some(turn) = session.open.clone() else {
        return Err(Stopped::Refused(Box::new(Refusal::no_such_turn())));
    };
    let token = token(&sessions, &session)?;
    settle_takes(world, &session, &token)?;
    owed_pulls(world, &turn, &token)?;
    reported(world, &token)?;
    let args = Map::from_iter([("turn".to_owned(), Value::from(turn))]);
    let came = acted(world, PATH, &args, attend);
    let close: Option<fn(&mut Session)> = match &came {
        Ok(_) => Some(Session::attended),
        Err(Stopped::Refused(refusal))
            if is(refusal, Reason::TurnEnded) || is(refusal, Reason::NoSuchTurn) =>
        {
            Some(Session::ended)
        }
        Err(Stopped::Refused(_) | Stopped::Fault(_)) => None,
    };
    if let Some(close) = close {
        sessions.amend(key.text.as_str(), world.random(), close)?;
    }
    came
}

/// Settles each take of the session whose answer was lost, through `again`: a take that lands, or
/// whose answer is lost again, is held, as the wire's words count a take whose answer was lost,
/// and owed a pull where one of the turn named it; a take the plane refused is passed over. Only
/// a fault of the program stops the attend here.
fn settle_takes(world: &World, session: &Session, token: &Token) -> Result<(), Stopped> {
    for kept in &session.unsure {
        let Some(task) = taken_task(&kept.says) else {
            continue;
        };
        let Through { sessions, key, .. } = through(world)?;
        let came = send(world, token, &Sent::Again(kept.clone()));
        let settled = settled(world, &sessions, &key, kept, came);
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
fn owed_pulls(world: &World, turn: &str, token: &Token) -> Result<(), Stopped> {
    let (mut alone, mut unanswered) = (false, 0);
    loop {
        let Through {
            sessions, session, ..
        } = through(world)?;
        let owed = session.owed();
        let named = match owed.as_slice() {
            [] => return Ok(()),
            [first, ..] if alone => vec![first.clone()],
            _ => owed,
        };
        match pull(world, &sessions, &session, token, turn, &named) {
            Ok(_) => {}
            Err(Stopped::Refused(refusal)) if is(&refusal, Reason::TurnEnded) => return Ok(()),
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

/// Reports the cursor through the last task the open turn showed whole, so that the attend ends
/// nothing unseen. A cursor whose answer was lost, or that no server took, leaves the attend to
/// end less, never more.
fn reported(world: &World, token: &Token) -> Result<(), Stopped> {
    let Through { session, .. } = through(world)?;
    let Some(last) = session.shown.last() else {
        return Ok(());
    };
    let cursor = Cursor::new(AgentSeat::new(Text::new(&session.seat)?), Text::new(last)?);
    let came = calling(&session, token, |call| {
        world.plane().signal(call, &Signal::Cursor(cursor))
    })?;
    match came {
        Ok(_) | Err(Unanswered::Unsure | Unanswered::Unreached) => Ok(()),
        Err(other) => called::<()>(&session.server, Err(other)),
    }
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
