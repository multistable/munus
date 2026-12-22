// SPDX-License-Identifier: Apache-2.0
//! A gated act in the kit's words: what it waits for, and its read in each position.

use kernel::shape::act::{Ending, Gated, Waits};
use kernel::shape::ledger::{Id, Name, Time};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::parties::Principal;
use serde_json::json;

use super::{read, waits};
use crate::kernel::answer::gated::found;
use crate::kernel::tests::gated_send;

/// What a gated act waits for is written as its entry's `waits`: a bare word, or a pair, or an
/// object, as §5 writes each.
///
/// Scenario: a gated act waits in turn on an approval that names no witness, one by bo and cy, a
/// judged clause `safe`, the set `s1` and its author's `apply` (§5).
///
/// Expected behavior:
/// - they are written `approval`, `[approval, [bo, cy]]`, `[judged, safe]`, `{set: s1}` and
///   `apply`.
#[test]
fn what_a_gated_act_waits_for_is_written_as_its_entry_s_waits() {
    let principal = |who: &str| Principal(Name(who.to_owned()));

    assert_eq!(waits(&Waits::Approval(Vec::new())), json!("approval"));
    assert_eq!(
        waits(&Waits::Approval(vec![principal("bo"), principal("cy")])),
        json!(["approval", ["bo", "cy"]])
    );
    assert_eq!(
        waits(&Waits::Judged(Name("safe".to_owned()))),
        json!(["judged", "safe"])
    );
    assert_eq!(
        waits(&Waits::Set(Id("s1".to_owned()))),
        json!({"set": "s1"})
    );
    assert_eq!(waits(&Waits::Apply), json!("apply"));
}

/// A gated act's read is its state, when it expires or would have, and the set it waits after.
///
/// Scenario: ana's send of `x` to bo, which a rule gates on an approval, waits as `gated-act-1`,
/// admitted at 0; it is read as it waits, as it would be once it passed at 5, once it expired at
/// its expiry, once it ended at its pass refused `repeat`, once it ended with its capacity gone,
/// and as it would be were it waiting after the set `s1` (§5, §13).
///
/// Expected behavior:
/// - its states are `waiting`, `passed`, `expired`, `ended` and `ended`, each expiring a day after
///   its admission, after no set;
/// - waiting after `s1`, it is read after `s1`.
#[test]
fn a_gated_act_s_read_writes_its_state_its_expiry_and_the_set_it_waits_after() {
    let space = gated_send();
    let Some(Gated::Waiting(waiting)) = found(&space, &Id("gated-act-1".to_owned())) else {
        panic!("no gated act waits");
    };
    let repeat = Ending::Refused(Refusal {
        code: Name("repeat".to_owned()),
        rule: Some(Name("repeats".to_owned())),
        values: Values::None,
    });
    let ended = |ending| Gated::Ended(kernel::time::gated::ended(waiting.clone(), Time(5), ending));
    let read_of = |state: &str| json!({"state": state, "expires": 86_400, "after": null});

    assert_eq!(read(&Gated::Waiting(waiting.clone())), read_of("waiting"));
    assert_eq!(
        read(&Gated::Passed(kernel::time::gated::passed(
            waiting.clone(),
            Time(5)
        ))),
        read_of("passed")
    );
    assert_eq!(read(&ended(Ending::Expired)), read_of("expired"));
    assert_eq!(read(&ended(repeat)), read_of("ended"));
    assert_eq!(read(&ended(Ending::CapacityGone)), read_of("ended"));
    let mut after_set = waiting;
    after_set.waits = Waits::Set(Id("s1".to_owned()));
    assert_eq!(
        read(&Gated::Waiting(after_set)),
        json!({"state": "waiting", "expires": 86_400, "after": "s1"})
    );
}
