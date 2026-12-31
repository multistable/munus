// SPDX-License-Identifier: Apache-2.0
//! A signal of the kit (§1.3), dispatched by its name, one arm for each: what the kernel's decider
//! of that signal hears is folded as a verdict is (`ledger::heard`). A signal whose decider the
//! kernel has not built is not built, in the step's own words, and so is a step of a signal that
//! names none, which the kit's form gives no meaning.

use kernel::admit::beat::Beat;
use kernel::admit::cursor::{News, Sight};
use kernel::admit::pull::Fetch;
use kernel::ledger;
use kernel::saying::turn::news::Through;
use kernel::saying::turn::{Pull, Show};
use kernel::seats::beat::Heartbeat;
use kernel::shape::ask::{Decider, Heard};
use kernel::shape::ledger::{Id, Name};
use kernel::shape::parties::Credential;
use serde_json::{Map, Value};

use crate::driver::{Built, Fault, Observation};
use crate::kernel::answer::Handed;
use crate::kernel::observe;
use crate::kernel::{Kernel, converse, spell};

/// The words of a step of a signal that names none.
pub const NAMELESS: &str = "signal: a signal that names none";

/// Takes a signal, `{"do": "signal", "signal": <name>, …}`; none for any other step. A fault is
/// a decider's whose answers do not fit together.
#[must_use]
pub fn step(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    if step.get("do").and_then(Value::as_str) != Some("signal") {
        return None;
    }
    let Some(name) = step.get("signal").and_then(Value::as_str) else {
        return Some(Ok(Built::NotBuilt(NAMELESS.to_owned())));
    };
    Some(match name {
        "cursor" => match show(step) {
            Ok(show) => heard::<Sight>(space, &show, "cursor"),
            Err(what) => Ok(Built::NotBuilt(format!("signal cursor: {what}"))),
        },
        "news" => match through(space, step) {
            Ok(through) => heard::<News>(space, &through, "news"),
            Err(what) => Ok(Built::NotBuilt(format!("signal news: {what}"))),
        },
        "pull" => match pull(space, step) {
            Ok(pull) => heard::<Fetch>(space, &pull, "pull"),
            Err(what) => Ok(Built::NotBuilt(format!("signal pull: {what}"))),
        },
        "heartbeat" => match heartbeat(step) {
            Ok(heartbeat) => heard::<Beat>(space, &heartbeat, "heartbeat"),
            Err(what) => Ok(Built::NotBuilt(format!("signal heartbeat: {what}"))),
        },
        "progress" => Ok(Built::NotBuilt("signal progress".to_owned())),
        "wait" => Ok(Built::NotBuilt("signal wait".to_owned())),
        other => Ok(Built::NotBuilt(format!("signal {other}"))),
    })
}

/// Returns the space a signal `D` heard leaves, the fold of what was heard by the kernel's own
/// `ledger::heard`, and its observation: `ok`, or `refused` with its refusal, and the entries that
/// fell due on its way.
pub(crate) fn heard<D: Decider<Output = Heard>>(
    space: &Kernel,
    happened: &D::Happened,
    name: &str,
) -> Result<Built<(Kernel, Observation)>, Fault> {
    let mut handed = Handed::new();
    let heard = match converse::<D>(happened, space, &mut handed)? {
        Built::Answered(heard) => heard,
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(format!("signal {name}: {what}"))),
    };
    let observed = observe::heard(&heard)?;
    let mut space = space.clone();
    space.state = ledger::heard(space.state, &heard);
    Ok(Built::Answered((space, observed)))
}

/// The fields of a signal that say who made it, beside its own.
const WHO: [&str; 4] = ["do", "signal", "by", "as"];

/// Returns the fields of `step` beyond `allowed`, as the words of what is not built.
fn beyond(step: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    step.keys()
        .find(|key| !WHO.contains(&key.as_str()) && !allowed.contains(&key.as_str()))
        .map_or(Ok(()), |key| Err(format!("the field `{key}`")))
}

/// A pull, `{"signal": "pull", "by", "as", "seat", "turn", "fetch"}`, in the kernel's words: made
/// as the agent's seat `as` names, at the seat `seat` names, which is `as` where it names none.
fn pull(space: &Kernel, step: &Map<String, Value>) -> Result<Pull, String> {
    beyond(step, &["seat", "turn", "fetch"])?;
    let seat = step
        .get("as")
        .and_then(|seat| spell::seat(seat, &space.start.space))
        .ok_or_else(|| "a pull made as no seat".to_owned())?;
    let at = match step.get("seat") {
        Some(at) => spell::seat(at, &space.start.space)
            .ok_or_else(|| "a pull at what is no seat".to_owned())?,
        None => seat.clone(),
    };
    let turn = step
        .get("turn")
        .and_then(Value::as_str)
        .ok_or_else(|| "a pull that names no turn".to_owned())?;
    let fetch = step
        .get("fetch")
        .and_then(Value::as_array)
        .ok_or_else(|| "a pull that fetches no list".to_owned())?
        .iter()
        .map(|id| id.as_str().map(|id| Id(id.to_owned())))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "a fetch of what is no id".to_owned())?;
    Ok(Pull {
        credential: by(step),
        seat,
        at,
        turn: Name(turn.to_owned()),
        fetch,
    })
}

/// A cursor shown through a task, `{"signal": "cursor", "by", "shown": <task>}`, in the kernel's
/// words.
fn show(step: &Map<String, Value>) -> Result<Show, String> {
    beyond(step, &["shown"])?;
    let task = step
        .get("shown")
        .and_then(Value::as_str)
        .ok_or_else(|| "a cursor shown through no task".to_owned())?;
    Ok(Show {
        credential: by(step),
        task: Id(task.to_owned()),
    })
}

/// A cursor for what came back, `{"signal": "news", "by", "as", "mark"}`, in the kernel's words:
/// made as the seat `as` names, whose news `mark` is of, where it is a mark of that seat's.
fn through(space: &Kernel, step: &Map<String, Value>) -> Result<Through, String> {
    beyond(step, &["mark"])?;
    let seat = (step.get("as"))
        .and_then(|seat| spell::seat(seat, &space.start.space))
        .ok_or_else(|| "a cursor for what came back made as no seat".to_owned())?;
    let mark = (step.get("mark").and_then(Value::as_str))
        .ok_or_else(|| "a cursor for what came back that gives no mark".to_owned())?;
    let mark = observe::news::read(&seat, mark);
    Ok(Through {
        credential: by(step),
        seat,
        mark,
    })
}

/// The credential of the signal's maker.
fn by(step: &Map<String, Value>) -> Credential {
    Credential(
        step.get("by")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    )
}

/// A heartbeat, `{"signal": "heartbeat", "by", "hold"}`, in the kernel's words.
fn heartbeat(step: &Map<String, Value>) -> Result<Heartbeat, String> {
    let field = |key: &str| step.get(key).and_then(Value::as_str).map(str::to_owned);
    let (Some(by), Some(hold)) = (field("by"), field("hold")) else {
        return Err("a heartbeat that names no principal or hold".to_owned());
    };
    Ok(Heartbeat {
        credential: Credential(by),
        hold: Id(hold),
    })
}

#[cfg(test)]
mod tests;
