// SPDX-License-Identifier: Apache-2.0
//! The receipt of a gated act: what a send gated at its admission waits as is named by its own
//! kind, never as a task, which no wire form reaches yet; the wake a receipt says, in each of its
//! decisions; the one lookup by which an act's and a signal's refusal each find a reason; and the
//! reason of each code of the kernel's, a signal's among them.

use kernel::shape::ledger::{Amount, Id, Name, Outcome, Space, Time};
use kernel::shape::machine::{Decision, Receipt as Answered, Referred, Refusal, Values};
use kernel::shape::rules::Bound;
use kernel::shape::seats::Seat;
use kernel::shape::task::Deferral;
use wire::{Act, ActOutcome, Fact, FactKind, Open, Reason, Text};

use super::{Acted, REASONS, made, reason, receipt, refused, wake};
use crate::machine::Failed;

/// The facts the receipt of the act `line` names, made by bo, where the kernel answered it with
/// the fact `id`, recorded with `outcome`; and the outcome the receipt carries.
fn named(line: &str, id: &str, outcome: Outcome) -> (Vec<Fact>, Option<Open<ActOutcome>>) {
    let act: Act = serde_json::from_str(line).unwrap();
    let space = Space(Name("work".to_owned()));
    let made = made(&space, &Text::new("bo").unwrap(), &act).unwrap();
    let answered = Answered {
        refers: Referred::One(Id(id.to_owned())),
        outcome: Some(outcome),
        wake: None,
        incarnation: None,
    };
    let receipt = receipt(&act, &made, Some(&answered), &[]).unwrap();
    (receipt.opened, receipt.outcome)
}

/// The fact of the kind `kind` and the id `id`, alone.
fn one(kind: FactKind, id: &str) -> Vec<Fact> {
    vec![Fact::new(kind, Text::new(id).unwrap())]
}

/// A gated send's receipt names the gated act it waits as by its own kind; a take of a task a
/// gated act opened names the task.
///
/// Scenario: the kernel's answer to a send of bo's to `agent/ana`, gated at its admission (§5),
/// refers to the gated act `gated-1` with the outcome `gated`; its answer to bo's take of the task
/// `task-1`, which opened at a gated act's pass, refers to the task, with the outcome `gated` too.
///
/// Expected behavior:
/// - the send's receipt names `gated-1` as a gated act, with the outcome `gated`;
/// - the take's receipt names `task-1` as a task, with the outcome `gated`.
#[test]
fn a_gated_send_s_receipt_names_its_gated_act_by_its_own_kind() {
    let to_ana = r#"{"id":"s1","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana"],"content":"hi"}"#;
    let of_task =
        r#"{"id":"t1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let gated = Some(Open::Known(ActOutcome::Gated));

    let sent = named(to_ana, "gated-1", Outcome::Gated);
    let taken = named(of_task, "task-1", Outcome::Gated);

    assert_eq!(sent, (one(FactKind::GatedAct, "gated-1"), gated.clone()));
    assert_eq!(taken, (one(FactKind::Task, "task-1"), gated));
}

/// A receipt says the wake its send decided in the words of the specification's `{receipt}` row,
/// each decision with its reason, and a gated send's as decided at its pass, with none.
///
/// Scenario: each decision the kernel makes on a wake, spelled as the wire's receipt carries it
/// (§13, `{receipt}` `wake`: "`{decision, why}`, the decision `granted`, `folded` or `deferred`,
/// with its reason as `why`; for a gated send that asked one, the gated act's reads `{decision: at
/// the pass, why: none}`").
///
/// Expected behavior:
/// - `granted` and `at_the_pass` carry no reason;
/// - `folded` carries `fold`, and `deferred` the guard, the share or the card that deferred it.
#[test]
fn a_receipt_says_each_wake_decided_with_its_reason() {
    let decisions = [
        Decision::Granted,
        Decision::AtThePass,
        Decision::Folded,
        Decision::Deferred(Deferral::Guard),
        Decision::Deferred(Deferral::Share),
        Decision::Deferred(Deferral::Card),
    ];

    let said: Vec<String> = (decisions.into_iter())
        .map(|decision| serde_json::to_string(&wake(decision)).unwrap())
        .collect();

    assert_eq!(
        said,
        [
            r#"{"decision":"granted"}"#,
            r#"{"decision":"at_the_pass"}"#,
            r#"{"decision":"folded","why":"fold"}"#,
            r#"{"decision":"deferred","why":"guard"}"#,
            r#"{"decision":"deferred","why":"share"}"#,
            r#"{"decision":"deferred","why":"card"}"#,
        ]
    );
}

/// Each reason that the wire's registry holds for the plane is the answer to the kernel's code of
/// its name, with the guard that refused, where one did.
///
/// Scenario: for each code the machine finds a reason for, the kernel's refusal of that code, once
/// by no guard and once by a guard, each carrying the values its code carries: an `id_conflict` the
/// fact recorded, an `over_budget` what is left, a `plan_ended` how the plan stopped, a `repeat` its
/// first address and its count, a `selection_cap` its line and a `selection_repeats` the address
/// named twice, as the kernel's do. `not_held` and `fetch_unnamed`
/// are the kernel's refusals of a pull, `not_a_registration` a door's, and the others an act's
/// (§8.1).
///
/// Expected behavior:
/// - each is answered as the refusal of the reason of its name, and never stops as not built;
/// - each carries the guard as its rule, where one refused, and none otherwise;
/// - the reasons of a refused act of a task's holder, a `cancel`, a turn and a pull are among them,
///   the one of an act on the scope's built-in role, `owner`, those of an act against what the
///   charter holds, the one of a take that presents a superseded incarnation, and the guards on
///   messages, the rate and the burst, and on a take's places, `full`.
#[test]
fn each_reason_of_the_plane_is_the_answer_to_the_kernel_s_code_of_its_name() {
    let mut answered = Vec::new();
    for (code, _) in REASONS {
        let reason = (Reason::ALL.iter())
            .find(|reason| reason.name() == code)
            .unwrap_or_else(|| panic!("{code}: no reason of its name"));
        for rule in [None, Some("a guard")] {
            let acted = refused(&kernel_refusal(code, rule));

            let Ok(Acted::Refused {
                refusal,
                rule: carried,
            }) = acted
            else {
                panic!("{code}: {acted:?}");
            };
            assert_eq!(refusal.reason(), &Open::Known(*reason));
            assert_eq!(carried.as_ref().map(Text::as_str), rule);
        }
        answered.push(code);
    }
    for named in [
        "not_custodian",
        "not_owed",
        "no_such_turn",
        "not_held",
        "fetch_unnamed",
        "built_in",
        "not_eligible",
        "undeclared",
        "no_power",
        "superseded",
        "rate",
        "burst",
        "full",
    ] {
        assert!(answered.contains(&named), "{named}");
    }
}

/// The kernel's refusal of `code`, by the guard `rule` where one refused, carrying the values the
/// kernel's refusal of that code carries: the fact recorded for `id_conflict`, what is left for
/// `over_budget`, the line of 10 a minute and 120 for the rate and the burst, that line alone for a
/// pair, and none for the others.
fn kernel_refusal(code: &str, rule: Option<&str>) -> Refusal {
    Refusal {
        code: Name(code.to_owned()),
        rule: rule.map(|rule| Name(rule.to_owned())),
        values: match code {
            "id_conflict" => Values::Recorded(Id("task-1".to_owned())),
            "over_budget" => Values::Left(Amount(4)),
            "rate" | "burst" => past(Some(Time(120))),
            "pair" => past(None),
            "plan_ended" => Values::State(Name("passed".to_owned())),
            "repeat" => Values::Unattended {
                address: Box::new(bo()),
                count: 2,
            },
            "selection_cap" => Values::Most(2),
            "selection_repeats" => Values::Address(Box::new(bo())),
            _ => Values::None,
        },
    }
}

/// The seat `agent/bo`, of the space `work`.
fn bo() -> Seat {
    Seat {
        space: Space(Name("work".to_owned())),
        role: Name("agent".to_owned()),
        point: Name("bo".to_owned()),
    }
}

/// The values of a refusal past a line of 10 a minute, admitted again from `until`.
fn past(until: Option<Time>) -> Values {
    Values::Past {
        line: Bound::PerWindow {
            count: 10,
            window: Time(60),
        },
        until,
    }
}

/// A refusal by a guard on messages carries its line as the settings write it, and from when the
/// guard admits the act where the kernel says so; the kernel's refusal that says neither is a fault.
///
/// Scenario: the kernel's refusal `burst`, by the guard `burst`, past a line of 10 a minute, admitted
/// from 120; the same admitted by no wait; and one that carries no values.
///
/// Expected behavior:
/// - the first's details are `{"line":"10/1m","until":"120"}`;
/// - the second's are `{"line":"10/1m"}`;
/// - the third stops as a fault, naming what it lacks.
#[test]
fn a_refusal_by_a_guard_on_messages_says_its_line_and_from_when() {
    let details = |values: Values| {
        let came = refused(&Refusal {
            code: Name("burst".to_owned()),
            rule: Some(Name("burst".to_owned())),
            values,
        });
        came.map(|acted| match acted {
            Acted::Refused { refusal, .. } => serde_json::Value::Object(refusal.details().clone()),
            Acted::Receipt(_) => serde_json::Value::Null,
        })
    };

    assert_eq!(
        details(past(Some(Time(120)))),
        Ok(serde_json::json!({ "line": "10/1m", "until": "120" }))
    );
    assert_eq!(
        details(past(None)),
        Ok(serde_json::json!({ "line": "10/1m" }))
    );
    assert_eq!(
        details(Values::None),
        Err(Failed::Fault(
            "the kernel refused a message past a line that it does not say".to_owned()
        ))
    );
}

/// The details of the wire's refusal that the machine answers for the kernel's refusal `code`, by
/// no guard, carrying `values`.
fn spelled(code: &str, values: Values) -> Result<serde_json::Value, Failed> {
    let kernel = Refusal {
        code: Name(code.to_owned()),
        rule: None,
        values,
    };
    Ok(match refused(&kernel)? {
        Acted::Refused { refusal, .. } => serde_json::Value::Object(refusal.details().clone()),
        Acted::Receipt(_) => serde_json::Value::Null,
    })
}

/// A refusal of a send to several addresses carries what it turned on, as the kernel's refusal names
/// it, each address as `<role>/<key>`; the kernel's refusal that names none of what its code
/// carries is a fault.
///
/// Scenario: the kernel's refusal `undeclared` of a send at `agnet/bo`, naming `agent` as nearest;
/// `selection_repeats` naming `agent/bo`; `selection_cap` under a line of 2; `repeat` naming
/// `agent/bo`, of a count of 3; and each of the last three carrying no values (§4.7, §6.7, §8.1).
///
/// Expected behavior:
/// - `undeclared` carries `{"nearest":["agent"],"address":"agnet/bo"}`;
/// - `selection_repeats` carries `{"address":"agent/bo"}`, `selection_cap` `{"line":"2"}`, and
///   `repeat` `{"address":"agent/bo","count":"3"}`;
/// - each of the three carrying no values stops as a fault, naming what it lacks.
#[test]
fn a_refusal_of_a_send_to_several_addresses_carries_what_it_turned_on() {
    let missed = Values::Missed {
        address: Box::new(Seat {
            role: Name("agnet".to_owned()),
            ..bo()
        }),
        nearest: vec![Name("agent".to_owned())],
    };
    let unattended = Values::Unattended {
        address: Box::new(bo()),
        count: 3,
    };
    let fault = |what: &str| Err(Failed::Fault(what.to_owned()));

    assert_eq!(
        spelled("undeclared", missed),
        Ok(serde_json::json!({ "nearest": ["agent"], "address": "agnet/bo" }))
    );
    assert_eq!(
        spelled("selection_repeats", Values::Address(Box::new(bo()))),
        Ok(serde_json::json!({ "address": "agent/bo" }))
    );
    assert_eq!(
        spelled("selection_cap", Values::Most(2)),
        Ok(serde_json::json!({ "line": "2" }))
    );
    assert_eq!(
        spelled("repeat", unattended),
        Ok(serde_json::json!({ "address": "agent/bo", "count": "3" }))
    );
    assert_eq!(
        spelled("selection_repeats", Values::None),
        fault("the kernel refused a list `selection_repeats` that names no address")
    );
    assert_eq!(
        spelled("selection_cap", Values::None),
        fault("the kernel refused a list `selection_cap` that says no line")
    );
    assert_eq!(
        spelled("repeat", Values::None),
        fault("the kernel refused a send `repeat` that names no address")
    );
}

/// An act the plane refused `undeclared` carries the declared names nearest the one it gave, as
/// the kernel's refusal lists them, nearest first.
///
/// Scenario: the kernel's refusal `undeclared` of an act, by no guard, naming `agent` then `desk`
/// as nearest; and one naming none.
///
/// Expected behavior:
/// - the first is answered `undeclared` whose `nearest` is `["agent", "desk"]`;
/// - the second's `nearest` is the empty list.
#[test]
fn an_undeclared_name_is_answered_with_the_declared_names_nearest_it() {
    let nearest = |names: &[&str]| {
        let acted = refused(&Refusal {
            code: Name("undeclared".to_owned()),
            rule: None,
            values: Values::Nearest(names.iter().map(|name| Name((*name).to_owned())).collect()),
        });
        let Ok(Acted::Refused { refusal, .. }) = acted else {
            panic!("undeclared: {acted:?}");
        };
        assert_eq!(refusal.reason(), &Open::Known(Reason::Undeclared));
        refusal.details()["nearest"].clone()
    };

    assert_eq!(
        nearest(&["agent", "desk"]),
        serde_json::json!(["agent", "desk"])
    );
    assert_eq!(nearest(&[]), serde_json::json!([]));
}

/// An act's and a signal's refusal find the same reason by one lookup, and one whose code the wire's
/// registry does not hold is a fault, naming the code and the guard that refused, for each.
///
/// Scenario: for each code the registry holds, the kernel's refusal of that code by the guard
/// `pair`, carrying the values its code carries, of an act and of a signal; and a refusal of the
/// code `withdrawn`, a code the registry does not hold, by a guard and by none, of each.
///
/// Expected behavior:
/// - a registered code is the same refusal of both, of the reason it names, with the guard;
/// - `withdrawn` is a fault, answered `internal_error`, saying whether it was an act or a signal,
///   with the guard where one refused.
#[test]
fn an_act_s_and_a_signal_s_refusal_find_their_reason_by_one_lookup() {
    for (code, _) in REASONS {
        let of_an_act = reason("act", &kernel_refusal(code, Some("pair")));
        let (refusal, rule) = of_an_act.clone().unwrap();

        let word = serde_json::to_value(refusal.reason()).unwrap();
        assert_eq!(word, code);
        assert_eq!(rule, Some(Text::new("pair").unwrap()));
        assert_eq!(
            reason("signal", &kernel_refusal(code, Some("pair"))),
            of_an_act
        );
    }
    for what in ["act", "signal"] {
        let stop = format!(
            "the plane refused the {what} `withdrawn`, a code the wire's registry does not hold"
        );
        let by = format!("{stop}, by the guard `a guard`");
        assert_eq!(
            reason(what, &kernel_refusal("withdrawn", Some("a guard"))),
            Err(Failed::Fault(by))
        );
        assert_eq!(
            reason(what, &kernel_refusal("withdrawn", None)),
            Err(Failed::Fault(stop))
        );
    }
}
