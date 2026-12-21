// SPDX-License-Identifier: Apache-2.0
//! A gated act, in each of its positions, each way it ends, each thing it waits for and each thing
//! it opens, and a plan's index: spelled and read back whole, the act under the id the plane made
//! for it and the index under the key its seat and its digest make.

use kernel::shape::act::{
    Closing, Ended, Ending, Form, Gated, Opens, Passed, Plan, PlanIndex, Send, Turned, Waiting,
    Waits,
};
use kernel::shape::ledger::{Amount, Budget, Digest, Fact, Generation, Meter, Name, Time};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::rules::Bound;
use kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use kernel::shape::task::Stamp;
use munus_machine::spell::{self, NotSpelled, Unread};

use super::values::{ana, id, keys, principal, seat};

/// The name `text`.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// A send to `agent/bo` that a gate holds, with a parent, a turn named, a budget drawn on its
/// parent and a wake owed.
fn send() -> Send {
    Send {
        to: seat("agent", "bo"),
        content: Digest("sha256:c1".to_owned()),
        deadline: Time(90),
        parent: Some(id("t0")),
        stamp: Stamp {
            depth: 2,
            nearest: vec![(Meter(name("money")), id("t0"))],
        },
        turn: Some(Turned::Turn(name("n1"))),
        budgets: vec![Budget {
            meter: Meter(name("money")),
            amount: Amount(5),
            drawn_on: Some(id("t0")),
        }],
        wake: true,
    }
}

/// A plan of a send as `agent/ana` to `agent/bo` then `agent/cy`, stating every pair its form
/// holds other than at its default, with a parent and its turn said to be none.
pub fn plan() -> Plan {
    Plan {
        form: Form {
            seat: seat("agent", "ana"),
            to: vec![seat("agent", "bo"), seat("agent", "cy")],
            content: Digest("sha256:c2".to_owned()),
            epoch: Generation(1),
            deadline: Some(Time(9)),
            copies: 2,
            about: Some(id("t0")),
            set: Some(Closing {
                line: ClosingRule::KOfN(2),
                rest: Rest::Detach,
                default: SetDefault::Proceed,
            }),
            context: Some(name("pause")),
        },
        digest: Digest("sha256:p1".to_owned()),
        selection: Digest("sha256:s1".to_owned()),
        deadline: Time(90),
        parent: Some(id("t0")),
        stamp: Stamp::default(),
        turn: Some(Turned::None),
    }
}

/// A gated act as ana, `g1`, waiting for `waits`, to open `opens`.
fn waiting(waits: Waits, opens: Opens) -> Waiting {
    Waiting {
        id: id("g1"),
        act: id("a1"),
        author: ana(),
        digest: Digest("sha256:a1".to_owned()),
        waits,
        expires: Time(3_600),
        admitted: Time(10),
        opens,
    }
}

/// A gated act in each position: waiting for approval by two witnesses, to send; waiting for a
/// judged record, to plan; passed at a set's close; and ended, a plan, each way a gated act ends,
/// one by a refusal past a guard's line.
pub fn gated() -> Vec<Gated> {
    let plan = || Opens::Plan(plan());
    let approval = Waits::Approval(vec![principal("bo"), principal("cy")]);
    let at = waiting(Waits::Set(id("s1")), plan());
    let passed = Passed {
        id: at.id,
        act: at.act,
        author: at.author,
        digest: at.digest,
        waits: at.waits,
        expires: at.expires,
        admitted: at.admitted,
        opens: at.opens,
        passed: Time(20),
    };
    let refused = Refusal {
        code: name("burst"),
        rule: Some(name("hops")),
        values: Values::Past {
            line: Bound::Count(10),
            until: Some(Time(70)),
        },
    };
    let endings = [
        Ending::CapacityGone,
        Ending::Refused(refused),
        Ending::Expired,
        Ending::Revoke,
        Ending::Stop,
    ];
    let mut gated = vec![
        Gated::Waiting(waiting(approval, Opens::Send(send()))),
        Gated::Waiting(waiting(Waits::Judged(name("review")), plan())),
        Gated::Passed(passed),
    ];
    gated.extend(endings.into_iter().map(|ending| {
        let at = waiting(Waits::Apply, plan());
        Gated::Ended(Ended {
            id: at.id,
            act: at.act,
            author: at.author,
            digest: at.digest,
            waits: at.waits,
            expires: at.expires,
            admitted: at.admitted,
            opens: at.opens,
            ended: Time(30),
            ending,
        })
    }));
    gated
}

/// The index of ana's plan `sha256:p1`, the gated act `g1`.
pub fn index() -> PlanIndex {
    PlanIndex {
        seat: seat("agent", "ana"),
        digest: Digest("sha256:p1".to_owned()),
        gated: id("g1"),
    }
}

/// A gated act in each position, each ending and each thing it waits for and opens, and a plan's
/// index, each read back whole: the act under the id the plane made for it, the index under the key
/// its seat and its digest make, each with the keys it was given.
///
/// Scenario: a gated act waiting for approval, to send; one waiting for a judged record, to plan;
/// one passed at a set's close; and one ended each way of five, `capacity_gone`, a refusal past a
/// guard's line, its expiry, a revoke and a default of `stop`; each plan stating every pair its
/// form holds; and the index of the plan `sha256:p1` that `agent/ana` made, the gated act `g1`
/// (§5).
///
/// Expected behavior:
/// - each gated act is written under `g1`, with the keys given, and reads back equal, whole;
/// - the index is written under `plan 4:work5:agent3:ana sha256:p1`, `plan`, its seat's kept form
///   and its digest, with the keys given, and reads back equal, whole.
#[test]
fn a_gated_act_in_each_case_and_a_plan_s_index_read_back_whole_under_its_id_or_key() {
    let mut facts: Vec<Fact> = gated().into_iter().map(Fact::Gated).collect();
    facts.push(Fact::PlanIndex(index()));

    let spelled: Vec<Result<(String, Fact), String>> = facts
        .iter()
        .map(|fact| {
            let written = spell::fact(fact, keys()).map_err(|NotSpelled(kind)| kind.to_owned())?;
            let read = spell::read_fact(&written.written).map_err(|Unread(what)| what)?;
            assert_eq!(written.keys, keys());
            Ok((written.id.0, read))
        })
        .collect();

    let mut ids = vec!["g1"; 8];
    ids.push("plan 4:work5:agent3:ana sha256:p1");
    let expected: Vec<Result<(String, Fact), String>> = (ids.into_iter().zip(facts))
        .map(|(id, fact)| Ok((id.to_owned(), fact)))
        .collect();
    assert_eq!(spelled, expected);
}

/// A plan ended at its pass by a refusal of a send to several addresses reads back whole, the
/// address, the line or the count its refusal names spelled under its case.
///
/// Scenario: ana's plan `g1` ended at its pass refused `undeclared` at `agnet/bo`, its nearest role
/// `agent`; refused `selection_repeats` at `agent/bo`; refused `selection_cap` under a line of 2;
/// and refused `repeat` at `agent/bo`, one of 2 addresses that hold an unattended copy (§5, §6.7,
/// §8.1).
///
/// Expected behavior:
/// - each is written under `g1` and reads back equal, whole;
/// - its values are written `Missed` with the address and the nearest names, `Address` with the
///   address, `Most` with the line, and `Unattended` with the address and the count.
#[test]
fn a_plan_ended_by_a_refusal_that_names_an_address_a_line_or_a_count_reads_back_whole() {
    let bo = || Box::new(seat("agent", "bo"));
    let refused = |code: &str, rule: Option<&str>, values| Refusal {
        code: name(code),
        rule: rule.map(name),
        values,
    };
    let endings = [
        refused(
            "undeclared",
            None,
            Values::Missed {
                address: Box::new(seat("agnet", "bo")),
                nearest: vec![name("agent")],
            },
        ),
        refused("selection_repeats", None, Values::Address(bo())),
        refused("selection_cap", Some("selections"), Values::Most(2)),
        refused(
            "repeat",
            Some("repeats"),
            Values::Unattended {
                address: bo(),
                count: 2,
            },
        ),
    ];
    let facts: Vec<Fact> = (endings.into_iter())
        .map(|refusal| {
            let at = waiting(Waits::Apply, Opens::Plan(plan()));
            Fact::Gated(Gated::Ended(Ended {
                id: at.id,
                act: at.act,
                author: at.author,
                digest: at.digest,
                waits: at.waits,
                expires: at.expires,
                admitted: at.admitted,
                opens: at.opens,
                ended: Time(30),
                ending: Ending::Refused(refusal),
            }))
        })
        .collect();

    let spelled: Vec<(String, serde_json::Value, Fact)> = (facts.iter())
        .map(|fact| {
            let written = spell::fact(fact, keys()).expect("spelled");
            let read = spell::read_fact(&written.written).expect("read back");
            let value: serde_json::Value =
                serde_json::from_slice(&written.written).expect("a JSON value");
            let values = value["gated"]["Ended"]["ending"]["Refused"]["values"].clone();
            (written.id.0, values, read)
        })
        .collect();

    let seat_of = |role: &str| serde_json::json!({"space": "work", "role": role, "point": "bo"});
    let expected: Vec<(String, serde_json::Value, Fact)> = [
        serde_json::json!({"Missed": {"address": seat_of("agnet"), "nearest": ["agent"]}}),
        serde_json::json!({"Address": seat_of("agent")}),
        serde_json::json!({"Most": 2}),
        serde_json::json!({"Unattended": {"address": seat_of("agent"), "count": 2}}),
    ]
    .into_iter()
    .zip(facts)
    .map(|(values, fact)| ("g1".to_owned(), values, fact))
    .collect();
    assert_eq!(spelled, expected);
}
