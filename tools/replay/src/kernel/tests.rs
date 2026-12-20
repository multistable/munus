// SPDX-License-Identifier: Apache-2.0
//! Where the driver stops a vector because the kernel has not built the text's order, where it
//! decides an act the model refuses, and which acts apply what falls due on their chain themselves.

use kernel::admit::Admit;
use kernel::shape::rules::{Bound, Line, Reads};
use serde_json::{Map, Value, json};

use super::{Kernel, new, step, verdict};
use crate::driver::Built;

mod limit;

/// Returns a space with `settings` after `steps`, each an act that must be taken.
pub(super) fn after(settings: &Map<String, Value>, steps: &[Value]) -> Kernel {
    let Ok(Built::Answered(mut space)) = new(settings) else {
        panic!("no space");
    };
    for taken in steps {
        let taken = taken.as_object().cloned().unwrap_or_default();
        let taken_step = step::<Admit>(space, &taken);
        let Ok(Built::Answered((next, _))) = taken_step else {
            panic!("the setup was not taken: {taken_step:?}");
        };
        space = next;
    }
    space
}

/// Returns a space in which the owner declared `agent` and `review`, a role of two places, ana
/// took `agent/ana`, and bound `review/space` as `agent/ana`.
fn bound() -> Kernel {
    after(
        &Map::new(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "review", "declaration": {"places": 2, "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "seat": "review/space"}),
        ],
    )
}

/// An `attend` made as a seat that parties hold goes to admission, which refuses it, as the model
/// does; one made as an agent's seat goes there too.
///
/// Scenario: ana, who attends `agent/ana` and through it holds `review/space`, attends her turn
/// `u` as `review/space`, and then as `agent/ana` (§2, §4.6: a principal acts only as a seat it
/// attends).
///
/// Expected behavior:
/// - as `review/space`, admission refuses it `not_holder`;
/// - as `agent/ana`, admission refuses it `no_such_turn`, since she pulled no turn `u`.
#[test]
fn an_attend_made_as_a_seat_that_parties_hold_is_refused_and_as_an_agent_s_goes_on() {
    let space = bound();
    let attend = |made_as: &str| -> Map<String, Value> {
        json!({"do": "act", "act": "attend", "by": "ana", "as": made_as, "turn": "u"})
            .as_object()
            .cloned()
            .unwrap_or_default()
    };

    let refused: Vec<_> = ["review/space", "agent/ana"]
        .into_iter()
        .map(|made_as| code(verdict::<Admit>(&space, &attend(made_as))))
        .collect();

    assert_eq!(
        refused,
        [
            Some("not_holder".to_owned()),
            Some("no_such_turn".to_owned())
        ]
    );
}

/// The code of the refusal admission gives `decided`, where it gives one.
fn code<H, F>(decided: Result<Built<(kernel::shape::ask::Verdict, H)>, F>) -> Option<String> {
    match decided {
        Ok(Built::Answered((decided, _))) => decided.act.err().map(|refusal| refusal.code.0),
        Ok(Built::NotBuilt(_)) | Err(_) => None,
    }
}

/// A send's `turn` is spelled as what it said: `none` as `turn: none`, any other name as that
/// turn, and none at all where the step says nothing of it.
///
/// Scenario: three sends from ana to bo, saying `turn: "none"`, `turn: "u"`, and nothing of a
/// turn (§10).
///
/// Expected behavior:
/// - the first states `turn: none`, the second the turn `u`, the third nothing.
#[test]
fn a_send_s_turn_is_spelled_as_it_was_said() {
    use kernel::acts::Stated;
    use kernel::saying::parent::Said;
    use kernel::shape::ledger::{Name, Space};
    let space = Space(Name("kit".to_owned()));
    let turn = |said: Option<&str>| {
        let mut step = json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x"});
        if let (Some(said), Some(fields)) = (said, step.as_object_mut()) {
            fields.insert("turn".to_owned(), json!(said));
        }
        let step = step.as_object().cloned().unwrap_or_default();
        let Built::Answered(made) = super::spell::made(&step, &space, "act-1") else {
            return None;
        };
        let Stated::Send(send) = made.stated else {
            return None;
        };
        Some(send.turn)
    };

    assert_eq!(turn(Some("none")), Some(Some(Said::None)));
    assert_eq!(
        turn(Some("u")),
        Some(Some(Said::Turn(Name("u".to_owned()))))
    );
    assert_eq!(turn(None), Some(None));
}

/// A send's `to` that is a list of seats is spelled as a selection, in its order, and one that is
/// neither a seat nor a list of them is not built.
///
/// Scenario: three sends from ana: to `["agent/cy", "agent/bo"]`, to `"agent/bo"`, and to the
/// number 7 (§4.7).
///
/// Expected behavior:
/// - the list is a selection of `agent/cy` and `agent/bo`, in that order;
/// - the one seat is a send to `agent/bo`;
/// - the number is not built, in words that name it.
#[test]
fn a_send_s_list_of_seats_is_spelled_as_a_selection_in_its_order() {
    use kernel::acts::Stated;
    use kernel::saying::send::Addressed;
    use kernel::shape::ledger::{Name, Space};
    let space = Space(Name("kit".to_owned()));
    let to = |to: Value| {
        let step = json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": to, "content": "x"});
        let step = step.as_object().cloned().unwrap_or_default();
        match super::spell::made(&step, &space, "act-1") {
            Built::Answered(made) => {
                let Stated::Send(send) = made.stated else {
                    panic!("no send");
                };
                Ok(send.to)
            }
            Built::NotBuilt(what) => Err(what),
        }
    };
    let seat = |text: &str| super::spell::seat(&json!(text), &space).unwrap();

    let (listed, one, other) = (
        to(json!(["agent/cy", "agent/bo"])),
        to(json!("agent/bo")),
        to(json!(7)),
    );

    assert_eq!(
        listed,
        Ok(Addressed::Selection(vec![
            seat("agent/cy"),
            seat("agent/bo")
        ]))
    );
    assert_eq!(one, Ok(Addressed::Seat(seat("agent/bo"))));
    assert_eq!(
        other,
        Err("act send: a send to no seat and no list of seats".to_owned())
    );
}

/// The driver answers a selection's digest by its seats in their order: one list, one digest, and
/// another order or other seats, another.
///
/// Scenario: a fresh space, asked the digest of `agent/bo` then `agent/cy`, of the same again, of
/// `agent/cy` then `agent/bo`, and of `agent/bo` then `agent/di` (§4.7: a selection is frozen by
/// its digest).
///
/// Expected behavior:
/// - the same list twice has one digest;
/// - the other order and the other seats each have a digest of their own, and the three differ.
#[test]
fn a_selection_s_digest_is_answered_by_its_seats_in_their_order() {
    use kernel::shape::ask::{Answers, Question, kind};
    use kernel::shape::ledger::{Name, Space};
    let Ok(Built::Answered(space)) = new(&Map::new()) else {
        panic!("no space");
    };
    let kit = Space(Name("kit".to_owned()));
    let seats = |points: &[&str]| -> Vec<kernel::shape::seats::Seat> {
        points
            .iter()
            .map(|text| super::spell::seat(&json!(text), &kit).unwrap())
            .collect()
    };
    let digest = |list: Vec<kernel::shape::seats::Seat>| {
        let mut into = Answers::default();
        let mut handed = super::answer::Handed::new();
        super::answer::answer(
            &space,
            &mut handed,
            &Question::Digest(list.clone()),
            &mut into,
        )
        .unwrap();
        into.get::<kind::Digest>(&list).cloned().unwrap()
    };

    let first = digest(seats(&["agent/bo", "agent/cy"]));
    let again = digest(seats(&["agent/bo", "agent/cy"]));
    let turned = digest(seats(&["agent/cy", "agent/bo"]));
    let other = digest(seats(&["agent/bo", "agent/di"]));

    assert_eq!(first, again);
    assert!(
        first != turned && first != other && turned != other,
        "each list has a digest of its own"
    );
}

/// The line on a selection's size is a setting like any other line admission reads: the driver
/// gives the kernel a clause of the grammar for it at its value, and none where it is `null`.
///
/// Scenario: spaces made with no settings, with `selections` set to 1, and with it set to `null`
/// (§6.7).
///
/// Expected behavior:
/// - with no settings, the grammar's clause on `selections` reads a count of 10,000;
/// - at 1, the space starts, and the clause reads a count of 1;
/// - at `null`, no clause is named `selections`.
#[test]
fn the_line_on_a_selection_s_size_is_a_setting_the_driver_gives_as_a_clause() {
    let read = |value: Option<Value>| {
        let mut settings = Map::new();
        if let Some(value) = value {
            settings.insert("selections".to_owned(), value);
        }
        let Ok(Built::Answered(space)) = new(&settings) else {
            panic!("no space");
        };
        space
            .start
            .clauses()
            .into_iter()
            .find(|clause| clause.name.0 == "selections")
            .map(|clause| clause.reads)
    };
    let counted = |count| {
        Some(Reads::Line(Line {
            bound: Bound::Count(count),
        }))
    };

    assert_eq!(
        (read(None), read(Some(json!(1))), read(Some(Value::Null))),
        (counted(10_000), counted(1), None)
    );
}

/// The lines of showings and of releases are the kernel's own: the driver takes each only at its
/// default, and a space under any other value is not built.
///
/// Scenario: spaces made with `releases` at 12 and at 1, and with `showings` at 3 and at 1 (§4.4,
/// §6.7).
///
/// Expected behavior:
/// - at its default, each space starts;
/// - at 1, each is not built, naming its setting.
#[test]
fn the_lines_of_showings_and_of_releases_are_taken_only_at_their_defaults() {
    let made = |name: &str, value: u64| {
        let settings: Map<String, Value> = [(name.to_owned(), json!(value))].into_iter().collect();
        match new(&settings) {
            Ok(Built::Answered(_)) => Ok(()),
            Ok(Built::NotBuilt(what)) => Err(what),
            Err(fault) => panic!("{fault:?}"),
        }
    };

    assert_eq!(
        [
            made("releases", 12),
            made("releases", 1),
            made("showings", 3),
            made("showings", 1),
        ],
        [
            Ok(()),
            Err("new: the setting `releases`".to_owned()),
            Ok(()),
            Err("new: the setting `showings`".to_owned()),
        ]
    );
}

/// The settings under which no guard has a line but repeats.
pub(super) fn unlined() -> Map<String, Value> {
    [
        "rate",
        "burst",
        "limit for a pair",
        "hops",
        "unattended",
        "gated",
        "share",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), Value::Null))
    .collect()
}

/// Returns the steps by which the owner declares `agent`, and each of `agents` takes its agent's
/// seat, in that order.
pub(super) fn agents(agents: &[&str]) -> Vec<Value> {
    let mut steps = vec![
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
    ];
    for who in agents {
        let seat = format!("agent/{who}");
        steps.push(json!({"do": "act", "act": "take", "by": who, "as": null, "seat": seat}));
    }
    steps
}

/// Returns a space whose guards have no line but repeats, in which ana and bo took their agent's
/// seats and ana sent `x` to bo, which a rule gates on an approval: `gated act-1` waits.
pub(super) fn gated_send() -> Kernel {
    let mut steps = agents(&["ana", "bo"]);
    steps.push(json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "gate": "approval"}));
    after(&unlined(), &steps)
}

/// Returns a space whose guards have no line but repeats, in which ana registered `agent/ana` and
/// `agent/an2`, bo `agent/bo` and cy `agent/cy`, and bo sent `x` to `agent/an2`, opening `task-1`.
fn two_seats() -> Kernel {
    after(
        &unlined(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/an2"}),
            json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            json!({"do": "act", "act": "take", "by": "cy", "as": null, "seat": "agent/cy"}),
            json!({"do": "act", "act": "send", "by": "bo", "as": "agent/bo", "to": "agent/an2", "content": "x"}),
        ],
    )
}

/// `who`'s refusal of `task-1`, made as `made_as`.
fn refuse(who: &str, made_as: &str) -> Map<String, Value> {
    json!({"do": "act", "act": "refuse", "by": who, "as": made_as, "task": "task-1"})
        .as_object()
        .cloned()
        .unwrap_or_default()
}

/// An act on a task at another agent's seat its principal attends, made as the seat it names, goes
/// to admission, which refuses it, as the model does: the seat it is made as neither holds the
/// task nor binds its seat.
///
/// Scenario: ana attends `agent/ana` and `agent/an2`; bo sent `x` to `agent/an2`; ana refuses the
/// task as `agent/ana` (§2, §4.4, §4.5).
///
/// Expected behavior:
/// - admission refuses it `not_custodian`.
#[test]
fn an_act_on_a_task_at_another_seat_of_its_principal_is_refused_not_custodian() {
    let space = two_seats();

    let elsewhere = code(verdict::<Admit>(&space, &refuse("ana", "agent/ana")));

    assert_eq!(elsewhere, Some("not_custodian".to_owned()));
}

/// The same act made as the task's own seat is admitted.
///
/// Scenario: ana attends `agent/ana` and `agent/an2`; bo sent `x` to `agent/an2`; ana refuses the
/// task as `agent/an2` (§2, §4.5).
///
/// Expected behavior:
/// - the driver gives a verdict, and the refusal is admitted.
#[test]
fn an_act_on_a_task_made_as_its_own_seat_is_admitted() {
    let space = two_seats();

    let own = verdict::<Admit>(&space, &refuse("ana", "agent/an2"));

    let admitted = match own {
        Ok(Built::Answered((decided, _))) => decided.act.is_ok(),
        Ok(Built::NotBuilt(_)) | Err(_) => false,
    };
    assert!(admitted);
}

/// An act on a task at another agent's seat its principal does not attend goes to admission,
/// which refuses it.
///
/// Scenario: cy attends only `agent/cy`; bo sent `x` to `agent/an2`; cy refuses the task as
/// `agent/cy` (§2, §4.5).
///
/// Expected behavior:
/// - the driver gives a verdict, and the act is refused `not_custodian`, as the model refuses it.
#[test]
fn an_act_on_a_task_at_a_seat_its_principal_does_not_attend_is_refused_not_custodian() {
    let space = two_seats();

    let refused = code(verdict::<Admit>(&space, &refuse("cy", "agent/cy")));

    assert_eq!(refused, Some("not_custodian".to_owned()));
}

/// An answer of a set made as a seat its author does not attend is decided, and refused
/// `not_holder`, whatever the set: the kernel checks the seat first, as the text and the model do.
///
/// Scenario: ana attends `agent/ana`, bo `agent/bo` and cy `agent/cy`; bo asks `agent/cy`,
/// expecting `agent/cy`, under `one`, its deadline at 100; cy answers the ask's set as
/// `agent/ana`, which it does not attend; cy answers it as `agent/cy`; bo answers it as
/// `agent/cy`, a member it does not attend; and, with the space's time at 100, bo answers it as
/// `agent/cy` again (§4.7; §8.1, step 3, before anything is brought up to date; §13, where a
/// sentence reads two ways: "an answer to an ask made as a member seat its author does not
/// attend", refused `not_holder`).
///
/// Expected behavior:
/// - the answer as `agent/ana` is decided, and refused `not_holder`, not stopped;
/// - cy's answer as `agent/cy` is decided, and not stopped;
/// - bo's answer as `agent/cy` is decided, and refused `not_holder`;
/// - bo's answer at the deadline is decided, and refused `not_holder` with nothing recorded: the
///   ask's close is not brought up to date for it.
#[test]
fn an_answer_of_a_set_as_a_seat_not_attended_is_decided_not_holder() {
    let space = after(
        &unlined(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            json!({"do": "act", "act": "take", "by": "cy", "as": null, "seat": "agent/cy"}),
            json!({"do": "act", "act": "ask", "by": "bo", "as": "agent/bo", "to": "agent/cy", "content": "q", "expected": ["agent/cy"], "line": "one", "deadline": 100}),
        ],
    );
    let mut late = space.clone();
    late.now = kernel::shape::ledger::Time(100);
    let answer = |who: &str, made_as: &str| {
        json!({"do": "act", "act": "answer", "by": who, "as": made_as, "to": "set-1"})
            .as_object()
            .cloned()
            .unwrap_or_default()
    };
    let elsewhere = verdict::<Admit>(&space, &answer("cy", "agent/ana"));
    let member = verdict::<Admit>(&space, &answer("cy", "agent/cy"));
    let unattended = verdict::<Admit>(&space, &answer("bo", "agent/cy"));
    let at_deadline = verdict::<Admit>(&late, &answer("bo", "agent/cy"));

    let refused = |built: Result<Built<(kernel::shape::ask::Verdict, _)>, _>| match built {
        Ok(Built::Answered((decided, _))) => decided.act.err().map(|refusal| refusal.code.0),
        Ok(Built::NotBuilt(_)) | Err(_) => None,
    };
    assert_eq!(refused(elsewhere), Some("not_holder".to_owned()));
    assert!(matches!(member, Ok(Built::Answered(_))), "{member:?}");
    assert_eq!(refused(unattended), Some("not_holder".to_owned()));
    let late_refused = match at_deadline {
        Ok(Built::Answered((decided, _))) => decided
            .act
            .err()
            .map(|refusal| (refusal.code.0, decided.due.len())),
        Ok(Built::NotBuilt(_)) | Err(_) => None,
    };
    assert_eq!(late_refused, Some(("not_holder".to_owned(), 0)));
}
