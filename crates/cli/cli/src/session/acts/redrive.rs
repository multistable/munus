// SPDX-License-Identifier: Apache-2.0
//! The leaf `redrive`: sends again a task that was set aside, shown to its holder three times with
//! no turn finished or given back twelve times, and starts both its counts again. It is an `assign`
//! of the task, the pair `task` alone. Made from the session at its key, as its seat under its
//! hold, as `cancel` is; or, with `--owner`, as the space's owner with no session, at the development
//! server or the served munus that its options name, as `rule` is, its options declared once for
//! both ([`super::super::owner::owning`]). The role's declarer and the space's owner may redrive;
//! the plane refuses anyone else `no_power`, a task none of them may see `no_such_fact`, and a task
//! that was not set aside `not_set_aside`.
//!
//! What follows a redrive from a session is the read of its task, whose id the receipt has
//! answered; as the owner, nothing; a refusal offers no line made of the task the caller named.

use serde_json::{Map, Value, json};
use wire::{Act, ActName, MadeAs, NextAction, Reason, Refusal, Text};

use super::super::act::acted;
use super::super::made::redrive;
use super::super::owner::owning;
use super::super::owner::rule::{answered_as_owner, as_owner};
use super::super::{Stopped, ran, read_of, receipted_then};
use super::{Declared, option, task_of};
use crate::bound::ARGUMENT;
use crate::{Error, Ran, Tree};

/// The leaf's path.
pub(crate) const PATH: &str = "redrive";

/// The leaf's template: the owner's options nested under `--owner`, which they need.
const TEMPLATE: &str = "munus redrive <task> [--owner <owner> [--data <data>] [--server <server>] [--port <port>] [--space <space>]]";

/// Why the read of a task sent again follows its redrive.
const SENT_AGAIN: &str =
    "Read the task sent again: it waits to be offered, its counts started afresh";

/// Returns `redrive`'s declaration: its lines from the session on `task-1`, `task-lost`, whose
/// answer the census's plane loses, and `task-gone`, at no server; and as the owner, at the
/// census's development server or at its served munus.
pub(super) fn redrive_leaf() -> Declared {
    let mut options: Map<String, Value> = std::iter::once(option(
        "task",
        "The task set aside that it sends again, its counts started afresh. It waits at its seat again, and the door that serves the seat is rung for it in its turn, whether or not a door had handed it before. A task whose question still stops its clock is rung only once its sender replies or its `reply_by` passes.",
        ARGUMENT,
    ))
    .collect();
    options.extend(owning());
    let owner = |rest: &str| format!("munus redrive task-1 --owner owner{rest}");
    Declared {
        path: PATH,
        summary: "Sends again a task that was set aside, and starts its counts again.",
        template: TEMPLATE.to_owned(),
        options,
        required: &["task"],
        examples: vec![
            "munus redrive task-1".to_owned(),
            owner(" --data data"),
            owner(" --server http://127.0.0.1:7117"),
        ],
        refusing: vec![
            (Reason::Unsure, "munus redrive task-lost".to_owned()),
            (Reason::NotRunning, "munus redrive task-gone".to_owned()),
            (Reason::NoServer, owner("")),
            (Reason::InvalidValue, owner(" --data data --port 0")),
            (
                Reason::UnknownOption,
                "munus redrive task-1 --text ready".to_owned(),
            ),
            (
                Reason::InvalidUsage,
                "munus redrive task-1 task-2".to_owned(),
            ),
            (
                Reason::InvalidUsage,
                "munus redrive task-1 --data data".to_owned(),
            ),
        ],
        relayed: &[Reason::NoSuchFact, Reason::NoPower, Reason::NotSetAside],
        resolve: task_of,
        run,
    }
}

/// Redrives the task `args` name and gives the act's receipt: as the space's owner where `--owner`
/// is given, as [`answered_as_owner`] answers it; else from the session at the world's key, the
/// read of the task following its receipt. An owner's option given without `--owner` is
/// `invalid_usage`, before anything is read.
fn run(tree: &Tree, args: Map<String, Value>) -> Ran {
    let task = args.get("task").and_then(Value::as_str).map(str::to_owned);
    if let Some(owner) = args.get("owner").and_then(Value::as_str).map(str::to_owned) {
        let came = as_owner(tree.world(), &args, (PATH, TEMPLATE), |id| {
            let mut act = Act::new(id, ActName::Assign, MadeAs::Owner);
            act.declared = task.iter().map(|task| json!(["task", task])).collect();
            act
        });
        return answered_as_owner(PATH, args, came, &owner);
    }
    if owning().keys().any(|name| args.contains_key(name)) {
        let usage = Refusal::invalid_usage(&Text::new(TEMPLATE)?);
        return ran(
            PATH,
            args,
            Err(Stopped::Refused(Box::new(usage))),
            Vec::new(),
        );
    }
    let came = acted(tree.world(), PATH, &args, redrive);
    receipted_then(PATH, args, came, |_| {
        Ok(after(task.as_deref())?.into_iter().collect())
    })
}

/// Returns what follows a redrive of `task` from a session that its receipt answered: the read of
/// the task, which the receipt has shown the plane found and its seat may see.
///
/// # Errors
///
/// [`Error`] where the line is one no next action can be, a fault of the program.
pub(in crate::session) fn after(task: Option<&str>) -> Result<Option<NextAction>, Error> {
    read_of(task, SENT_AGAIN)
}
