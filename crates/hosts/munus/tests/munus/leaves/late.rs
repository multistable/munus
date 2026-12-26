// SPDX-License-Identifier: Apache-2.0
//! An answer that came after its task had ended, which its line says, and the line of its retry.

use serde_json::{Value, json};

use super::kept::kept_answer;
use super::{Place, leaf, opened, rule_of, served};

/// An answer, or a completion report, of a task that had already ended is told so: its receipt says
/// how the task ended, and the line's next action reads the task; `again` is told the same.
///
/// Scenario: a running munus whose owner declares the role `agent`; `ana` and `bo` each start a
/// session. `ana` sends `bo` a message, `bo` takes it, and `ana` cancels it; then `bo` runs `munus
/// answer <task> --text done` and `munus report <task> --complete`, and once more the answer kept
/// as a lost reply leaves it, through `munus again <id>`.
///
/// Expected behavior:
/// - each of the three prints `ok: true` and exits 0, its receipt's `late` the ending `canceled`;
/// - each one's one next action is `munus read task <task>`, which reads the task as canceled, with
///   no answer;
/// - the cancel's own receipt, in its time, says nothing of `late`.
#[test]
fn an_answer_that_came_too_late_is_told_how_its_task_had_ended() {
    let place = Place::made("late");
    let (_running, port) = served(&place);
    let port = port.to_string();
    leaf(&place, "setup", &rule_of(&port, &["agent"]));
    for key in ["ana", "bo"] {
        leaf(
            &place,
            key,
            &[
                "register", "--role", "agent", "--data", "data", "--port", &port,
            ],
        );
    }
    let task = opened(&leaf(
        &place,
        "ana",
        &["send", "agent/bo", "--text", "status?"],
    ));
    leaf(&place, "bo", &["take", &task]);

    let canceled = leaf(&place, "ana", &["cancel", &task]);
    let answered = leaf(&place, "bo", &["answer", &task, "--text", "done"]);
    let reported = leaf(&place, "bo", &["report", &task, "--complete"]);
    let id = kept_answer(&place, &port, &task);
    let again = leaf(&place, "bo", &["again", &id]);
    let read = leaf(&place, "bo", &["read", "task", &task]);

    for line in [&answered, &reported, &again] {
        assert_eq!(line["ok"], true, "{line}");
        assert_eq!(line["result"]["late"], "canceled", "{line}");
        let commands: Vec<&Value> = (line["next_actions"].as_array().unwrap().iter())
            .map(|next| &next["command"])
            .collect();
        assert_eq!(commands, [&json!(format!("munus read task {task}"))]);
    }
    assert!(canceled["result"].get("late").is_none(), "{canceled}");
    assert_eq!(read["result"]["task"]["ending"], "canceled", "{read}");
    assert!(read["result"]["task"].get("answer").is_none(), "{read}");
}
