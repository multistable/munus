// SPDX-License-Identifier: Apache-2.0
//! A server that stops with a bell out at each of several doors, and is started again once every
//! one of them has run out (§8.2, steps 5 and 10; §8.4, rule 3).

use wire::Signal;

use super::super::held::moved;
use super::super::regions::Door;
use super::super::running::{RULE, Running, act, dev, registration};
use super::missing;

/// How many doors a bell is out at.
const DOORS: usize = 8;

/// A server started late, with a bell out at each of eight doors, rings every one of them again,
/// and a door opened since.
///
/// Scenario: the built program on a directory of the test's own, on the held clock. Eight agents
/// register, and each opens a door on this machine whose answer to a bell is no answer the plane
/// knows, so its bell stays out until its wait ends; ana sends one task to each. Once every door
/// was rung, the program is killed, and started again on the same directory, where the clock moves
/// a day on. Then bo registers, opens a door that answers `taken`, and ana sends bo a task.
///
/// Expected behavior:
/// - each of the eight doors is rung the task it was rung first, once more;
/// - bo's door is rung bo's task;
/// - the log has no line `courier.failed`.
#[test]
fn a_server_stopped_with_bells_out_at_eight_doors_rings_them_all_again_once_started_late() {
    let data = missing("munus-late");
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
    let mut doors: Vec<Door> = (0..DOORS).map(|_| Door::answering(|_| "none")).collect();
    let asked: Vec<String> = (doors.iter().enumerate())
        .map(|(place, door)| {
            let who = format!("d{place}");
            opened(&first, &who, door);
            sent(&first, &who)
        })
        .collect();
    let once: Vec<Vec<String>> = doors.iter_mut().map(|door| door.rung(1)).collect();
    first.killed();

    let second = Running::start(&words);
    let now = moved(&second, 0).1.unwrap();
    let late = moved(&second, now + 86_400);
    let again: Vec<Vec<String>> = doors.iter_mut().map(|door| door.rung(2)).collect();
    let mut bo = Door::open();
    opened(&second, "bo", &bo);
    let last = sent(&second, "bo");
    let bells = bo.rung(1);

    assert_eq!(late, (200, Some(now + 86_400)));
    let rung = |times| -> Vec<Vec<String>> {
        (asked.iter())
            .map(|task| vec![task.clone(); times])
            .collect()
    };
    assert_eq!((once, again), (rung(1), rung(2)));
    assert_eq!(bells, [last]);
    let log = second.out_once(|_| true);
    assert!(!log.contains("courier.failed"), "{log}");
}

/// Registers `who` at `agent/<who>` on `running`, and opens `door` there.
pub(super) fn opened(running: &Running, who: &str, door: &Door) {
    let client = running.client(who);
    let receipt = client.act(&dev(), &registration(who)).unwrap();
    let opening = format!(
        r#"{{"door":{{"registration":"{}","url":"{}"}}}}"#,
        receipt.opened[0].fact.as_str(),
        door.url()
    );
    let signal: Signal = serde_json::from_str(&opening).unwrap();
    client.signal(&dev(), &signal).unwrap();
}

/// Ana's send to `agent/<who>` on `running`, and the task it opened.
pub(super) fn sent(running: &Running, who: &str) -> String {
    let send = format!(
        r#"{{"id":"a-{who}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/{who}"],"content":"status?"}}"#
    );
    let receipt = running.client("ana").act(&dev(), &act(&send)).unwrap();
    receipt.opened[0].fact.as_str().to_owned()
}
