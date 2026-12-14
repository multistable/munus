// SPDX-License-Identifier: Apache-2.0
//! A `rule` of a role the server's settings declare is refused `chartered` before the machine is
//! asked, as a call of a space the server does not serve is; every other act, a `rule` of another
//! role among them, is the machine's to answer.

use machine::Acted;
use wire::{Act, Code, Open, Reason, Receipt};

use crate::routes::{ACT, a_seat, answering};
use crate::scripted::Scripted;
use crate::served::Served;

/// The owner's `rule` of `agent`, a role the settings declare.
const AGENT: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;

/// The owner's `rule` of `review`, a role they do not.
const REVIEW: &str =
    r#"{"id":"o2","act":"rule","as":"owner","declared":["review",["eligible","any"]]}"#;

/// A machine that answers every act its receipt.
fn receipting(line: &str) -> Scripted {
    let act: Act = serde_json::from_str(line).unwrap();
    Scripted {
        acted: Ok(Acted::Receipt(Receipt::new(&act).unwrap())),
        ..answering(a_seat())
    }
}

/// A `rule` of a chartered role is refused `chartered` with 409, naming the role, and the machine
/// is never asked it; a `rule` of another role, and a send, are asked of the machine.
///
/// Scenario: a server whose settings declare `agent`, over a machine that answers every act its
/// receipt. Ana posts to `acts` the owner's `rule` of `agent`, then that of `review`, then a send
/// to `agent/bo`.
///
/// Expected behavior:
/// - the first is answered 409, its problem `chartered` of the code `refused`, its details the
///   role `agent`, with no rule;
/// - the second and the third are answered 200;
/// - the machine was asked the second and the third, in that order, and never the first.
#[test]
fn a_rule_of_a_chartered_role_is_refused_before_the_machine_is_asked() {
    let served = Served::chartered(receipting(REVIEW), &["agent"]);

    let answers = [AGENT, REVIEW, ACT].map(|body| served.post("acts", body).send());

    let problem = answers[0].problem();
    let refusal = problem.refusal();
    assert_eq!(
        (problem.status(), refusal.reason(), refusal.code()),
        (409, &Open::Known(Reason::Chartered), Code::Refused)
    );
    assert_eq!(refusal.details()["role"], "agent");
    assert_eq!(problem.rule(), None);
    assert_eq!([answers[1].status, answers[2].status], [200, 200]);
    let asked: Vec<String> = (served.machine.asked.lock().unwrap().iter())
        .map(|asked| asked.value.clone())
        .collect();
    let written = |line: &str| serde_json::to_string(&serde_json::from_str::<Act>(line).unwrap());
    assert_eq!(asked, [written(REVIEW).unwrap(), written(ACT).unwrap()]);
}
