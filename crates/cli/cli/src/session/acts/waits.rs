// SPDX-License-Identifier: Apache-2.0
//! What a send offers next, by what its receipt names: the wait on its one task, the read now of
//! its message where it stated a list (§4.7), or, for a plan, the read of the gated act it waits as
//! (§5). An apply offers what a send to a list does. The read now of a message and the read of a
//! gated act are made here alone, for a send, an apply, `again` of either and the read of a task
//! its reader sent, so that their words cannot drift.

use serde_json::Value;
use wire::{FactKind, NextAction, Open, Text};

use super::listed;
use crate::bound::ARGUMENT;
use crate::{Error, shell};

/// Returns what a send whose receipt is `receipt` offers next, by what it names, where that id is a
/// word a line takes: for a plan, the read of the gated act it waits as, and not yet its apply
/// ([`read_gated`]); the wait on the task it names, whatever the send stated; or, where it names a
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
    if let (Some(_), [gated]) = (&receipt.plan, &named(FactKind::GatedAct)[..]) {
        return read_gated(gated, PLANNED);
    }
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
/// send or the apply offered ([`waits`]), where the act is one; nothing for any other act, whose
/// leaf offers what it came too late to.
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
        (Some("apply"), Some(_)) => waits(receipt, listed::Stated::List),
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

/// Why a plan's answer offers the read of its gated act, and not its apply (§5).
pub(in crate::session) const PLANNED: &str = "Read what the plan holds before you apply it";

/// Why an apply whose plan's pass failed offers the read of the plan's gated act.
pub(in crate::session) const ENDED: &str =
    "Read how the plan ended and what it held, to make it again once that is fixed";

/// Why an apply whose plan's pass a rate or burst line failed offers to make the plan again: nothing
/// in it is to be fixed, and the time its line next admits it is the making's to say (§5; §6.7).
pub(in crate::session) const MADE_AGAIN: &str = "Make the plan again with `--plan`: its making counts its list again, and is told when the line admits it, if it ever does";

/// Returns the one next action of an apply whose plan's pass failed by the check `ending`: where
/// a rate or burst line failed it, the making of a plan again, by the send's form and options;
/// else the read of the gated act `gated`, as [`read_gated`] offers it, `why` [`ENDED`].
///
/// # Errors
///
/// [`Error`] where a next action is no text, a fault of the program.
pub(in crate::session) fn after_ended(gated: &str, ending: &str) -> Result<Vec<NextAction>, Error> {
    if matches!(ending, "rate" | "burst") {
        let line = shell::line(["send", "--help"]);
        return Ok(vec![NextAction::new(
            Text::new(&line)?,
            Text::new(MADE_AGAIN)?,
        )]);
    }
    read_gated(gated, ENDED)
}

/// Returns the read of the gated act `gated`, where its id is a word a line takes, offered as `why`
/// says: by its id as the plane names it, one word of the line, quoted where a shell would read it
/// otherwise.
pub(in crate::session) fn read_gated(gated: &str, why: &str) -> Result<Vec<NextAction>, Error> {
    if gated.chars().count() > ARGUMENT {
        return Ok(Vec::new());
    }
    let line = shell::line(["read", "gated", gated]);
    Ok(vec![NextAction::new(Text::new(&line)?, Text::new(why)?)])
}
