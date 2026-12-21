// SPDX-License-Identifier: Apache-2.0
//! What the read of a gated act offers next: for a plan that waits, its apply, by the digest of the
//! form the read shows, made here (§5). That digest, not the one the read states beside the form,
//! is offered, so that what is applied is what was read: were the plane ever to state another, its
//! own refusal of the apply, `plan_digest`, would say so. A plan that passed, expired or ended is
//! offered nothing, its `state` and, once ended, its `ending` saying why.

use serde_json::Value;
use wire::{GatedSeen, GatedState, NextAction, Open, Text};

use crate::{Error, shell};

/// Why the read of a plan that waits offers its apply.
const APPLY: &str = "Apply the plan, sending what it holds as this read shows it";

/// Returns what the read of a gated act, `gated` as it is seen, offers: the apply of the digest of
/// its plan's form, where it is a plan that waits; nothing for any other.
///
/// # Errors
///
/// [`Error`] where the form cannot be hashed, or a next action is no text, a fault of the program.
pub(super) fn applies(gated: Option<&Value>) -> Result<Vec<NextAction>, Error> {
    let seen = gated.and_then(|gated| serde_json::from_value::<GatedSeen>(gated.clone()).ok());
    let Some(GatedSeen {
        state: Open::Known(GatedState::Waiting),
        plan: Some(plan),
        ..
    }) = seen
    else {
        return Ok(Vec::new());
    };
    let Some(form) = plan.form else {
        return Ok(Vec::new());
    };
    let digest = form.digest()?;
    let line = shell::line(["apply", digest.as_str()]);
    Ok(vec![NextAction::new(Text::new(&line)?, Text::new(APPLY)?)])
}
