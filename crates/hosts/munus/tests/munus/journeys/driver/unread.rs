// SPDX-License-Identifier: Apache-2.0
//! What the wire answers that the kit does not read, kept by the paired driver and the driver
//! through a running munus, call by call, so that the scoreboard compares it across the tiers as
//! it compares the rest: each cursor's kept position and each act's outcome. A journey reads a cursor
//! as done and a receipt as its task, so a server that answered either otherwise would leave every
//! journey's outcome as it was.

use std::collections::BTreeMap;

use kit::journey::Came;
use kit::scoreboard::Run;
use wire::Receipt;

/// One answer of a call that the kit does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// What a cursor answered: the position munus holds, where it holds one.
    Kept(Option<u64>),
    /// What an act's receipt says came of it, as the wire writes it, where it says.
    Outcome(Option<String>),
}

impl Unread {
    /// The outcome `receipt` says, as the wire writes it.
    pub fn outcome(receipt: &Receipt) -> Self {
        let outcome = (receipt.outcome.as_ref())
            .and_then(|outcome| serde_json::to_value(outcome).ok())
            .map(|outcome| {
                outcome
                    .as_str()
                    .map_or_else(|| outcome.to_string(), str::to_owned)
            });
        Self::Outcome(outcome)
    }
}

/// Each run through a running munus whose unread answers differ from those of the same run in
/// process, which `in_process` holds by the name `named` gives the run, in words: they must be the
/// same where the run through a running munus held, and those it gave up to its stop where it did
/// not.
pub fn differ(
    in_process: &BTreeMap<String, Vec<Unread>>,
    through: &[(Run, Vec<Unread>)],
    named: impl Fn(&Run) -> String,
) -> Vec<String> {
    let mut differ = Vec::new();
    for (run, over) in through {
        let name = named(run);
        let inside = in_process.get(&name).map_or(&[][..], Vec::as_slice);
        let same = if run.came == Came::Held {
            inside == over.as_slice()
        } else {
            inside.starts_with(over)
        };
        if !same {
            differ.push(format!(
                "{name}: in process {inside:?}, through a running munus {over:?}"
            ));
        }
    }
    differ
}
