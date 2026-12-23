// SPDX-License-Identifier: Apache-2.0
//! What a machine tells its host of each act it refuses: once for each, whoever refused it, the
//! plane or the host's charter or lines; never an act it does not read, a signal or a read.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use munus_machine::{Acted, Heard, Machine, Refused};
use serde_json::json;
use wire::{ActName, Content, Reason, Signal};

use super::super::{act, who};
use super::{registered, sending};
use crate::moving::Shared;
use crate::space::{Store, World, answered, lines, name};

/// Returns the digest of the id `id`, as a refused act's is told.
fn digest(id: &str) -> wire::Digest<Content> {
    Content::new(json!(id)).digest().unwrap()
}

/// Returns the act `act`, under the id `id`, refused for `reason`, as it is told.
fn told(act: ActName, id: &str, reason: Reason) -> Refused {
    Refused {
        act,
        id: digest(id),
        reason,
    }
}

/// Returns a machine of `world` whose host's charter declares `runner` and sets `rate`, and the
/// list it tells each act it refuses.
fn telling(world: &World) -> (Machine<Store, Shared>, Arc<Mutex<Vec<Refused>>>) {
    let each = Arc::new(Mutex::new(Vec::new()));
    let list = Arc::clone(&each);
    let machine = (world.restarted())
        .chartering(vec![name("runner")])
        .limiting(vec![name("rate")])
        .refusing(move |refused| {
            list.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(refused);
        });
    (machine, each)
}

/// A machine tells its host each act it refuses, once, with its word, its id's digest and its
/// reason, whoever refused it; and tells nothing of an act that lands, one it
/// does not read, a signal it refuses or a read.
///
/// Scenario: a space where the owner declared `agent` and bo and ana took a seat, served by a
/// machine whose host's charter declares `runner` and sets `rate`, and which tells a list each act
/// it refuses. Ana sends `one` to `agent/bo` under `a1`, which lands, then `three` under `a1`
/// again; the owner declares `runner`, then sets `rate`; ana sends as `agent`, a seat with no key;
/// cy pulls `task-1` as `agent/cy`, a seat it does not hold; and bo reads `task-1`.
///
/// Expected behavior:
/// - the second send is refused `id_conflict`, the declaration `chartered`, the line
///   `limit_chartered`, and the send with no key is not read;
/// - the pull is refused;
/// - the list holds, asserted whole and in their order, the three refused acts: ana's send, then
///   the owner's two rules, each by its id's digest and its reason.
#[test]
fn each_act_a_machine_refuses_is_told_once_and_nothing_else_is() {
    let world = registered("refusals told", lines());
    let (machine, each) = telling(&world);
    let acted =
        |by: &str, line: &str| answered(machine.act(&who(by), &BTreeMap::new(), &act(line)));
    let reason = |came: &Acted| match came {
        Acted::Refused { refusal, .. } => Some(refusal.reason().clone()),
        Acted::Receipt(_) => None,
    };

    let landed = acted("ana", &sending("a1", "one"));
    let conflict = acted("ana", &sending("a1", "three"));
    let chartered = acted(
        "owner",
        r#"{"id":"o2","act":"rule","as":"owner","declared":["runner",["eligible","any"],["scope","key"]]}"#,
    );
    let limited = acted(
        "owner",
        r#"{"id":"o3","act":"rule","as":"owner","declared":[["limit",[["rate","60/1h"]]]]}"#,
    );
    let unread = acted(
        "ana",
        r#"{"id":"a2","act":"send","as":{"seat":"agent"},"declared":["agent/bo"],"content":"x"}"#,
    );
    let pull: Signal = serde_json::from_str(
        r#"{"pull":{"as":{"seat":"agent/cy"},"turn":"u1","tasks":["task-1"]}}"#,
    )
    .unwrap();
    let pulled = answered(machine.heard(&who("cy"), &pull));
    let read = serde_json::from_str(r#"{"as":{"seat":"agent/bo"},"of":{"task":"task-1"}}"#);
    let seen = answered(machine.viewed(&who("bo"), &read.unwrap()));

    assert!(matches!(landed, Ok(Acted::Receipt(_))), "{landed:?}");
    let reasons = [&conflict, &chartered, &limited].map(|came| came.as_ref().ok().and_then(reason));
    let known = [
        Reason::IdConflict,
        Reason::Chartered,
        Reason::LimitChartered,
    ];
    assert_eq!(reasons, known.map(|reason| Some(wire::Open::Known(reason))));
    assert!(unread.is_err(), "{unread:?}");
    assert!(matches!(pulled, Ok(Heard::Refused { .. })), "{pulled:?}");
    assert!(seen.is_ok(), "{seen:?}");
    assert_eq!(
        *each.lock().unwrap_or_else(PoisonError::into_inner),
        [
            told(ActName::Send, "a1", Reason::IdConflict),
            told(ActName::Rule, "o2", Reason::Chartered),
            told(ActName::Rule, "o3", Reason::LimitChartered),
        ]
    );
}

/// An act refused whose seat names a role nobody declared is told with no word of that role.
///
/// Scenario: the space and machine of the test above; ana sends to `agent/bo` under `a3`, made
/// as `marked-7e2a/x`, a seat of a role nobody declared.
///
/// Expected behavior:
/// - the send is refused;
/// - the list holds, asserted whole, the send by its id's digest and its reason, and nothing it
///   holds spells `marked-7e2a`.
#[test]
fn a_refused_act_whose_seat_names_an_undeclared_role_is_told_nothing_of_it() {
    let world = registered("refusals of a role", lines());
    let (machine, each) = telling(&world);

    let refused = answered(machine.act(
        &who("ana"),
        &BTreeMap::new(),
        &act(r#"{"id":"a3","act":"send","as":{"seat":"marked-7e2a/x"},"declared":["agent/bo"],"content":"x"}"#),
    ));

    let came = match &refused {
        Ok(Acted::Refused { refusal, .. }) => refusal.reason().clone(),
        other => panic!("the send was not refused: {other:?}"),
    };
    let list = each.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let wire::Open::Known(reason) = came else {
        panic!("the send was refused for a reason the registry lacks: {came:?}");
    };
    assert_eq!(list, [told(ActName::Send, "a3", reason)]);
    assert!(!format!("{list:?}").contains("marked-7e2a"), "{list:?}");
}
