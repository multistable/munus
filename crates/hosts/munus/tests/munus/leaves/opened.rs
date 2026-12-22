// SPDX-License-Identifier: Apache-2.0
//! What a kept development server's ready line offers, run as the built program prints it: the
//! start of a session, then the owner's rule that lets a second key take a seat of `agent`, which
//! the first start's role admits to no other key.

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

/// A kept development server's ready line offers the start of a session, then the owner's rule
/// that lets every key take a seat of `agent`, its owner named; run as printed, the rule lets a
/// second key start, which it is refused before.
///
/// Scenario: a running munus on the data directory `data`, its space `dev` owned by `boss`, with
/// no charter; its ready line's first next action run as printed as `walk`; then `bo`'s start,
/// `munus register --data data --port <its port> --space dev`; then the ready line's second next
/// action run as printed; then `bo`'s start again.
///
/// Expected behavior:
/// - the ready line offers two next actions: the start, then, asserted whole, `munus rule agent
///   --data <the directory, whole> --port <its port> --space dev --owner boss --eligible any
///   --scope key`;
/// - run as printed, the start takes `agent/walk`;
/// - `bo`'s first start is refused `not_eligible`;
/// - run as printed, the rule lands, and `bo`'s start again takes `agent/bo`.
#[test]
fn the_ready_line_s_rule_lets_a_second_key_start() {
    let place = Place::made("opened");
    let words = [
        "--data", "data", "--port", "0", "--space", "dev", "--owner", "boss",
    ];
    let running = Running::start_in(place.path(), &words);
    let ready = running.ready().unwrap();
    let port = running.address().port().to_string();
    let next = ready["next_actions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let command = |at: usize| next.get(at).and_then(|one| one["command"].as_str());
    let data = place.path().join("data");
    let rule = format!(
        "munus rule agent --data {} --port {port} --space dev --owner boss --eligible any --scope key",
        data.display()
    );
    assert_eq!(next.len(), 2, "{ready}");
    assert_eq!(command(1), Some(rule.as_str()), "{ready}");

    let started = leaf(&place, "walk", &words_of(command(0).unwrap()));
    let bo = [
        "register", "--data", "data", "--port", &port, "--space", "dev",
    ];
    let refused = leaf(&place, "bo", &bo);
    let ruled = leaf(&place, "walk", &words_of(&rule));
    let admitted = leaf(&place, "bo", &bo);

    let seat = |answer: &Value| answer["result"]["register"]["seat"].clone();
    assert_eq!(seat(&started), "agent/walk", "{started}");
    assert_eq!(refused["error"]["reason"], "not_eligible", "{refused}");
    assert_eq!(ruled["ok"], true, "{ruled}");
    assert_eq!(seat(&admitted), "agent/bo", "{admitted}");
}
