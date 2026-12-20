// SPDX-License-Identifier: Apache-2.0
//! The kit's gate, expiry and approval of a gated act, and an apply of a plan, in the kernel's words.

use kernel::acts::{Stated, Witnessed};
use kernel::shape::ledger::{Digest, Id, Name, Space, Time};
use kernel::shape::parties::Principal;
use kernel::shape::rules::Gate;
use serde_json::{Map, Value, json};

use super::gate;
use crate::driver::Built;
use crate::kernel::spell::made;

/// Returns the step `value` as the kit gives it.
fn step(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

/// A send's gate is spelled as what a rule would gate it on, and a gate after a set, or of any other
/// form, is not built in words that say so.
///
/// Scenario: the kit's sends from ana to bo, stating in turn the gate `approval`, the gate
/// `{"approval": ["cy", "bo"]}`, no gate, the gate `{"after": "@set1"}`, the gate `3`, and an
/// approval beside another key (§5).
///
/// Expected behavior:
/// - `approval` is an approval that names no witness;
/// - `{"approval": ["cy", "bo"]}` is an approval by cy and bo, as named;
/// - no gate is none;
/// - a gate after a set is not built, as an act gated after a set;
/// - `3` and an approval beside another key are each not built, as the gate the step states.
#[test]
fn a_send_s_gate_is_what_a_rule_would_gate_it_on_and_a_gate_after_a_set_is_not_built() {
    let send = |gate: Value| {
        step(
            &json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "gate": gate}),
        )
    };
    let principal = |who: &str| Principal(Name(who.to_owned()));

    assert_eq!(
        gate(&send(json!("approval"))),
        Ok(Some(Gate::Approval(Vec::new())))
    );
    assert_eq!(
        gate(&send(json!({"approval": ["cy", "bo"]}))),
        Ok(Some(Gate::Approval(vec![principal("cy"), principal("bo")])))
    );
    assert_eq!(
        gate(&step(
            &json!({"do": "act", "act": "send", "to": "agent/bo"})
        )),
        Ok(None)
    );
    assert_eq!(
        gate(&send(json!({"after": "@set1"}))),
        Err("an act gated after a set".to_owned())
    );
    assert_eq!(gate(&send(json!(3))), Err("the gate `3`".to_owned()));
    assert_eq!(
        gate(&send(json!({"approval": ["cy"], "after": "@set1"}))),
        Err("an act gated after a set".to_owned())
    );
    assert_eq!(
        gate(&send(json!({"approval": ["cy"], "by": "x"}))),
        Err("the gate `{\"approval\":[\"cy\"],\"by\":\"x\"}`".to_owned())
    );
}

/// A send's expiry is its own field, and an approval names the gated act it approves.
///
/// Scenario: ana's send to bo stating the expiry 10 and the gate `approval`; the same stating the
/// expiry `soon`; cy's approval, as `agent/cy`, of `@gated1`; and the same beside the key `cost`
/// (§5; §8.1's table of an approval).
///
/// Expected behavior:
/// - the send states the expiry 10;
/// - an expiry that is no time is not built, in the words of the expiry;
/// - the approval is the kernel's approval of `@gated1`;
/// - an approval beside another key is not built, in the words of the key.
#[test]
fn a_send_s_expiry_is_its_own_and_an_approval_names_the_gated_act_it_approves() {
    let kit = Space(Name("kit".to_owned()));
    let stated = |value: Value| match made(&step(&value), &kit, "act-1") {
        Built::Answered(made) => Ok(made.stated),
        Built::NotBuilt(what) => Err(what),
    };

    let expiring = stated(
        json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "gate": "approval", "expires": 10}),
    );
    let Ok(Stated::Send(send)) = expiring else {
        panic!("no send: {expiring:?}");
    };
    assert_eq!(send.expires, Some(Time(10)));
    assert_eq!(
        stated(
            json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "expires": "soon"})
        ),
        Err("act send: the expiry `\"soon\"`".to_owned())
    );
    assert_eq!(
        stated(
            json!({"do": "act", "act": "witness", "by": "cy", "as": "agent/cy", "gated": "@gated1"})
        ),
        Ok(Stated::Witness(Witnessed::Approval(Id(
            "@gated1".to_owned()
        ))))
    );
    assert_eq!(
        stated(
            json!({"do": "act", "act": "witness", "by": "cy", "as": "agent/cy", "gated": "@gated1", "cost": {}})
        ),
        Err("act witness: the field `cost`".to_owned())
    );
}

/// An apply names the plan it applies by its digest, as the step writes it, a name the vector bound
/// or a text that names no plan, and states nothing beside it.
///
/// Scenario: bo's apply, as `agent/bo`, of the digest `sha:none`; the same of no plan; and the same
/// beside the key `to` (§5; §8.1's table of an apply).
///
/// Expected behavior:
/// - the apply is the kernel's apply of the digest `sha:none`, as written;
/// - an apply of no plan is not built, in the words of what it names;
/// - an apply beside another key is not built, in the words of the key.
#[test]
fn an_apply_names_its_plan_by_its_digest_as_written_and_nothing_beside_it() {
    let kit = Space(Name("kit".to_owned()));
    let stated = |value: Value| match made(&step(&value), &kit, "act-1") {
        Built::Answered(made) => Ok(made.stated),
        Built::NotBuilt(what) => Err(what),
    };

    assert_eq!(
        stated(
            json!({"do": "act", "act": "apply", "by": "bo", "as": "agent/bo", "plan": "sha:none"})
        ),
        Ok(Stated::Apply(Digest("sha:none".to_owned())))
    );
    assert_eq!(
        stated(json!({"do": "act", "act": "apply", "by": "bo", "as": "agent/bo"})),
        Err("act apply: the plan `null`".to_owned())
    );
    assert_eq!(
        stated(
            json!({"do": "act", "act": "apply", "by": "bo", "as": "agent/bo", "plan": "sha:none", "to": "agent/cy"})
        ),
        Err("act apply: the field `to`".to_owned())
    );
}
