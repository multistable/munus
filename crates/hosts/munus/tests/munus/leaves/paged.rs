// SPDX-License-Identifier: Apache-2.0
//! A seat where more waits than a page holds, through the built program against a running munus:
//! `munus read seat`, `munus read head` and `munus wait seat` print a hundred, the lines the reads
//! offer print the rest, and `munus pull` shows them all.

use std::time::Duration;

use serde_json::Value;
use wire::{MadeAs, Natural, Read, Seen, Text, Thing};

use super::news::leads;
use super::planned::{next, ran, seated};
use super::{Place, opened, served_as};
use crate::serve::running::{Running, act, dev};

/// The limits that let one agent send another as many tasks as the test's seat holds.
pub(super) const LIMITS: &str =
    r#"{"limit for a pair":"1000/24h","rate":"1000/1h","burst":"1000/1m","unattended":"1000"}"#;

/// The longest a call of these tests waits, the command line's own: each act is written through to
/// the disk, which a busy machine may hold for seconds, and there are hundreds.
pub(super) const PATIENT: Duration = Duration::from_secs(30);

/// How many items the list at `pointer` of what `line` printed holds.
fn count(line: &Value, pointer: &str) -> Option<usize> {
    (line["result"].pointer(pointer).and_then(Value::as_array)).map(Vec::len)
}

/// A running munus in `place` with limits past 101, where ana and bo each start a session and ana
/// sent bo 101 tasks, which wait at his seat; and the tasks' ids.
fn crowded(place: &Place) -> (Running, Vec<String>) {
    let serving = served_as(place, (0, &[]), &[("MUNUS_CHARTER_LIMITS", LIMITS)]);
    let (running, _) = seated(place, &["ana", "bo"], serving);
    let ana = running.client("ana").deadline(PATIENT);
    let sent = (1..=101).map(|nth| {
        let line = format!(
            r#"{{"id":"s{nth}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"task {nth}"}}"#
        );
        let receipt = serde_json::to_value(ana.act(&dev(), &act(&line)).unwrap()).unwrap();
        opened(&serde_json::json!({ "result": receipt }))
    });
    let tasks = sent.collect();
    (running, tasks)
}

/// Where 101 tasks wait at a seat, its reads print a hundred and then one, its wait a hundred, and
/// a read that asks for no page, as a pull's does, is given them all.
///
/// Scenario: a running munus with limits past 101; ana sends bo 101 tasks; bo runs `munus read
/// seat` and the line it offers, `munus read head` and the line it offers, `munus wait seat`, and
/// the `more` of the first as `--after` of `munus read head`; then the seat is read as a pull reads
/// it, with no `first`. The pull itself is the next test's, so that each takes a share of the time.
///
/// Expected behavior:
/// - each read prints a hundred, then one and offers no page more; the counts say 101 each time;
/// - each read of the seat offers the pull of what waits there, then the page after it, where there
///   is one, then the seat's news;
/// - the wait prints a hundred, and offers `munus read seat`;
/// - the seat's `more` is refused `malformed` to the head's read, its words naming `after`;
/// - the read with no `first` is given 101 waiting.
#[test]
fn a_seat_of_101_tasks_is_printed_in_two_pages() {
    let place = Place::made("paged");
    let (running, _) = crowded(&place);

    let seat = ran(&place, "bo", &["read", "seat"]);
    let [pull, after, news] = &leads(&seat)[..] else {
        panic!("the pull, the next page, then the news: {seat}");
    };
    let seat_rest = ran(&place, "bo", after);
    let head = ran(&place, "bo", &["read", "head"]);
    let head_rest = ran(&place, "bo", &next(&head));
    let waited = ran(&place, "bo", &["wait", "seat"]);
    let more = seat["result"]["seat"]["more"].as_str().unwrap_or_default();
    let wrong = ran(&place, "bo", &["read", "head", "--after", more]);
    let bo = Text::new("agent/bo").unwrap();
    let read = Read::new(MadeAs::Seat(bo.clone()), Thing::Seat(bo));
    let whole = running
        .client("bo")
        .deadline(PATIENT)
        .read(&dev(), &read)
        .unwrap();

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
    let both = [vec!["pull"], vec!["read", "news"]];
    assert_eq!([pull, news], [&both[0], &both[1]], "{seat}");
    assert_eq!(leads(&seat_rest), both, "{seat_rest}");
    assert_eq!(
        head_rest["next_actions"],
        serde_json::json!([]),
        "{head_rest}"
    );
    assert_eq!(count(&waited, "/seen/0/seat/waiting"), Some(100));
    assert_eq!(next(&waited), ["read", "seat"]);
    assert_eq!(wrong["error"]["reason"], "malformed", "{wrong}");
    let said = wrong["error"]["details"]["said"]
        .as_str()
        .unwrap_or_default();
    assert!(said.starts_with("`after` is"), "{wrong}");
    let Seen::Seat(whole) = whole else {
        panic!("no seat: {whole:?}");
    };
    assert_eq!(whole.waiting.len(), 101);
}

/// Where a seat holds 101 tasks, its session's first pull shows every one, and not a page of them.
///
/// Scenario: as above; bo's registration takes the 101 through the client, and bo runs `munus
/// pull`, which names each task that the seat's read says his registration holds. A pull that takes
/// 101 itself is `munus-cli`'s test `a_pull_reads_the_seat_whole_and_takes_all_that_waits`: each
/// task that it takes writes its session's file through to the disk twice, which is most of the
/// time such a pull takes.
///
/// Expected behavior:
/// - the pull shows 101.
#[test]
fn a_pull_at_a_seat_that_holds_101_tasks_shows_them_all() {
    let place = Place::made("pulled-whole");
    let (running, tasks) = crowded(&place);
    let bo = running.client("bo").deadline(PATIENT);
    for task in tasks {
        let line = format!(
            r#"{{"id":"t-{task}","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
        );
        let taken = bo.act(&dev(), &act(&line));
        assert!(taken.is_ok(), "{line}: {taken:?}");
    }

    let pulled = ran(&place, "bo", &["pull"]);

    assert_eq!(count(&pulled, "/pull/shown"), Some(101), "{pulled}");
}
