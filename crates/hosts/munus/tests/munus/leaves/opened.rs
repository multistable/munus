// SPDX-License-Identifier: Apache-2.0
//! A first message with no rule: what a kept development server's ready line offers, run as the
//! built program prints it, a second agent's start at a role of its own, and what each sends the
//! other; and what a send at a role nobody has started at is told to do, done.

use serde_json::Value;

use super::{Place, leaf};
use crate::serve::running::Running;

/// Returns the words after `munus` of `command`, a next action, which names no word a shell would
/// quote.
fn words_of(command: &str) -> Vec<&str> {
    assert!(!command.contains(['\'', '"', '\\']), "{command}");
    let mut words = command.split(' ');
    assert_eq!(words.next(), Some("munus"), "{command}");
    words.collect()
}

/// A running munus on the data directory `data` of `place`, its space `dev` owned by `boss`, with no
/// charter; and its port.
fn opened(place: &Place) -> (Running, String) {
    let words = [
        "--data", "data", "--port", "0", "--space", "dev", "--owner", "boss",
    ];
    let running = Running::start_in(place.path(), &words);
    let port = running.address().port().to_string();
    (running, port)
}

/// The seat that a start's `answer` took.
fn seat(answer: &Value) -> &Value {
    &answer["result"]["register"]["seat"]
}

/// A kept development server's ready line offers one start of a session, at a role it names; run as
/// printed it starts one, and with another role in its place a second key starts too, and the two
/// exchange a message, with no rule of the owner's.
///
/// Scenario: a running munus with no charter; its ready line's next action run as printed as
/// `walk`; then the same line as `bo`, `coder` in the place of `agent`; `bo` sends `agent/walk` a
/// question, which `walk` takes and answers.
///
/// Expected behavior:
/// - the ready line offers one next action, asserted whole: `munus register --role agent --data
///   <the directory, whole> --port <its port> --space dev`;
/// - run as printed, the start takes `agent/walk`, and with `coder` it takes `coder/bo`;
/// - the send, the take and the answer each land.
#[test]
fn the_ready_line_s_start_names_a_role_and_a_second_key_starts_at_its_own() {
    let place = Place::made("opened");
    let (running, port) = opened(&place);
    let ready = running.ready().unwrap();
    let next = ready["next_actions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let start = format!(
        "munus register --role agent --data {} --port {port} --space dev",
        place.path().join("data").display()
    );
    let offered: Vec<&str> = (next.iter())
        .filter_map(|one| one["command"].as_str())
        .collect();
    assert_eq!(offered, [start.as_str()], "{ready}");

    let walk = leaf(&place, "walk", &words_of(&start));
    let own = start.replace("--role agent", "--role coder");
    let bo = leaf(&place, "bo", &words_of(&own));
    let sent = leaf(
        &place,
        "bo",
        &["send", "agent/walk", "--text", "which file?"],
    );
    let task = super::opened(&sent);
    let taken = leaf(&place, "walk", &["take", &task]);
    let answered = leaf(&place, "walk", &["answer", &task, "--text", "this one"]);

    assert_eq!(
        (seat(&walk), seat(&bo)),
        (&"agent/walk".into(), &"coder/bo".into())
    );
    for line in [&sent, &taken, &answered] {
        assert_eq!(line["ok"], true, "{line}");
    }
}

/// A send at a role at which nobody has started is refused `undeclared`, and where the space's owner
/// has declared no role, what its fix says first clears it: an agent that has declared none starts
/// at the role.
///
/// Scenario: a running munus with no charter; `ana` starts at `planner` and sends `coder/bo` a note;
/// `bo` starts at `coder`; `ana` sends the note again.
///
/// Expected behavior:
/// - the first send is refused `undeclared`, its fix the registry's, which begins "Where the owner
///   declared no role, a principal with none starts at it.";
/// - `bo`'s start takes `coder/bo`, and the second send lands.
#[test]
fn a_send_at_a_role_nobody_started_at_lands_once_an_agent_starts_there() {
    let place = Place::made("unstarted");
    let (_running, port) = opened(&place);
    let start = |key: &str, role: &str| {
        let words = [
            "register", "--role", role, "--data", "data", "--port", &port, "--space", "dev",
        ];
        leaf(&place, key, &words)
    };
    let note = || leaf(&place, "ana", &["send", "coder/bo", "--text", "hello"]);

    let ana = start("ana", "planner");
    let refused = note();
    let bo = start("bo", "coder");
    let landed = note();

    assert_eq!(
        (seat(&ana), seat(&bo)),
        (&"planner/ana".into(), &"coder/bo".into())
    );
    assert_eq!(refused["error"]["reason"], "undeclared", "{refused}");
    let fix = refused["fix"].as_str().unwrap_or_default();
    assert!(
        fix.starts_with("Where the owner declared no role, a principal with none starts at it. "),
        "{refused}"
    );
    assert_eq!(landed["ok"], true, "{landed}");
}
