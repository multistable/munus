// SPDX-License-Identifier: Apache-2.0
//! A `send` as its `declared` states it: the seat it is to, what it is about, the name it gives
//! its conversation, its deadline, the task it names as its parent, whether it is a plan and when
//! that plan expires, the time to reply by and the turn it names.

use kernel::acts::Stated;
use kernel::saying::parent::Said as Turned;
use kernel::saying::send::{Addressed, Send, Topic};
use kernel::shape::ledger::{Digest, Id, Name};
use serde_json::Value;
use wire::Act;

use super::{Said, seat_of};
use crate::machine::Failed;

/// Reads what a `send` is about (§4.3): a task or a message, by the pair of its kind and its id; and
/// with `joins`, a task it may only join, which only `true` says, so that one meaning has one form.
fn topic(said: &Said<'_>) -> Result<Option<Topic>, Failed> {
    let joins = yes(said, "joins")?;
    let named = match said.value("about") {
        None if joins => return Err(said.unread()),
        None => return Ok(None),
        Some(named) => named.as_array().map(Vec::as_slice),
    };
    let Some([Value::String(kind), Value::String(id)]) = named else {
        return Err(said.unread());
    };
    let id = Id(id.clone());
    match (kind.as_str(), joins) {
        ("task", true) => Ok(Some(Topic::Joins(id))),
        ("task", false) => Ok(Some(Topic::Task(id))),
        ("message", false) => Ok(Some(Topic::Message(id))),
        _ => Err(said.unread()),
    }
}

/// Reads whether a `send` states the pair `name`, which only `true` says, so that one meaning has
/// one form: false where it does not state it.
fn yes(said: &Said<'_>, name: &str) -> Result<bool, Failed> {
    match said.value(name) {
        None => Ok(false),
        Some(Value::Bool(true)) => Ok(true),
        Some(_) => Err(said.unread()),
    }
}

/// Reads the parent a `send` names, one of the tasks its turn fetched (§10), by the pair of `task`
/// and its id. Whether its turn fetched it, and whether it names a turn at all, is for §10's table
/// to say, so that each is refused by its own reason.
fn parent(said: &Said<'_>) -> Result<Option<Id>, Failed> {
    let named = match said.value("parent") {
        None => return Ok(None),
        Some(named) => named.as_array().map(Vec::as_slice),
    };
    match named {
        Some([Value::String(kind), Value::String(id)]) if kind == "task" => {
            Ok(Some(Id(id.clone())))
        }
        _ => Err(said.unread()),
    }
}

/// Reads the name a `send` gives its conversation, of [`Act::CONTEXT`] characters at most.
fn context(said: &Said<'_>) -> Result<Option<Name>, Failed> {
    match said.text("context")? {
        None => Ok(None),
        Some(name) if (1..=Act::CONTEXT).contains(&name.chars().count()) => {
            Ok(Some(Name(name.to_owned())))
        }
        Some(_) => Err(said.unread()),
    }
}

/// Reads a `send` to one seat, or to the seats of a selection, its list stated in the seat's place
/// (§4.7): the digest of its content, which it carries, what it is about, the
/// name it gives its conversation, the deadline, the task it names as its parent, whether it is a
/// plan, which `true` alone says, and when that plan expires (§5), the time to reply by and the
/// turn it states. What one part leaves no meaning to is no form it reads, so that nothing a sender
/// states is dropped unsaid: a name for the conversation beside a fact, whose thread it is in; a
/// deadline or a parent on a send that only joins, which opens no task to end or to make under one;
/// a time to reply by on one that joins no task; an expiry on a send that is no plan, which waits
/// for nothing.
pub(super) fn send(said: &Said<'_>) -> Result<Stated, Failed> {
    let pairs = [
        "about", "context", "deadline", "expires", "joins", "parent", "plan", "reply_by", "turn",
    ];
    let one = match (said.shaped(0..=1, &pairs)?, &said.list) {
        ([to], None) => Some(*to),
        ([], Some(_)) => None,
        _ => return Err(said.unread()),
    };
    let (about, conversation) = (topic(said)?, context(said)?);
    let (deadline, reply_by) = (said.time("deadline")?, said.time("reply_by")?);
    let (parent, plan) = (parent(said)?, yes(said, "plan")?);
    let expires = said.time("expires")?;
    if expires.is_some() && !plan {
        return Err(said.unread());
    }
    let meant = match &about {
        None => reply_by.is_none(),
        Some(Topic::Joins(_)) => conversation.is_none() && deadline.is_none() && parent.is_none(),
        Some(Topic::Task(_)) => conversation.is_none(),
        Some(Topic::Fact(_) | Topic::Message(_)) => conversation.is_none() && reply_by.is_none(),
    };
    if !meant {
        return Err(said.unread());
    }
    let Some(content) = said.content else {
        return Err(said.unread());
    };
    let digest = content.digest().map_err(|_| said.unread())?;
    let turn = said.text("turn")?.map(|turn| match turn {
        "none" => Turned::None,
        named => Turned::Turn(Name(named.to_owned())),
    });
    Ok(Stated::Send(Send {
        to: addressed(said, one)?,
        content: Digest(digest.as_str().to_owned()),
        deadline,
        expires,
        budget: Vec::new(),
        turn,
        parent,
        about,
        context: conversation,
        reply_by,
        copies: 1,
        set: None,
        wake: said.wake,
        plan,
    }))
}

/// Returns whom a send is to: the one seat it states, or, where it states none, each seat of the
/// list it states in its place, in its order.
fn addressed(said: &Said<'_>, one: Option<&str>) -> Result<Addressed, Failed> {
    match one {
        Some(seat) => Ok(Addressed::Seat(seat_of(said, seat)?)),
        None => (said.list.iter().flatten())
            .map(|seat| seat_of(said, seat))
            .collect::<Result<_, _>>()
            .map(Addressed::Selection),
    }
}
