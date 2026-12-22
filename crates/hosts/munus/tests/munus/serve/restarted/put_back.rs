// SPDX-License-Identifier: Apache-2.0
//! The way back from an upgrade as `docs/store.md` gives it: a copy of the store's files alone,
//! taken together with the server stopped, put back together beside the anchor as it stands. The
//! server serves on it, makes no id twice, since the anchor kept their counts, and issues again the
//! revisions that what came after the copy was served at, since nothing tells it that a restore
//! happened.

use std::path::Path;

use serde_json::Value;
use wire::{MadeAs, Read, Seen, Text, Thing};

use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

/// Ana's send to `agent/bo` under the id `a<n>`, with the content `<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// Returns, once the server has said `sends` sends landed, the task each opened and the revision
/// it landed at, in the order of the log.
fn landed(running: &Running, sends: usize) -> Vec<(String, String)> {
    let said =
        |line: &str| line.contains(r#""event":"act.landed""#) && line.contains(r#""act":"send""#);
    let out = running.out_when(|text| text.lines().filter(|line| said(line)).count() >= sends);
    out.lines()
        .filter(|line| said(line))
        .map(|line| {
            let line: Value = serde_json::from_str(line).unwrap();
            let task = line["opened"][0].as_str().unwrap().to_owned();
            (task, line["revision"].as_str().unwrap().to_owned())
        })
        .collect()
}

/// The files of a store in a data directory, as `docs/store.md` names them: the store's own, and
/// SQLite's write-ahead log and its index, where they stand.
const STORE: [&str; 3] = ["ledger", "ledger-wal", "ledger-shm"];

/// Ends the server by `SIGINT`.
fn stopped(mut running: Running) {
    assert!(running.signalled("INT").is_some(), "{}", running.err());
}

/// Copies each file of the store that stands in `from` to `to`, and removes from `to` each one
/// that does not stand in `from`, as the way back copies a store and puts it back.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for file in STORE {
        let (source, target) = (from.join(file), to.join(file));
        if source.exists() {
            std::fs::copy(&source, &target).unwrap();
        } else if target.exists() {
            std::fs::remove_file(&target).unwrap();
        }
    }
}

/// A store put back beside the anchor kept as it stands serves, makes no id twice, and issues
/// again the revisions served after the copy, to other entries; a task made after the copy reads
/// as nothing.
///
/// Scenario: the built program on a directory of the test's own where nothing is. The owner
/// declares `agent`, ana and bo register, and ana sends bo two messages, each opening a task; the
/// server is stopped by `SIGINT`, and the store's files that stand, `ledger` and any `ledger-wal`
/// and `ledger-shm`, are copied together. Started again, ana sends three more, each opening a
/// task; it is killed, as a crash would end it, which leaves its write-ahead log beside the store.
/// The copy is put back together in place of the store's files, those the killed run left and the
/// copy does not hold removed, the file `anchor` left as it stands, and the server started again:
/// ana sends two more, and bo reads the first task made after the copy, by the id the log gave it.
///
/// Expected behavior:
/// - the killed run leaves `ledger-wal` beside the store;
/// - the start on the copy says it is ready;
/// - the two sends open two tasks, each under an id none of the five tasks made before had;
/// - they land at the revisions the first two tasks made after the copy were opened at;
/// - bo's read of the first task made after the copy sees nothing.
#[test]
fn a_store_put_back_beside_its_kept_anchor_makes_no_id_twice_and_issues_lost_revisions_again() {
    let data = missing("munus-put-back");
    let copy = missing("munus-put-back-copy");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    for n in 1..=2 {
        first.client("ana").act(&dev(), &send(n)).unwrap();
    }
    let before_the_copy = landed(&first, 2);
    stopped(first);
    copied(&data, &copy);

    let mut second = Running::start(&words);
    for n in 3..=5 {
        second.client("ana").act(&dev(), &send(n)).unwrap();
    }
    let after_the_copy = landed(&second, 3);
    second.killed();
    let left = data.join("ledger-wal").exists();
    copied(&copy, &data);

    let third = Running::start(&words);
    let ready = third.ready();
    for n in 6..=7 {
        third.client("ana").act(&dev(), &send(n)).unwrap();
    }
    let put_back = landed(&third, 2);
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
        Thing::Task(Text::new(&after_the_copy[0].0).unwrap()),
    );
    let lost = third.client("bo").read(&dev(), &read).unwrap();

    assert!(left, "the killed run left no write-ahead log");
    assert!(ready.is_some(), "{}", third.err());
    let made: Vec<&str> = (before_the_copy.iter().chain(&after_the_copy))
        .map(|(task, _)| task.as_str())
        .collect();
    let [(one, _), (two, _)] = put_back.as_slice() else {
        panic!("{put_back:?}");
    };
    assert_ne!(one, two);
    for task in [one, two] {
        assert!(
            !made.contains(&task.as_str()),
            "{task} was made before: {made:?}"
        );
    }
    let again: Vec<&str> = put_back.iter().map(|(_, at)| at.as_str()).collect();
    let before: Vec<&str> = (after_the_copy.iter().take(2))
        .map(|(_, at)| at.as_str())
        .collect();
    assert_eq!(again, before);
    assert!(matches!(lost, Seen::Nothing(_)), "{lost:?}");
}
