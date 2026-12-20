// SPDX-License-Identifier: Apache-2.0
//! A send to a list through the built program against a running munus, each next action taken as
//! it is printed: the send's, the read of its first task; the read's, the wait on the message the
//! tasks copy; and that wait lists every address, in the order sent.

use serde_json::Value;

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

/// A send to a list leads, by its next action and then the read's, to what became of each address,
/// each line the program printed taken as it is.
///
/// Scenario: a running munus whose owner declares the role `agent`, open to any principal and keyed
/// by seat; `ana` starts a session and sends `status` to `agent/k4`, `k0`, `k3`, `k1` and `k2`, in
/// that order, in one act; then runs the line of the send's one next action, and then the line of
/// the read's.
///
/// Expected behavior:
/// - the send opens five tasks, and offers one next action, the read of its first task;
/// - the read offers one, the wait on the message that task copies, for no second;
/// - that wait lists five tasks, each at its address, in the order sent.
#[test]
fn a_send_to_a_list_leads_by_its_next_actions_to_what_became_of_each_address() {
    let place = Place::made("listed");
    let (_running, port) = served(&place);
    let port = port.to_string();
    let setup = leaf(&place, "setup", &rule_of(&port, &["agent"]));
    ran(&place, &["register", "--data", "data", "--port", &port]);
    let sent = ran(
        &place,
        &[&["send"][..], &TO[..], &["--text", "status"]].concat(),
    );
    let to_read = next(&sent);
    let read = ran(&place, &to_read);
    let to_wait = next(&read);
    let waited = ran(&place, &to_wait);

    let tasks: Vec<&str> = (sent["result"]["opened"].as_array().into_iter().flatten())
        .filter(|fact| fact["kind"] == "task")
        .filter_map(|fact| fact["fact"].as_str())
        .collect();
    assert_eq!(setup["ok"], true, "{setup}");
    assert_eq!(tasks.len(), TO.len(), "{sent}");
    assert_eq!(to_read, ["read", "task", tasks[0]]);
    let message = read["result"]["task"]["message"]
        .as_str()
        .unwrap_or_default();
    assert_eq!(to_wait, ["wait", message, "--seconds", "0"]);
    let listed: Vec<&str> = (waited["result"]["seen"].as_array().into_iter().flatten())
        .filter_map(|seen| seen["task"]["to"].as_str())
        .collect();
    assert_eq!(listed, TO, "{waited}");
}
