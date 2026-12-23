// SPDX-License-Identifier: Apache-2.0
//! What a machine tells its host of each act it refuses: once for each, whoever refused it, the
//! plane or the host's charter or lines; never an act it does not read, a signal or a read.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use munus_machine::{Acted, Heard, Refused};
use serde_json::json;
use wire::{ActName, Content, Reason, Signal};

use super::super::{act, who};
use super::{registered, sending};
use crate::space::{answered, lines, name};

/// Returns the digest of the id `id`, as a refused act's is told.
fn digest(id: &str) -> wire::Digest<Content> {
    Content::new(json!(id)).digest().unwrap()
}

/// Returns the act `act`, under the id `id`, made as `made_as`, refused for `reason`, as it is told.
fn told(act: ActName, id: &str, made_as: &str, reason: Reason) -> Refused {
    Refused {
        act,
        id: digest(id),
        made_as: made_as.to_owned(),
        reason,
    }
}

/// A machine tells its host each act it refuses, once, with its word, its id's digest, the role it
/// was made as and its reason, whoever refused it; and tells nothing of an act that lands, one it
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
/// - the list holds, asserted whole and in their order, the three refused acts: ana's send as
///   `agent`, then the owner's two rules as `owner`, each by its id's digest and its reason.
#[test]
fn each_act_a_machine_refuses_is_told_once_and_nothing_else_is() {
    let world = registered("refusals told", lines());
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
            told(ActName::Send, "a1", "agent", Reason::IdConflict),
            told(ActName::Rule, "o2", "owner", Reason::Chartered),
            told(ActName::Rule, "o3", "owner", Reason::LimitChartered),
        ]
    );
}
