// SPDX-License-Identifier: Apache-2.0
//! A restore through the store's own port between two runs of the program: the start after it
//! records the restore before it says it is ready, and the server then serves, past every revision
//! issued before the restore.

use kernel::shape::ledger::Time;
use serde_json::Value;
use store::{Era, Error, Operator, Sink, Supply};
use store_embedded::{Clock, File};

use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

/// A clock that stands at 0: the store's time never goes back, so the store keeps its own.
pub(super) struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(0)
    }
}

/// A backup kept in memory, which a restore reads back once.
#[derive(Default)]
pub(super) struct Kept {
    /// The backup's bytes.
    pub(super) bytes: Vec<u8>,
    /// Whether a restore read them.
    pub(super) read: bool,
}

impl Sink for Kept {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        self.bytes.extend_from_slice(chunk);
        std::future::ready(Ok(()))
    }
}

impl Supply for Kept {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        let chunk = (!self.read).then(|| self.bytes.clone());
        self.read = true;
        std::future::ready(Ok(chunk))
    }
}

/// Runs `future` to its end on a runtime of its own.
pub(super) fn ran<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

/// Ana's send to `agent/bo` under the id `a<n>`, with the content `<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// The revisions the server said `count` takes and sends landed at, once it has said so of
/// that many, in the order of the log.
pub(super) fn landed(running: &Running, count: usize) -> Vec<u64> {
    let said = |line: &str| {
        line.contains(r#""event":"act.landed""#)
            && (line.contains(r#""act":"take""#) || line.contains(r#""act":"send""#))
    };
    let out = running.out_when(|text| text.lines().filter(|line| said(line)).count() >= count);
    (out.lines())
        .filter(|line| said(line))
        .map(|line| {
            let line: Value = serde_json::from_str(line).unwrap();
            line["revision"].as_str().unwrap().parse().unwrap()
        })
        .collect()
}

/// Ends the server by `SIGINT`.
fn stopped(mut running: Running) {
    assert!(running.signalled("INT").is_some(), "{}", running.err());
}

/// A restore through the store's port while the server is stopped is recorded by the next start,
/// which then serves: the take and the send made after it land past every revision landed before.
///
/// Scenario: the built program on a directory of the test's own where nothing is: the owner
/// declares `agent`, ana and bo register, and ana sends bo `1`; the server is stopped by `SIGINT`,
/// and the store backed up through its own port. Started again, ana sends `2` and `3`, and it is
/// stopped. The backup is restored through the port under the era 1, the anchor left as it
/// stands, and the server started again: ana takes her seat again, under an id of its own, and
/// sends `4`.
///
/// Expected behavior:
/// - the start after the restore says it is ready;
/// - ana's take and her send land;
/// - each lands at a revision past every one landed before the restore.
#[test]
fn a_restore_through_the_port_is_recorded_at_the_next_start_which_then_serves() {
    let data = missing("munus-restored");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    first.client("ana").act(&dev(), &send(1)).unwrap();
    let mut before = landed(&first, 3);
    stopped(first);
    let store = File::at(&data.join("ledger"), Still).unwrap();
    let mut kept = Kept::default();
    ran(store.open().unwrap().backup(&mut kept)).unwrap();

    let second = Running::start(&words);
    for n in 2..=3 {
        second.client("ana").act(&dev(), &send(n)).unwrap();
    }
    before.extend(landed(&second, 2));
    stopped(second);
    ran(store.open().unwrap().restore(&mut kept, Era(1))).unwrap();
    drop(store);

    let third = Running::start(&words);
    let ready = third.ready();
    let again = act(
        r#"{"id":"r-ana-again","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#,
    );
    let taken = third.client("ana").act(&dev(), &again);
    let sent = third.client("ana").act(&dev(), &send(4));
    let after = if taken.is_ok() && sent.is_ok() {
        landed(&third, 2)
    } else {
        Vec::new()
    };

    assert!(ready.is_some(), "{}", third.err());
    assert!(taken.is_ok(), "{taken:?}");
    assert!(sent.is_ok(), "{sent:?}");
    let highest = before.iter().max().copied().unwrap();
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(
        after.iter().all(|revision| *revision > highest),
        "{after:?} is not past {before:?}"
    );
}
