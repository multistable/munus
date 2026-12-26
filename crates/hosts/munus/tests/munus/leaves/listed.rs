// SPDX-License-Identifier: Apache-2.0
//! A send to a list through the built program against a running munus, its next action taken as it
//! is printed: the read now of the message its receipt names, the root of its copies (§4.7), which
//! lists every address's task by its id, in the order sent, led by their counts.

use serde_json::{Value, json};

use super::{Place, leaf, rule_of, served};

/// The addresses the send names, in its order, which is no order of their keys.
const TO: [&str; 5] = ["agent/k4", "agent/k0", "agent/k3", "agent/k1", "agent/k2"];

/// Returns the words after `munus` of the one next action `line` offers.
fn next(line: &Value) -> Vec<String> {
    let offered = line["next_actions"].as_array().cloned().unwrap_or_default();
    assert_eq!(offered.len(), 1, "one next action: {line}");
    let command = offered[0]["command"].as_str().unwrap_or_default();
    let words = command.strip_prefix("munus ").unwrap_or_default();
    words.split(' ').map(str::to_owned).collect()
}

/// Runs `words` as ana in `place`, and returns the line it printed, which must be `ok`.
fn ran<W: AsRef<str>>(place: &Place, words: &[W]) -> Value {
    let words: Vec<&str> = words.iter().map(AsRef::as_ref).collect();
    let line = leaf(place, "ana", &words);
    assert_eq!(line["ok"], true, "{words:?}: {line}");
    line
}

/// A send to a list leads, by its next action, to what became of each address, the line the
/// program printed taken as it is: each address's task, by an id that a read takes.
///
/// Scenario: a running munus whose owner declares the role `agent`, open to any principal and keyed
/// by seat; `ana` starts a session and sends `hello` to `agent/k3` alone, which opens a task and a
/// message before the list's; then sends `status` to `agent/k4`, `k0`, `k3`, `k1` and `k2`, in
/// that order, in one act; then runs the line of the send's one next action; then `munus read task
/// <id>` of each id that line lists (§1.3, §4.7).
///
/// Expected behavior:
/// - the send names one message, the root of its copies, and offers one next action, the wait on
///   that message for no second;
/// - that wait lists five tasks, each by an id of its own, at its address, in the order sent, led
///   by their counts: five tasks, five waiting, none ended;
/// - each id, read, is a task at the address the wait listed it at, of the list's message: never
///   the first send's task at `agent/k3`.
#[test]
fn a_send_to_a_list_leads_by_its_next_actions_to_what_became_of_each_address() {
    let place = Place::made("listed");
    let (_running, port) = served(&place);
    let port = port.to_string();
    let setup = leaf(&place, "setup", &rule_of(&port, &["agent"]));
    ran(
        &place,
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    );
    ran(&place, &["send", "agent/k3", "--text", "hello"]);
    let sent = ran(
        &place,
        &[&["send"][..], &TO[..], &["--text", "status"]].concat(),
    );
    let to_wait = next(&sent);
    let waited = ran(&place, &to_wait);

    let opened: Vec<(&str, &str)> = (sent["result"]["opened"].as_array().into_iter().flatten())
        .filter_map(|fact| Some((fact["kind"].as_str()?, fact["fact"].as_str()?)))
        .collect();
    assert_eq!(setup["ok"], true, "{setup}");
    let [("message", message)] = opened.as_slice() else {
        panic!("the send names no one message: {sent}");
    };
    assert_eq!(to_wait, ["wait", *message, "--seconds", "0"]);
    let listed: Vec<(&str, &str)> = (waited["result"]["seen"].as_array().into_iter().flatten())
        .filter_map(|seen| Some((seen["task"]["id"].as_str()?, seen["task"]["to"].as_str()?)))
        .collect();
    let (ids, to): (Vec<&str>, Vec<&str>) = listed.iter().copied().unzip();
    assert_eq!(to, TO, "{waited}");
    let mut distinct = ids.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), TO.len(), "{waited}");
    let counts = json!({ "tasks": 5, "position": { "waiting": 5 }, "ending": {} });
    assert_eq!(waited["result"]["counts"], counts, "{waited}");
    for (id, at) in listed {
        let read = ran(&place, &["read", "task", id]);
        assert_eq!(read["result"]["task"]["to"], at, "{read}");
        assert_eq!(read["result"]["task"]["message"], *message, "{read}");
    }
}

/// A send to a list of one address is answered by the server with its one task, and offers the wait
/// on that task, as a send to one word does.
///
/// Scenario: a running munus whose owner declares the role `agent`, open to any principal and keyed
/// by seat; `ana` starts a session and sends `status` with `--to-file one.txt`, the file holding the
/// one line `agent/k0` (§4.7: a selection of one opens one task, and its receipt names it).
///
/// Expected behavior:
/// - the receipt names one task;
/// - the send's one next action is the wait on that task.
#[test]
fn a_send_to_a_list_of_one_address_offers_the_wait_on_its_task() {
    let place = Place::made("one");
    let (_running, port) = served(&place);
    let port = port.to_string();
    let setup = leaf(&place, "setup", &rule_of(&port, &["agent"]));
    ran(
        &place,
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    );
    std::fs::write(place.path().join("one.txt"), "agent/k0\n").unwrap();
    let sent = ran(
        &place,
        &["send", "--to-file", "one.txt", "--text", "status"],
    );

    let opened: Vec<(&str, &str)> = (sent["result"]["opened"].as_array().into_iter().flatten())
        .filter_map(|fact| Some((fact["kind"].as_str()?, fact["fact"].as_str()?)))
        .collect();
    assert_eq!(setup["ok"], true, "{setup}");
    let [("task", task)] = opened.as_slice() else {
        panic!("the send names no one task: {sent}");
    };
    assert_eq!(next(&sent), ["wait", *task]);
}
