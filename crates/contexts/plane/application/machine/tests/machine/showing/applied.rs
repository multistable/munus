// SPDX-License-Identifier: Apache-2.0
//! A plan's apply, each act and read in the wire's words (§5): one that passes opens what its plan
//! holds, its message saying what the plan said, and its retry is answered as it was; one whose
//! pass fails ends the plan, is answered a receipt that opens nothing, the same at its retry, and
//! its author's read of the plan says the code of the check that failed, which no plan that waits,
//! passed or expired says; and one where a card at an address says arrivals wake stops as not
//! built, as the kernel stops it, the plan still waiting. Where two authors made their plans under
//! one act id, an apply sends what its own author's plan said.

use kernel::shape::turn::Item;
use munus_machine::Failed;
use serde_json::Value;
use wire::{GatedState, Open, Seen, Signal};

use super::planned::{PAUSE, gated, plan, receipt};
use super::selected::{acted, seen, text, world};
use super::{head, to_ana};
use crate::space::{World, answered};

/// The owner's line that lets a selection hold two seats at most, fewer than the pause notice's
/// three.
const TWO: &str =
    r#"{"id":"o3","act":"rule","as":"owner","declared":[["limit",[["selections","2"]]]]}"#;

/// The digest of the plan that `who`'s act `line` makes, as its answer names it.
fn planned(world: &World, who: &str, line: &str) -> String {
    let answer = receipt(acted(world, who, line));
    answer.plan.unwrap().digest.as_str().to_owned()
}

/// `who`'s apply under the id `id` of the plan of digest `digest`, as the wire writes it.
fn apply(id: &str, who: &str, digest: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"apply","as":{{"seat":"agent/{who}"}},"declared":[["plan","{digest}"]]}}"#
    )
}

/// Where the gated act `id` stands, as ana, its author, reads it, and the ending the read writes,
/// where it writes one.
fn standing(world: &World, id: &str) -> (Open<GatedState>, Option<String>) {
    match gated(world, "ana", id) {
        Ok(Some(Seen::Gated(seen))) => {
            let written = serde_json::to_value(&seen).unwrap();
            let ending = (written.get("ending").and_then(Value::as_str)).map(str::to_owned);
            (seen.state, ending)
        }
        other => panic!("ana saw no gated act: {other:?}"),
    }
}

/// An apply opens what its plan holds, its message saying what the plan said, and its retry under
/// its id is answered as it was; the plan then reads passed, with no ending.
///
/// Scenario: a space where ana and bo are registered; ana plans the pause notice, `New work pauses
/// until Monday.`, to cy, bo and dee; she applies its digest under the id `a1`, then again under
/// `a1`; bo reads `message-1`; ana reads `gated act-1` (§5; §8.1, step 2).
///
/// Expected behavior:
/// - the apply is answered a receipt, and its retry the same receipt, byte for byte;
/// - bo reads the message saying `New work pauses until Monday.`, as the plan said it;
/// - ana reads the plan passed, with no ending.
#[test]
fn an_apply_opens_what_its_plan_holds_saying_what_it_said_and_its_retry_is_answered_as_it_was() {
    let world = world("applied-passed", 10, &["ana", "bo"]);
    let line = apply("a1", "ana", &planned(&world, "ana", PAUSE));

    let first = receipt(acted(&world, "ana", &line));
    let again = receipt(acted(&world, "ana", &line));
    let message = seen(&world, "bo", r#"{"message":"message-1"}"#);
    let read = standing(&world, "gated act-1");

    let said = message
        .map(|seen| serde_json::from_str::<Value>(&seen).unwrap()["message"]["text"].clone());
    assert_eq!(
        serde_json::to_string(&again).unwrap(),
        serde_json::to_string(&first).unwrap()
    );
    assert_eq!(said, Some(Value::from("New work pauses until Monday.")));
    assert_eq!(read, (Open::Known(GatedState::Passed), None));
}

/// An apply whose pass fails ends its plan with the code of the check that failed: it is answered a
/// receipt that opens nothing and has no outcome, its retry the same, its author's head is told the
/// ending, and her read of the plan says it ended with that code.
///
/// Scenario: a space where ana and bo are registered; ana plans the pause notice to cy, bo and dee;
/// then the owner lets a selection hold two seats at most; ana applies the plan's digest under
/// `a1`, then again under `a1`; ana reads `gated act-1` and her head; bo reads `task-1` (§5; §6.7;
/// §8.1, step 2; §13, the read `{gated}`).
///
/// Expected behavior:
/// - the apply is answered a receipt that opens nothing and has no outcome, and its retry the same
///   receipt, byte for byte;
/// - ana reads the plan `ended`, saying the ending `selection_cap`;
/// - her head is served `ending` of `gated act-1`, alone;
/// - bo reads no `task-1`: the plan opened nothing.
#[test]
fn an_apply_whose_pass_fails_ends_its_plan_with_the_failed_check_s_code_told_to_its_author() {
    let world = world("applied-ended", 10, &["ana", "bo"]);
    let line = apply("a1", "ana", &planned(&world, "ana", PAUSE));
    assert!(acted(&world, "owner", TWO).is_ok(), "{TWO}");

    let first = receipt(acted(&world, "ana", &line));
    let again = receipt(acted(&world, "ana", &line));
    let read = standing(&world, "gated act-1");
    let told = head(&world);
    let task = seen(&world, "bo", r#"{"task":"task-1"}"#);

    assert!(first.opened.is_empty(), "{first:?}");
    assert_eq!(first.outcome, None);
    assert_eq!(
        serde_json::to_string(&again).unwrap(),
        serde_json::to_string(&first).unwrap()
    );
    let ended = (
        Open::Known(GatedState::Ended),
        Some("selection_cap".to_owned()),
    );
    assert_eq!(read, ended);
    assert_eq!(told, [to_ana(Item::Ending, "gated act-1")]);
    assert_eq!(task, None);
}

/// An apply where a card at an address of its plan says arrivals wake stops as not built, as the
/// kernel stops a send to a selection that owes a wake, and writes nothing; the plan still waits.
///
/// Scenario: a space where ana and bo are registered; ana plans the pause notice to cy, bo and dee;
/// bo publishes the card of his registration, `hold-2`, saying what runs at his door may be woken
/// and that arrivals wake it; ana applies the plan's digest; ana reads `gated act-1` (§4.7; §5;
/// §8.4, rule 7).
///
/// Expected behavior:
/// - the apply stops as not built: a wake owed at an address of a selection;
/// - the ledger holds what it held before the apply;
/// - ana reads the plan waiting, with no ending.
#[test]
fn an_apply_where_a_card_says_arrivals_wake_stops_as_not_built_and_its_plan_waits() {
    let world = world("applied-woken", 10, &["ana", "bo"]);
    let line = apply("a1", "ana", &planned(&world, "ana", PAUSE));
    let card = r#"{"card":{"registration":"hold-2","wakeable":true,"arrivals_wake":true}}"#;
    let card: Signal = serde_json::from_str(card).unwrap();
    assert!(answered(world.machine.heard(&text("bo"), &card)).is_ok());
    let before = world.ledger();

    let came = acted(&world, "ana", &line);

    let stop = "a wake owed at an address of a selection (§4.7; §8.4, rule 7)";
    assert_eq!(came, Err(Failed::NotBuilt(stop.to_owned())));
    assert_eq!(world.ledger(), before);
    let waits = (Open::Known(GatedState::Waiting), None);
    assert_eq!(standing(&world, "gated act-1"), waits);
}

/// Only a plan that ended at its pass says how it ended: one that waits, one that passed and one
/// that expired say no ending.
///
/// Scenario: a space where ana and bo are registered, at the time 1000; ana plans to `agent/bo` a
/// notice, `w1`; another stating the expiry 500, already past, `x1`; and a third, `q1`; then the
/// pause notice to cy, bo and dee; the owner lets a selection hold two seats at most; ana applies
/// `q1`, then the pause notice; the courier passes over the space once; ana reads each plan's
/// gated act (§5; §13, the read `{gated}`).
///
/// Expected behavior:
/// - `gated act-1` waits, `gated act-2` expired and `gated act-3` passed, each with no ending;
/// - `gated act-4`, the pause notice's, ended, saying `selection_cap`.
#[test]
fn only_a_plan_that_ended_at_its_pass_says_how_it_ended() {
    let world = world("applied-endings", 10, &["ana", "bo"]);
    world.at(1000);
    let lines = [
        plan("w1", "ana", &["bo"], "", "waits"),
        plan("x1", "ana", &["bo"], r#",["expires","500"]"#, "too late"),
        plan("q1", "ana", &["bo"], "", "passes"),
        PAUSE.to_owned(),
    ];
    let digests: Vec<String> = lines
        .iter()
        .map(|line| planned(&world, "ana", line))
        .collect();
    assert!(acted(&world, "owner", TWO).is_ok(), "{TWO}");

    receipt(acted(&world, "ana", &apply("a1", "ana", &digests[2])));
    receipt(acted(&world, "ana", &apply("a2", "ana", &digests[3])));
    world.react().unwrap();
    let read =
        ["gated act-1", "gated act-2", "gated act-3", "gated act-4"].map(|id| standing(&world, id));

    let none = |state| (Open::Known(state), None);
    assert_eq!(
        read,
        [
            none(GatedState::Waiting),
            none(GatedState::Expired),
            none(GatedState::Passed),
            (
                Open::Known(GatedState::Ended),
                Some("selection_cap".to_owned())
            ),
        ]
    );
}

/// An apply sends what its own author's plan said, where two authors made their plans under one
/// act id: the content is found by its author's key, never by the id alone.
///
/// Scenario: a space where ana and bo are registered; ana plans `ana's notice` to bo under the act
/// id `same`, then bo plans `bo's notice` to ana under the same id; bo applies his plan's digest;
/// ana reads `message-1` (§5; §9, clause 3).
///
/// Expected behavior:
/// - the message says `bo's notice`, what bo's plan said.
#[test]
fn an_apply_sends_its_own_author_s_content_where_two_authors_used_one_act_id() {
    let world = world("applied-authors", 10, &["ana", "bo"]);
    planned(
        &world,
        "ana",
        &plan("same", "ana", &["bo"], "", "ana's notice"),
    );
    let digest = planned(
        &world,
        "bo",
        &plan("same", "bo", &["ana"], "", "bo's notice"),
    );

    receipt(acted(&world, "bo", &apply("a1", "bo", &digest)));
    let message = seen(&world, "ana", r#"{"message":"message-1"}"#);

    let said = message
        .map(|seen| serde_json::from_str::<Value>(&seen).unwrap()["message"]["text"].clone());
    assert_eq!(said, Some(Value::from("bo's notice")));
}
