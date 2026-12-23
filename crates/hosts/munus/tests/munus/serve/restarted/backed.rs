// SPDX-License-Identifier: Apache-2.0
//! `munus backup` on a data directory a server serves: a copy of the store beside it, which the
//! store's own restore takes whole; a copy never written over another; a directory that holds no
//! store refused.

use std::path::Path;
use std::process::Command;

use kernel::shape::ledger::Time;
use serde_json::{Value, json};
use store::{Era, Error, Operator, Supply};
use store_embedded::{Clock, File};

use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

/// Ana's send to `agent/bo` under the id `a<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// Returns what `munus backup --data <data> --to <to>` printed, as JSON, and its exit status.
fn backup(data: &Path, to: &Path) -> (Value, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args([
            "backup",
            "--data",
            data.to_str().unwrap(),
            "--to",
            to.to_str().unwrap(),
        ])
        .env_clear()
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let said = serde_json::from_str(line.trim_end()).unwrap_or_else(|_| json!({ "out": line }));
    (said, output.status.code())
}

/// The time noon, for the store a copy is restored to.
struct Noon;

impl Clock for Noon {
    fn now(&self) -> Time {
        Time(43_200)
    }
}

/// A copy's bytes, given whole as a supply.
struct Whole(Option<Vec<u8>>);

impl Supply for Whole {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        std::future::ready(Ok(self.0.take()))
    }
}

/// Returns the heads that the store's own restore of the copy at `copy` puts back, as `munus
/// backup` says them, into a new store at `at`.
fn restored(copy: &Path, at: &Path) -> Value {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let store = File::new(at, Noon).unwrap().open().unwrap();
    let bytes = std::fs::read(copy).unwrap();
    let heads = runtime
        .block_on(store.restore(&mut Whole(Some(bytes)), Era(1)))
        .unwrap();
    Value::Array(
        heads
            .into_iter()
            .map(|(space, head)| {
                json!({
                    "space": space.0.0,
                    "generation": head.generation.0,
                    "revision": head.revision.0
                })
            })
            .collect(),
    )
}

/// A backup beside a server that serves the directory copies the store whole, as the store's
/// own restore takes it; a second backup to the same path is refused and leaves the copy; and a
/// directory with no store is refused. The server serves on.
///
/// Scenario: the built program on a directory of the test's own where nothing is. The owner
/// declares `agent`, ana and bo register, and ana sends bo two messages; with the server still
/// serving, `munus backup --data <data> --to <copy>`, then the same again; then a backup of a
/// directory that holds nothing; then ana sends a third message.
///
/// Expected behavior:
/// - the first backup succeeds, exit 0, saying the directory's storage, its path and as many
///   bytes as the copy holds, which open as SQLite's file;
/// - the heads it says are those the store's own restore of the copy puts back: `dev`, at
///   generation 1, at a revision past the five acts;
/// - the second is refused `copy_unwritten` with `why` `exists`, and the copy holds what it held;
/// - the backup of the empty directory is refused `store_unopened`, and writes no copy;
/// - the third send lands.
#[test]
fn a_backup_beside_a_server_copies_the_store_whole_and_never_writes_over_a_copy() {
    let data = missing("munus-backed");
    let copy = missing("munus-backed.copy");
    let empty = missing("munus-backed-empty");
    std::fs::create_dir_all(&empty).unwrap();
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let running = Running::start(&words);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    for n in 1..=2 {
        running.client("ana").act(&dev(), &send(n)).unwrap();
    }

    let (first, status) = backup(&data, &copy);
    let held = std::fs::read(&copy).unwrap_or_default();
    let (second, again) = backup(&data, &copy);
    let (none, unopened) = backup(&empty, &empty.join("copy"));
    let third = running.client("ana").act(&dev(), &send(3));
    let back = restored(&copy, &missing("munus-backed-restored"));

    assert_eq!(status, Some(0), "{first}");
    let said = &first["result"]["backup"];
    assert_eq!(said["storage"], json!("directory"), "{first}");
    assert_eq!(said["to"], json!(copy.to_str().unwrap()));
    assert_eq!(said["bytes"], json!(held.len()));
    assert!(held.starts_with(b"SQLite format 3\0"));
    assert_eq!(said["heads"], back);
    assert!(back[0]["revision"].as_u64() > Some(4), "{back}");
    assert_eq!(back[0]["space"], json!("dev"));
    assert_eq!(back[0]["generation"], json!(1));
    assert_ne!(again, Some(0));
    assert_eq!(
        second["error"]["reason"],
        json!("copy_unwritten"),
        "{second}"
    );
    assert_eq!(second["error"]["details"], json!({ "why": "exists" }));
    assert_eq!(std::fs::read(&copy).unwrap(), held);
    assert_ne!(unopened, Some(0));
    assert_eq!(none["error"]["reason"], json!("store_unopened"), "{none}");
    assert!(!empty.join("copy").exists());
    assert!(third.is_ok(), "{third:?}");
}
