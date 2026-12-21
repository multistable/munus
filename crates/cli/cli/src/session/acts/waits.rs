// SPDX-License-Identifier: Apache-2.0
//! What a send offers next, by what its receipt names: the wait on its one task, or the read now
//! of its message where it stated a list (§4.7).

use wire::{FactKind, NextAction, Open, Text};

use super::listed;
use crate::bound::ARGUMENT;
use crate::{Error, shell};

/// Returns what a send whose receipt is `receipt` offers next, by what it names, where that id is a
/// word a line takes: the wait on the task it names, whatever the send stated; or, where it names a
/// message and the send stated a list (`stated`), the root of the list's copies, the read now of
/// what became of each address (§4.7), as long a line for a thousand addresses as for two. A
/// message that joined a task is the root of nothing, and is offered nothing; nor is the act's own
/// `id`, which no wait takes.
pub(super) fn waits(
    receipt: &wire::Receipt,
    stated: listed::Stated,
) -> Result<Vec<NextAction>, Error> {
    let named = |kind| -> Vec<&str> {
        (receipt.opened.iter())
            .filter(|opened| opened.kind == Open::Known(kind))
            .map(|opened| opened.fact.as_str())
            .collect()
    };
    let (id, more, why): (&str, &[&str], _) = if let [task] = named(FactKind::Task)[..] {
        (
            task,
            &[],
            "Wait until the task has ended, and read its answer",
        )
    } else if let (listed::Stated::List, &[message]) = (stated, &named(FactKind::Message)[..]) {
        let why = "Read now what became of each address, and where its task stands";
        (message, &["--seconds", "0"], why)
    } else {
        return Ok(Vec::new());
    };
    if id.chars().count() > ARGUMENT {
        return Ok(Vec::new());
    }
    let line = shell::line([&["wait", id][..], more].concat());
    Ok(vec![NextAction::new(Text::new(&line)?, Text::new(why)?)])
}
