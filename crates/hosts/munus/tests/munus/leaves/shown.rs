// SPDX-License-Identifier: Apache-2.0
//! What a turn's `attend` ends of what the turn showed, through the built program against a running
//! munus: each task shown that nothing else ended, whatever the order it was shown in and whatever
//! became of the one shown last (§4.6).

use serde_json::{Value, json};

use super::started_again::Fleet;

/// Returns the position and the ending's detail of `task`, as `ana` reads it.
fn read(fleet: &Fleet, task: &str) -> [Value; 2] {
    let read = fleet.ran("ana", &["read", "task", task]);
    ["position", "detail"].map(|name| read["task"][name].clone())
}

/// A task shown is completed by its turn's attend though a task before it on the seat's head was
/// shown after it.
///
/// Scenario: a running munus; `ana` sends `bo` two things; `bo` pulls the second by its id, and is
/// shown it alone; then pulls new work, and is shown both; and attends.
///
/// Expected behavior:
/// - both tasks read closed, completed by attention.
#[test]
fn tasks_shown_out_of_the_head_s_order_all_end_with_their_turn() {
    let fleet = Fleet::started("shown-order");
    let first = fleet.sent("the build is green");
    let second = fleet.sent("the review is in");

    fleet.ran("bo", &["take", &second]);
    let alone = fleet.ran("bo", &["pull", &second]);
    let both = fleet.pulled();
    fleet.ran("bo", &["attend"]);

    let shown = alone["pull"]["shown"].as_array().map(Vec::len);
    assert_eq!(
        (shown, &alone["pull"]["shown"][0]["task"]),
        (Some(1), &json!(second))
    );
    assert_eq!(both.as_array().map(Vec::len), Some(2), "{both}");
    let ended = [json!("closed"), json!("attention")];
    assert_eq!(
        [read(&fleet, &first), read(&fleet, &second)],
        [ended.clone(), ended]
    );
}

/// A task shown is completed by its turn's attend though the task shown last was answered.
///
/// Scenario: a running munus; `ana` sends `bo` two things; `bo` pulls, and is shown both; it answers
/// the second, and attends.
///
/// Expected behavior:
/// - the first reads closed, completed by attention; the second closed, completed by its answer.
#[test]
fn a_task_shown_before_one_that_was_answered_ends_with_its_turn() {
    let fleet = Fleet::started("shown-answered");
    let first = fleet.sent("the build is green");
    let second = fleet.sent("is the review in?");

    let both = fleet.pulled();
    fleet.ran("bo", &["answer", &second, "--text", "it is"]);
    fleet.ran("bo", &["attend"]);

    let sent = json!([[first, "the build is green"], [second, "is the review in?"]]);
    assert_eq!(both, sent);
    assert_eq!(read(&fleet, &first), [json!("closed"), json!("attention")]);
    assert_eq!(read(&fleet, &second), [json!("closed"), json!("answer")]);
}
