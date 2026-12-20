// SPDX-License-Identifier: Apache-2.0
//! The kit's `send` in the kernel's words: to one seat, or to a selection as the list of its seats,
//! about a fact or about nothing, with a time to reply by or none, of one copy or of the copies it
//! states, under the line it states or none, the budget it gives, whether it asks for a wake, and
//! whether it is a plan.

use kernel::acts::Stated;
use kernel::saying::parent::Said;
use kernel::saying::send::{Addressed, Closing, Send, Topic};
use kernel::shape::ledger::{Amount, Digest, Meter, Name, Space, Time};
use kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use serde_json::{Map, Value};

use super::{beyond, gated, id, seat};
use crate::names::canonical;

/// A `send` to one seat or to a selection, about a fact or about nothing, with a time to reply by
/// or none, of one copy or of the copies it states; the gate it states is the rules' answer,
/// spelled by [`gated::gate`].
pub fn send(step: &Map<String, Value>, space: &Space) -> Result<Stated, String> {
    beyond(
        step,
        &[
            "to", "content", "deadline", "capacity", "budget", "turn", "parent", "gate", "expires",
            "about", "reply_by", "copies", "line", "rest", "default", "wake", "plan",
        ],
    )?;
    let to = step
        .get("to")
        .and_then(|value| addressed(value, space))
        .ok_or_else(|| "a send to no seat and no list of seats".to_owned())?;
    let content = step
        .get("content")
        .map(canonical)
        .ok_or_else(|| "a send with no content".to_owned())?;
    let deadline = match step.get("deadline") {
        None => None,
        Some(value) => Some(Time(
            value
                .as_u64()
                .ok_or_else(|| format!("the deadline `{value}`"))?,
        )),
    };
    Ok(Stated::Send(Send {
        to,
        content: Digest(content),
        deadline,
        expires: gated::expires(step)?,
        budget: match step.get("budget") {
            None => Vec::new(),
            Some(value) => budget(value).ok_or_else(|| format!("the budget `{value}`"))?,
        },
        turn: turn(step)?,
        parent: step.get("parent").map(id).transpose()?,
        about: step.get("about").map(id).transpose()?.map(Topic::Fact),
        context: None,
        reply_by: match step.get("reply_by") {
            None => None,
            Some(value) => Some(Time(
                value
                    .as_u64()
                    .ok_or_else(|| format!("the time to reply by `{value}`"))?,
            )),
        },
        copies: match step.get("copies") {
            None => 1,
            Some(value) => value
                .as_u64()
                .and_then(|copies| u32::try_from(copies).ok())
                .ok_or_else(|| format!("the copies `{value}`"))?,
        },
        set: closing(step)?,
        wake: match step.get("wake") {
            None => false,
            Some(value) => value
                .as_bool()
                .ok_or_else(|| format!("the wake `{value}`"))?,
        },
        plan: match step.get("plan") {
            None => false,
            Some(value) => value
                .as_bool()
                .ok_or_else(|| format!("the plan `{value}`"))?,
        },
    }))
}

/// How a send's copies close as a set, where its step states a `line`: the line, `{"k_of_n": k}`,
/// `one`, `majority`, `all` or `none`; its `rest`, `cancel` by default or `detach`; and its
/// `default`, `stop` by default, `proceed` or `escalate` (§4.7). A `rest` or a `default` with no
/// line is not built.
pub fn closing(step: &Map<String, Value>) -> Result<Option<Closing>, String> {
    let Some(stated) = step.get("line") else {
        return match ["rest", "default"]
            .iter()
            .find(|key| step.contains_key(**key))
        {
            Some(key) => Err(format!("the field `{key}` with no line")),
            None => Ok(None),
        };
    };
    let line = match stated {
        Value::String(word) if word == "one" => ClosingRule::One,
        Value::String(word) if word == "majority" => ClosingRule::Majority,
        Value::String(word) if word == "all" => ClosingRule::All,
        Value::String(word) if word == "none" => ClosingRule::None,
        Value::Object(form) if form.len() == 1 => form
            .get("k_of_n")
            .and_then(Value::as_u64)
            .and_then(|k| u32::try_from(k).ok())
            .map(ClosingRule::KOfN)
            .ok_or_else(|| format!("the line `{stated}`"))?,
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Array(_)
        | Value::Object(_) => return Err(format!("the line `{stated}`")),
    };
    let rest = match step.get("rest").map(|value| (value, value.as_str())) {
        None | Some((_, Some("cancel"))) => Rest::Cancel,
        Some((_, Some("detach"))) => Rest::Detach,
        Some((value, _)) => return Err(format!("the rest `{value}`")),
    };
    let default = match step.get("default").map(|value| (value, value.as_str())) {
        None | Some((_, Some("stop"))) => SetDefault::Stop,
        Some((_, Some("proceed"))) => SetDefault::Proceed,
        Some((_, Some("escalate"))) => SetDefault::Escalate,
        Some((value, _)) => return Err(format!("the default `{value}`")),
    };
    Ok(Some(Closing {
        line,
        rest,
        default,
    }))
}

/// Whom a send's step is to: one seat as `<role>/<point>`, or a selection as a list of them, in
/// its order; none for any other value.
fn addressed(value: &Value, space: &Space) -> Option<Addressed> {
    match value {
        Value::Array(seats) => seats
            .iter()
            .map(|one| seat(one, space))
            .collect::<Option<Vec<_>>>()
            .map(Addressed::Selection),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            seat(value, space).map(Addressed::Seat)
        }
    }
}

/// A send's budget: an object of each meter's name and the amount it gives, in its order.
pub fn budget(value: &Value) -> Option<Vec<(Meter, Amount)>> {
    value
        .as_object()?
        .iter()
        .map(|(named, amount)| Some((Meter(Name(named.clone())), Amount(amount.as_i64()?))))
        .collect()
}

/// What a step said of its turn, where it said anything: a turn by its name, or `none` (§10).
pub fn turn(step: &Map<String, Value>) -> Result<Option<Said>, String> {
    match step.get("turn") {
        None => Ok(None),
        Some(Value::String(turn)) if turn == "none" => Ok(Some(Said::None)),
        Some(Value::String(turn)) => Ok(Some(Said::Turn(Name(turn.clone())))),
        Some(turn) => Err(format!("the turn `{turn}`")),
    }
}
