// SPDX-License-Identifier: Apache-2.0
//! An act that came too late, through the wire: its receipt says how its task had already ended, at
//! the act and at its retry, and the receipt of an act in its time says nothing of it.

use munus_machine::Acted;
use wire::{Ending, Open, Receipt};

use super::super::signals::taken;
use super::super::spoken;
use super::{BY_NOON, acting, field, lands};
use crate::space::World;

/// The receipt that bo's act `line` is answered.
fn receipt(world: &World, line: &str) -> Receipt {
    match spoken(world, "bo", line) {
        Ok(Acted::Receipt(receipt)) => receipt,
        other => panic!("{line}: {other:?}"),
    }
}

/// Bo's report that `task` is complete, under the id `id`, as the wire writes it.
fn complete(id: &str, task: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"report","as":{{"seat":"agent/bo"}},"declared":["completion",["task","{task}"]]}}"#
    )
}

/// The receipt of an answer, or of a completion report, whose task had already ended says how it
/// ended, and so does the receipt of its retry: its author never reads that it landed as the task's
/// answer.
///
/// Scenario: for each way a task ends under bo, who took it, a space of its own: ana cancels
/// `task-1`; bo refuses it; bo answers it; or `task-3`, sent with the deadline 600, ends at 600 by
/// its deadline. Then bo answers the task, makes the same answer again under its id, and reports
/// the task complete, all through the wire.
///
/// Expected behavior:
/// - each of the three receipts says `late`, with the task's ending: `canceled`, `refused`,
///   `completed` and `expired`;
/// - the task reads ended as it was before.
#[test]
fn the_receipt_of_an_act_that_came_too_late_says_how_its_task_had_ended() {
    let refused = r#"{"id":"m1","act":"refuse","as":{"seat":"agent/bo"},"declared":[["reason","declined"],["task","task-1"]]}"#;
    let canceled = acting("ana", "m1", "cancel", "task-1", "");
    let completed = acting("bo", "m1", "answer", "task-1", r#","content":"green""#);
    let held = acting("bo", "m1", "take", "task-3", "");
    for (word, ending, task, ends) in [
        (
            "canceled",
            Ending::Canceled,
            "task-1",
            vec![("ana", canceled.as_str())],
        ),
        ("refused", Ending::Refused, "task-1", vec![("bo", refused)]),
        (
            "completed",
            Ending::Completed,
            "task-1",
            vec![("bo", completed.as_str())],
        ),
        (
            "expired",
            Ending::Expired,
            "task-3",
            vec![("ana", BY_NOON), ("bo", held.as_str())],
        ),
    ] {
        let world = taken(&format!("late-{word}"));
        for (who, line) in ends {
            lands(&world, who, line);
        }
        if ending == Ending::Expired {
            world.at(600);
        }
        let answer = acting("bo", "m2", "answer", task, r#","content":"all green""#);

        let first = receipt(&world, &answer);
        let again = receipt(&world, &answer);
        let report = receipt(&world, &complete("m3", task));

        assert_eq!(first.late, Some(Open::Known(ending)), "{word}");
        assert_eq!(again, first, "{word}");
        assert_eq!(report.late, Some(Open::Known(ending)), "{word}");
        assert_eq!(
            field(&world, task, "ending").as_deref(),
            Some(word),
            "{word}"
        );
    }
}

/// The receipt of an act in its time says nothing of being late.
///
/// Scenario: bo, who took `task-1` and `task-2`, answers the first and reports the second complete,
/// then makes the same answer again under its id, through the wire.
///
/// Expected behavior:
/// - none of the three receipts says `late`.
#[test]
fn the_receipt_of_an_act_in_its_time_says_nothing_of_being_late() {
    let world = taken("late-in-time");
    let answer = acting("bo", "m1", "answer", "task-1", r#","content":"green""#);

    let receipts = [
        receipt(&world, &answer),
        receipt(&world, &complete("m2", "task-2")),
        receipt(&world, &answer),
    ];

    assert_eq!(receipts.map(|receipt| receipt.late), [None, None, None]);
}
