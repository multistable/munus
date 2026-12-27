// SPDX-License-Identifier: Apache-2.0
//! The leaf `apply`: applies a plan of the session's seat by its digest, so that what the plan
//! holds is sent (§5). A pass that holds is answered with its receipt, and offers what `waits`
//! makes of it: the wait on the one task it opened, or the read now of the message whose copies it
//! opened. A pass that failed sent nothing: the plane admits the apply and ends the plan, its
//! receipt saying how, as `ended`. The leaf answers that as the refusal a second apply is told,
//! `plan_ended`, with the failed check's values, and offers the read of the gated act the plan
//! waited as, which shows the form to make it again; or, where a rate or burst line failed it, the
//! making of the plan again, whose answer says when that line admits it. `again` answers it the
//! same. The server's own `plan_ended`, at a later apply, offers what the same function offers of
//! its `state` with no read: the making again, save for a plan that passed.

use serde_json::{Map, Value, json};
use wire::{Digest, Leaf, NextAction, Plan, Reason, Refusal, Text};

use super::super::act::acted_as;
use super::super::file::AsSeat;
use super::super::made::{APPLY, apply};
use super::super::{Stopped, receipted_then};
use super::{Declared, listed, waits};
use crate::bound::{ARGUMENT, cut};
use crate::{Error, Ran, Tree};

/// A plan's digest in the leaf's examples.
const EXAMPLE: &str = "sha256:cf828983a068fe8689526106cac36a8d43635bdd697ddd35d6a6bbac590e75d4";

/// The digest whose apply the census's plane loses the answer of.
const LOST: &str = "sha256:1111111111111111111111111111111111111111111111111111111111111111";

/// The digest whose apply the census's plane never hears, as at no server.
const GONE: &str = "sha256:2222222222222222222222222222222222222222222222222222222222222222";

/// What a plan's digest is, as a refusal of another word says it is expected.
const EXPECTED: &str = "a plan's digest: `sha256:` and 64 lower-case hexadecimal digits";

/// Returns `apply`'s declaration.
pub(super) fn apply_leaf() -> Declared {
    let line = |rest: &str| format!("munus apply {EXAMPLE}{rest}");
    let plan = json!({
        "description": "The plan's digest, `sha256:` and 64 lower-case hexadecimal digits, as the read of its gated act offers it.",
        "type": "string",
        "minLength": 1,
        "maxLength": ARGUMENT
    });
    Declared {
        path: "apply",
        summary: "Applies a plan of the session's seat by its digest, as `munus read gated` offers it, so that what the plan holds is sent.",
        template: APPLY.to_owned(),
        options: Map::from_iter([("plan".to_owned(), plan)]),
        required: &["plan"],
        examples: vec![line("")],
        refusing: vec![
            (Reason::Unsure, format!("munus apply {LOST}")),
            (Reason::NotRunning, format!("munus apply {GONE}")),
            (Reason::InvalidValue, "munus apply sha256:cf82".to_owned()),
            (Reason::InvalidUsage, line(&format!(" {LOST}"))),
            (Reason::UnknownOption, line(" --text ready")),
        ],
        relayed: &[Reason::PlanDigest, Reason::PlanEnded, Reason::Pair],
        resolve: digest_of,
        run: run_apply,
    }
}

/// Reads the one word after the path as the plan's digest, refused `invalid_value` where it is no
/// digest of a plan as the wire writes one.
fn digest_of(leaf: &Leaf, words: &[&str]) -> Result<Map<String, Value>, Box<Refusal>> {
    let [word] = words else {
        return Err(Box::new(Refusal::invalid_usage(&leaf.template)));
    };
    if Digest::<Plan>::new(word).is_err() {
        let refused = (
            Text::new("<plan>"),
            Text::new(&cut(word)),
            Text::new(EXPECTED),
        );
        if let (Ok(option), Ok(value), Ok(expected)) = refused {
            return Err(Box::new(Refusal::invalid_value(&option, &value, &expected)));
        }
    }
    Ok(Map::from_iter([("plan".to_owned(), Value::from(*word))]))
}

/// Runs `apply`, and answers it as [`answered`] says.
fn run_apply(tree: &Tree, args: Map<String, Value>) -> Ran {
    let came = acted_as(tree.world(), "apply", &args, apply);
    let made = came.as_ref().map_or(AsSeat::Another, |(_, made)| *made);
    answered("apply", args, came.map(|(receipt, _)| receipt), made)
}

/// Returns what the leaf at `path` ran to with `args` once an apply came to `came`: where its
/// receipt says its plan `ended`, the refusal [`ended`] makes of it; else its receipt, offering what
/// [`waits::waits`] makes of it as of a send to a list, made as the seat `made` says, or what
/// stopped it.
pub(in crate::session) fn answered(
    path: &str,
    args: Map<String, Value>,
    came: Result<wire::Receipt, Stopped>,
    made: AsSeat,
) -> Ran {
    if let Ok(receipt) = &came
        && let Some((refusal, next)) = ended(receipt)?
    {
        return Ok(crate::answer::followed(Some(args), refusal, next));
    }
    receipted_then(path, args, came, |receipt| {
        waits::waits(receipt, listed::Stated::List, made)
    })
}

/// Returns the refusal that the receipt of an apply whose plan's pass failed is answered with,
/// `plan_ended` as its `ended` says, with what [`waits::after_ended`] offers after it; none for any
/// other receipt.
///
/// # Errors
///
/// [`Error`] where a next action is no text, a fault of the program.
pub(in crate::session) fn ended(
    receipt: &wire::Receipt,
) -> Result<Option<(Refusal, Vec<NextAction>)>, Error> {
    let Some(ended) = &receipt.ended else {
        return Ok(None);
    };
    let next = waits::after_ended(Some(ended.gated.as_str()), ended.ending.as_str())?;
    Ok(Some((
        Refusal::plan_ended_as(&ended.ending, &ended.details),
        next,
    )))
}
