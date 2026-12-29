// SPDX-License-Identifier: Apache-2.0
//! The kit's steps at a door (§8.4): a door opened, `{"do": "door", "by", "registration", "push",
//! "wait", "at_once"}`, and a card, `{"do": "card", "by", "registration", …}`, each heard as a
//! signal by the kernel's deciders of them (`door::open`); a door's reply to a hand, `{"do":
//! "reply", "door", "task", "answer"}`, decided by the kernel's decider of a reply
//! (`door::reply`); and a door's reply to a wake, `{"do": "reply", "door", "wake", "answer"}`,
//! whose `ok` the kernel's decider of one decides (`door::woke`). A reply that is none of the three
//! is no reply, which the kernel hears as one that says nothing; a reply to a wake other than `ok`
//! decides nothing, and the kernel is not asked. A call that could not be made (`unsent`), a card's
//! wake cost, a card that says arrivals wake what runs at its door and that it may not be woken,
//! which the kernel's card cannot say, and a field the step's form does not give are not built, in
//! the step's own words. The kit's door names no address: the driver gives it an empty one.

use kernel::doors::open::{Describe, Open};
use kernel::doors::reply::Receive;
use kernel::doors::woke::Woken;
use kernel::ledger;
use kernel::ledger::state::State;
use kernel::seats::door::{Carding, Opening, Replying, Woke};
use kernel::shape::ask::Decider;
use kernel::shape::hand::{Carries, Reply};
use kernel::shape::heard::Replied;
use kernel::shape::ledger::{Id, Name, Time};
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Card, Waking};
use serde_json::{Map, Value};

use crate::driver::{Built, Fault, Observation};
use crate::kernel::{Kernel, answer, converse, observe, signal};

/// Takes a step at a door; none for any other step.
///
/// # Errors
///
/// A [`Fault`] where a decider's answers do not fit together, or its outcome cannot be spelled.
pub fn step(
    space: &Kernel,
    step: &Map<String, Value>,
) -> Option<Result<Built<(Kernel, Observation)>, Fault>> {
    let what = step.get("do").and_then(Value::as_str)?;
    Some(match what {
        "door" => match opening(step) {
            Ok(opening) => signal::heard::<Open>(space, &opening, "door"),
            Err(what) => Ok(Built::NotBuilt(format!("door: {what}"))),
        },
        "card" => match carding(step) {
            Ok(carding) => signal::heard::<Describe>(space, &carding, "card"),
            Err(what) => Ok(Built::NotBuilt(format!("card: {what}"))),
        },
        "reply" if step.contains_key("wake") => match waking(step, &space.state) {
            Ok(Some(woke)) => replied::<Woken>(space, &woke),
            Ok(None) => Ok(Built::Answered((space.clone(), observe::nothing()))),
            Err(what) => Ok(Built::NotBuilt(format!("reply: {what}"))),
        },
        "reply" => match replying(step, &space.state) {
            Ok(replying) => replied::<Receive>(space, &replying),
            Err(what) => Ok(Built::NotBuilt(format!("reply: {what}"))),
        },
        "unsent" => Ok(Built::NotBuilt(
            "unsent: a call that could not be made, which only a push charges".to_owned(),
        )),
        _ => return None,
    })
}

/// Returns the space a door's reply leaves and its observation, as `D` decides it: a reply to a
/// hand, or an `ok` to a wake.
fn replied<D: Decider<Output = Replied>>(
    space: &Kernel,
    happened: &D::Happened,
) -> Result<Built<(Kernel, Observation)>, Fault> {
    let mut handed = answer::Handed::new();
    let replied = match converse::<D>(happened, space, &mut handed)? {
        Built::Answered(replied) => replied,
        Built::NotBuilt(what) => return Ok(Built::NotBuilt(format!("reply: {what}"))),
    };
    let observed = observe::replied(&replied, &space.state)?;
    let mut space = space.clone();
    space.state = ledger::replied(space.state, &replied);
    Ok(Built::Answered((space, observed)))
}

/// The fields of a step at a door that say what it is and who made it.
const WHO: [&str; 3] = ["do", "by", "registration"];

/// Returns `Err` naming the first field of `step` beyond `allowed`.
fn beyond(step: &Map<String, Value>, who: &[&str], allowed: &[&str]) -> Result<(), String> {
    step.keys()
        .find(|key| !who.contains(&key.as_str()) && !allowed.contains(&key.as_str()))
        .map_or(Ok(()), |key| Err(format!("the field `{key}`")))
}

/// The text of the field `key` of `step`.
fn text(step: &Map<String, Value>, key: &str) -> Result<String, String> {
    step.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("a step that names no `{key}`"))
}

/// Whether the field `key` of `step` is true; false where it is absent.
fn flag(step: &Map<String, Value>, key: &str) -> Result<bool, String> {
    match step.get(key) {
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| format!("the field `{key}`, which is no flag")),
    }
}

/// The number of the field `key` of `step`, where it gives one.
fn number(step: &Map<String, Value>, key: &str) -> Result<Option<u64>, String> {
    match step.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("the field `{key}`, which is no number")),
    }
}

/// A door opened, in the kernel's words.
///
/// # Errors
///
/// The words of what is not built, where the step names a field its form does not give, or a
/// field is not of its kind.
pub fn opening(step: &Map<String, Value>) -> Result<Opening, String> {
    beyond(step, &WHO, &["push", "wait", "at_once"])?;
    let at_once = match number(step, "at_once")? {
        None => None,
        Some(n) => Some(u32::try_from(n).map_err(|_| "a number at once past 2^32".to_owned())?),
    };
    Ok(Opening {
        credential: Credential(text(step, "by")?),
        registration: Id(text(step, "registration")?),
        address: Name(String::new()),
        carries: if flag(step, "push")? {
            Carries::Push
        } else {
            Carries::Bell
        },
        wait: number(step, "wait")?.map(Time),
        at_once,
    })
}

/// A card, in the kernel's words.
///
/// # Errors
///
/// As [`opening`].
pub fn carding(step: &Map<String, Value>) -> Result<Carding, String> {
    beyond(
        step,
        &WHO,
        &["wakeable", "arrivals_wake", "repeat_safe", "wait"],
    )?;
    let waking = match (flag(step, "wakeable")?, flag(step, "arrivals_wake")?) {
        (true, true) => Waking::OnArrival,
        (true, false) => Waking::WhenAsked,
        (false, false) => Waking::Not,
        (false, true) => {
            return Err(
                "a card that says arrivals wake its door and that it may not be woken, \
                        which the kernel's card cannot say"
                    .to_owned(),
            );
        }
    };
    Ok(Carding {
        credential: Credential(text(step, "by")?),
        registration: Id(text(step, "registration")?),
        card: Card {
            repeat_safe: flag(step, "repeat_safe")?,
            shared_state: false,
            wait: number(step, "wait")?.map(Time),
            waking,
        },
    })
}

/// A door's reply to a wake, in the kernel's words: its `ok`, at the address whose last call in
/// `state` names the wake; none for any other answer, or where none does, which decides nothing.
///
/// # Errors
///
/// As [`opening`].
pub fn waking(step: &Map<String, Value>, state: &State) -> Result<Option<Woke>, String> {
    beyond(step, &["do"], &["door", "wake", "answer"])?;
    let (door, of) = (Id(text(step, "door")?), Id(text(step, "wake")?));
    let made = (state.facts.values().filter_map(kernel::rules::wakes::of))
        .filter_map(|wakes| Some((wakes.to.clone(), wakes.called.as_ref()?)))
        .find(|(_, called)| called.of == of);
    let ok = step.get("answer").and_then(Value::as_str) == Some("ok");
    Ok(made.filter(|_| ok).map(|(to, called)| Woke {
        door,
        to,
        call: called.id.clone(),
    }))
}

/// A door's reply to a hand, in the kernel's words: `taken`, `refused` or `gone`, and any other
/// answer none. A vector names the door and the task, and its reply answers the hand of that task
/// outstanding at that door in `state`; where none is, it names no hand's id, and answers none.
///
/// # Errors
///
/// As [`opening`].
pub fn replying(step: &Map<String, Value>, state: &State) -> Result<Replying, String> {
    beyond(step, &["do"], &["door", "task", "answer"])?;
    let answer = match step.get("answer").and_then(Value::as_str) {
        Some("taken") => Some(Reply::Taken),
        Some("refused") => Some(Reply::Refused),
        Some("gone") => Some(Reply::Gone),
        Some(_) | None => None,
    };
    let door = Id(text(step, "door")?);
    let task = Id(text(step, "task")?);
    let hand = (state.hands.get(&door).into_iter())
        .flat_map(|hands| hands.outstanding.iter())
        .find(|hand| hand.task == task)
        .map_or_else(|| Id(String::new()), |hand| hand.id.clone());
    Ok(Replying {
        door,
        hand,
        task,
        answer,
    })
}
