// SPDX-License-Identifier: Apache-2.0
//! A seat where more waits than a page holds, through the built program against a running munus:
//! `munus read seat`, `munus read head` and `munus wait seat` print a hundred, the lines the reads
//! offer print the rest, and `munus pull` takes them all.

use serde_json::Value;
use wire::Natural;

use super::planned::{next, ran, seated};
use super::{Place, served_as};
use crate::serve::running::{act, dev};

/// The limits that let one agent send another as many tasks as the test's seat holds.
const LIMITS: &str =
    r#"{"limit for a pair":"1000/24h","rate":"1000/1h","burst":"1000/1m","unattended":"1000"}"#;

/// How many items the list at `pointer` of what `line` printed holds.
fn count(line: &Value, pointer: &str) -> Option<usize> {
    (line["result"].pointer(pointer).and_then(Value::as_array)).map(Vec::len)
}

/// Where 101 tasks wait at a seat, its reads print a hundred and then one, its wait a hundred, and
/// its pull every task.
///
/// Scenario: a running munus with limits past 101; ana sends bo 101 tasks; bo runs `munus read
/// seat` and the line it offers, `munus read head` and the line it offers, `munus wait seat`, the
/// `more` of the first as `--after` of `munus read head`, and `munus pull`.
///
/// Expected behavior:
/// - each read prints a hundred, then one and offers nothing more; the counts say 101 each time;
/// - the wait prints a hundred, and offers `munus read seat`;
/// - the seat's `more` is refused `malformed` to the head's read, its words naming `after`;
/// - the pull shows 101.
#[test]
fn a_seat_of_101_tasks_is_printed_in_two_pages_and_pulled_whole() {
    let place = Place::made("paged");
    let serving = served_as(&place, (0, &[]), &[("MUNUS_CHARTER_LIMITS", LIMITS)]);
    let (running, _) = seated(&place, &["ana", "bo"], serving);
    let ana = running.client("ana");
    for nth in 1..=101 {
        let line = format!(
            r#"{{"id":"s{nth}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"task {nth}"}}"#
        );
        let sent = ana.act(&dev(), &act(&line));
        assert!(sent.is_ok(), "{line}: {sent:?}");
    }

    let seat = ran(&place, "bo", &["read", "seat"]);
    let seat_rest = ran(&place, "bo", &next(&seat));
    let head = ran(&place, "bo", &["read", "head"]);
    let head_rest = ran(&place, "bo", &next(&head));
    let waited = ran(&place, "bo", &["wait", "seat"]);
    let more = seat["result"]["seat"]["more"].as_str().unwrap_or_default();
    let wrong = ran(&place, "bo", &["read", "head", "--after", more]);
    let pulled = ran(&place, "bo", &["pull"]);

    let pages = |lines: [&Value; 2], list: &str| lines.map(|line| count(line, list));
    assert_eq!(
        pages([&seat, &seat_rest], "/seat/waiting"),
        [Some(100), Some(1)]
    );
    assert_eq!(
        pages([&head, &head_rest], "/head/items"),
        [Some(100), Some(1)]
    );
    for page in [&seat, &seat_rest] {
        let unattended = serde_json::to_value(Natural::from(101)).unwrap();
        assert_eq!(page["result"]["seat"]["unattended"], unattended);
    }
    for last in [&seat_rest, &head_rest] {
        assert_eq!(last["next_actions"], serde_json::json!([]), "{last}");
    }
    assert_eq!(count(&waited, "/seen/0/seat/waiting"), Some(100));
    assert_eq!(next(&waited), ["read", "seat"]);
    assert_eq!(wrong["error"]["reason"], "malformed", "{wrong}");
    let said = wrong["error"]["details"]["said"]
        .as_str()
        .unwrap_or_default();
    assert!(said.starts_with("`after` is"), "{wrong}");
    assert_eq!(count(&pulled, "/pull/shown"), Some(101));
}
