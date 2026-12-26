// SPDX-License-Identifier: Apache-2.0
//! A task its runtime took before its door opened, and gave back about a stop of the server (§3.3,
//! rule 5; §8.2, step 10): the server started again rings it.

use super::super::held::moved;
use super::super::regions::Door;
use super::super::running::{RULE, Running, act, dev, registration};
use super::late::{opened, sent};
use super::missing;

/// A task taken with no bell and given back is rung by a server started again, whether it was given
/// back before the stop or after it.
///
/// Scenario: the built program on a directory of the test's own, on the held clock. ana sends one
/// task to each of bo and cy, who take them with no door open and then each open a door on this
/// machine that answers `taken`. bo gives its task back, the program is killed and started again on
/// the same directory, and cy gives its task back. The clock is then moved past a hand's wait, 30
/// seconds, and past the next attempt a minute after: where the kill came between a hand and its
/// bell, the hand runs out first, and its key is tried again.
///
/// Expected behavior:
/// - bo's door is rung bo's task, and cy's door cy's.
#[test]
fn a_task_given_back_about_a_stop_is_rung_by_the_server_started_again() {
    let data = missing("munus-given-back");
    let words = [
        "--port",
        "0",
        "--clock",
        "held",
        "--data",
        data.to_str().unwrap(),
    ];
    let mut first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    let ana = first.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let mut doors = [("bo", Door::open()), ("cy", Door::open())];
    let tasks: Vec<String> = (doors.iter())
        .map(|(who, door)| {
            (first.client(who).act(&dev(), &registration(who))).unwrap();
            let task = sent(&first, who);
            on(&first, who, "take", &task);
            opened(&first, who, door);
            task
        })
        .collect();
    on(&first, "bo", "release", &tasks[0]);
    first.killed();

    let second = Running::start(&words);
    on(&second, "cy", "release", &tasks[1]);
    let now = moved(&second, 0).1.unwrap();
    let later = [31, 95].map(|after| moved(&second, now + after).0);
    let rung: Vec<Vec<String>> = (doors.iter_mut()).map(|(_, door)| door.rung(1)).collect();

    assert_eq!(later, [200, 200]);
    assert_eq!(
        rung,
        tasks.into_iter().map(|task| vec![task]).collect::<Vec<_>>()
    );
}

/// `who`'s act `verb` on `task`, as its own agent's seat, on `running`.
fn on(running: &Running, who: &str, verb: &str, task: &str) {
    let line = format!(
        r#"{{"id":"{verb}-{who}","act":"{verb}","as":{{"seat":"agent/{who}"}},"declared":[["task","{task}"]]}}"#
    );
    running.client(who).act(&dev(), &act(&line)).unwrap();
}
