// SPDX-License-Identifier: Apache-2.0
//! What a send offers next, by what its receipt names: the wait on its one task, or the read now
//! of its message where it stated a list (§4.7). The read now of a message is made here alone, for
//! a send, for `again` of a send and for the read of a task its reader sent, so that its words
//! cannot drift.

use serde_json::Value;
use wire::{FactKind, NextAction, Open, Text};

use super::listed;
use crate::bound::ARGUMENT;
use crate::{Error, shell};

/// Returns what a send whose receipt is `receipt` offers next, by what it names, where that id is a
/// word a line takes: the wait on the task it names, whatever the send stated; or, where it names a
/// message and the send stated a list (`stated`), the root of the list's copies, the read now of
/// what became of each address ([`read_now`]), as long a line for a thousand addresses as for two.
/// A message that joined a task is the root of nothing, and is offered nothing; nor is the act's
/// own `id`, which no wait takes.
pub(in crate::session) fn waits(
    receipt: &wire::Receipt,
    stated: listed::Stated,
) -> Result<Vec<NextAction>, Error> {
    let named = |kind| -> Vec<&str> {
        (receipt.opened.iter())
            .filter(|opened| opened.kind == Open::Known(kind))
            .map(|opened| opened.fact.as_str())
            .collect()
    };
    if let [task] = named(FactKind::Task)[..] {
        if task.chars().count() > ARGUMENT {
            return Ok(Vec::new());
        }
        let line = shell::line(["wait", task]);
        let why = "Wait until the task has ended, and read its answer";
        return Ok(vec![NextAction::new(Text::new(&line)?, Text::new(why)?)]);
    }
    match (stated, &named(FactKind::Message)[..]) {
        (listed::Stated::List, &[message]) => read_now(message),
        _ => Ok(Vec::new()),
    }
}

/// Returns what `again` of the act kept as `says` offers once it is answered `receipt`: what the
/// send offered ([`waits`]), where the act is a send; nothing for any other act, whose leaf offers
/// what it came too late to.
pub(in crate::session) fn again(
    receipt: &wire::Receipt,
    says: &str,
) -> Result<Vec<NextAction>, Error> {
    let says: Value = serde_json::from_str(says).unwrap_or_default();
    match (
        says.get("leaf").and_then(Value::as_str),
        says.get("args").and_then(Value::as_object),
    ) {
        (Some("send"), Some(args)) => waits(receipt, listed::Stated::of(args)),
        _ => Ok(Vec::new()),
    }
}

/// Returns the read now of what became of each address the message `message` was sent to, where
/// its id is a word a line takes: the wait that answers at once, listing each task the message
/// opened by its id, at its address, and where it stands.
pub(in crate::session) fn read_now(message: &str) -> Result<Vec<NextAction>, Error> {
    if message.chars().count() > ARGUMENT {
        return Ok(Vec::new());
    }
    let line = shell::line(["wait", message, "--seconds", "0"]);
    let why = "Read now what became of each address: its task, by its id, and where it stands";
    Ok(vec![NextAction::new(Text::new(&line)?, Text::new(why)?)])
}
