// SPDX-License-Identifier: Apache-2.0
//! A door opened over tasks that wait, while messages about them land, through the built program
//! (§8.2, step 10; §8.4, rule 2): each task is rung, though a message is recorded on it between the
//! door's opening and the courier's next pass.

use std::sync::mpsc::channel;

use serde_json::json;

use super::super::running::{act, dev};
use super::super::started::doctor::folder;
use super::reopened::{opened, rung, served};
use super::selected::Held;
use super::sent;

/// The owner's lines that let ana send every message at once.
const LIMIT: &str = r#"{"id":"o3","act":"rule","as":"owner","declared":[["limit",[["burst","100/1m"],["rate","500/1h"]]]]}"#;

/// How many messages ana sends about each task.
const MESSAGES: usize = 8;

/// Each task that waits when its door opens is rung, though messages about it land as it opens.
///
/// Scenario: ana sends a task to each of three keys under the runtime's registration, with no door
/// open; then for each task, at once, one message about it after another, and once the first of all
/// has landed the runtime opens its door, three hands at once, which holds its bells unanswered. The
/// clock does not move.
///
/// Expected behavior:
/// - the door is rung each of the three tasks.
#[test]
fn a_task_is_rung_though_messages_about_it_land_as_its_door_opens() {
    let door = Held::open(None);
    let (running, hold) = served(&folder("joined"));
    running.client("owner").act(&dev(), &act(LIMIT)).unwrap();
    let mut tasks =
        [("a1", "k1"), ("a2", "k2"), ("a3", "k3")].map(|(id, key)| (sent(&running, id, key), key));
    let (landed, lands) = channel();
    std::thread::scope(|scope| {
        for (task, key) in &tasks {
            let (ana, landed) = (running.client("ana"), landed.clone());
            scope.spawn(move || {
                for at in 0..MESSAGES {
                    let message = json!({"id": format!("{key}-{at}"), "act": "send",
                        "as": {"seat": "agent/ana"}, "content": format!("more, {at}"),
                        "declared": [format!("review/cases/{key}"), ["about", ["task", task]]]});
                    ana.act(&dev(), &act(&message.to_string())).unwrap();
                    landed.send(()).unwrap();
                }
            });
        }
        lands.recv().unwrap();
        opened(&running, &hold, &door, 3);
    });
    let mut bells = [rung(&door), rung(&door), rung(&door)];

    bells.sort();
    tasks.sort();
    assert_eq!(bells, tasks.map(|(task, _)| Some(task)));
}
