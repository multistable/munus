// SPDX-License-Identifier: Apache-2.0
//! The receipt of a gated act: what a send gated at its admission waits as is named by its own
//! kind, never as a task, which no wire form reaches yet; the one lookup by which an act's and a
//! signal's refusal each find a reason; and the reason of each code of the kernel's, a signal's
//! among them.

use kernel::shape::ledger::{Id, Name, Outcome, Space};
use kernel::shape::machine::{Receipt as Answered, Referred, Refusal, Values};
use wire::{Act, ActOutcome, Code, Fact, FactKind, Open, Reason, Text};

use super::{Acted, REASONS, made, reason, receipt, refused};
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
    };
    let receipt = receipt(&act, &made, Some(&answered)).unwrap();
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

/// Each reason that the wire's registry holds for the plane is the answer to the kernel's code of
/// its name, with the guard that refused, where one did.
///
/// Scenario: for each reason of the registry whose code is `refused`, the kernel's refusal of that
/// code, once by no guard and once by a guard; an `id_conflict` names the fact recorded, as the
/// kernel's does. `not_held` and `fetch_unnamed` are the kernel's refusals of a pull, and the others
/// of an act (§8.1).
///
/// Expected behavior:
/// - each is answered as the refusal of that reason, and never stops as not built;
/// - each carries the guard as its rule, where one refused, and none otherwise;
/// - the five reasons of a refused act of a task's holder, a `cancel`, a turn and a pull are among
///   them, the one of an act on the scope's built-in role, `owner`, the three of an act
///   against what the charter holds, and the one of a take that presents a superseded
///   incarnation.
#[test]
fn each_reason_of_the_plane_is_the_answer_to_the_kernel_s_code_of_its_name() {
    let mut answered = Vec::new();
    for reason in (Reason::ALL.iter()).filter(|reason| reason.code() == Code::Refused) {
        for rule in [None, Some("a guard")] {
            let acted = refused(&Refusal {
                code: Name(reason.name().to_owned()),
                rule: rule.map(|rule| Name(rule.to_owned())),
                values: if *reason == Reason::IdConflict {
                    Values::Recorded(Id("task-1".to_owned()))
                } else {
                    Values::None
                },
            });

            let Ok(Acted::Refused {
                refusal,
                rule: carried,
            }) = acted
            else {
                panic!("{}: {acted:?}", reason.name());
            };
            assert_eq!(refusal.reason(), &Open::Known(*reason));
            assert_eq!(carried.as_ref().map(Text::as_str), rule);
        }
        answered.push(reason.name());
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
    ] {
        assert!(answered.contains(&named), "{named}");
    }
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
/// registry does not hold stops, naming the code and the guard that refused, for each.
///
/// Scenario: for each code the registry holds, the kernel's refusal of that code by the guard
/// `pair`, carrying the id recorded, of an act and of a signal; and a refusal of the code `rate`,
/// which it does not hold, by the guard `rate`, and by none, of each.
///
/// Expected behavior:
/// - a registered code is the same refusal of both, of the reason it names, with the guard;
/// - `rate` stops as not built, saying whether it was an act or a signal, with the guard where one
///   refused.
#[test]
fn an_act_s_and_a_signal_s_refusal_find_their_reason_by_one_lookup() {
    let refused = |code: &str, rule: Option<&str>| Refusal {
        code: Name(code.to_owned()),
        rule: rule.map(|rule| Name(rule.to_owned())),
        values: Values::Recorded(Id("task-1".to_owned())),
    };
    for (code, _) in REASONS {
        let of_an_act = reason("act", &refused(code, Some("pair")));
        let (refusal, rule) = of_an_act.clone().unwrap();

        let word = serde_json::to_value(refusal.reason()).unwrap();
        assert_eq!(word, code);
        assert_eq!(rule, Some(Text::new("pair").unwrap()));
        assert_eq!(reason("signal", &refused(code, Some("pair"))), of_an_act);
    }
    for what in ["act", "signal"] {
        let stop = format!(
            "the plane refused the {what} `rate`, a code the wire's registry does not hold"
        );
        let by = format!("{stop}, by the guard `rate`");
        assert_eq!(
            reason(what, &refused("rate", Some("rate"))),
            Err(Failed::NotBuilt(by))
        );
        assert_eq!(
            reason(what, &refused("rate", None)),
            Err(Failed::NotBuilt(stop))
        );
    }
}
