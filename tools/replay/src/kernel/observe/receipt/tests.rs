// SPDX-License-Identifier: Apache-2.0
//! How a verdict's answer to its author is written in the kit's words: a plan's, beside an act's.

use kernel::shape::ledger::{Digest, Generation, Id, Outcome};
use kernel::shape::machine::{Planned, Receipt, Referred};
use serde_json::json;

use super::said;

/// A plan's answer is written as what it holds, its digest, its count, its epoch and its
/// selection's digest, with no `ref` and no outcome; an act's names what it refers to and its
/// outcome.
///
/// Scenario: the answer of a plan whose digest is `p`, of 2 tasks, against the epoch 1, of the
/// selection `s`; and the answer of a send that opened `task-1`, admitted (§5; §13).
///
/// Expected behavior:
/// - the plan's is `{"plan": "p", "count": 2, "epoch": 1, "selection": "s"}`;
/// - the send's is `{"ref": "task-1", "outcome": "admitted"}`.
#[test]
fn a_plans_answer_is_written_as_what_it_holds() {
    let plan = Receipt {
        refers: Referred::Plan(Planned {
            digest: Digest("p".to_owned()),
            count: 2,
            epoch: Generation(1),
            selection: Digest("s".to_owned()),
        }),
        outcome: None,
        wake: None,
        incarnation: None,
    };
    let sent = Receipt {
        refers: Referred::One(Id("task-1".to_owned())),
        outcome: Some(Outcome::Admitted),
        wake: None,
        incarnation: None,
    };

    assert_eq!(
        said(&plan),
        json!({"plan": "p", "count": 2, "epoch": 1, "selection": "s"})
    );
    assert_eq!(said(&sent), json!({"ref": "task-1", "outcome": "admitted"}));
}
