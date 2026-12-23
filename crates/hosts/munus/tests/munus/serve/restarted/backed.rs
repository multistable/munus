// SPDX-License-Identifier: Apache-2.0
//! `munus backup` on a data directory a server serves: a copy of the store beside it, which the
//! store's own restore takes whole; a copy never written over another; a directory that holds no
//! store, and a store at a version before or after this build's, each refused as the backup's own
//! `store_uncopied`, whose fix moves no store. The same on Postgres is `postgres`'s.

mod postgres;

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
/// - the backup of the empty directory is refused `store_uncopied` with `why` `none`, and writes
///   no copy;
/// - the third send lands.
#[test]
fn a_backup_beside_a_server_copies_the_store_whole_and_never_writes_over_a_copy() {
    let data = missing("munus-backed");
    let copy = missing("munus-backed.copy");
    let empty = missing("munus-backed-empty");
    let nowhere = missing("munus-backed-empty.copy");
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
    let (none, unopened) = backup(&empty, &nowhere);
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
    assert_eq!(none["error"]["reason"], json!("store_uncopied"), "{none}");
    assert_eq!(none["error"]["details"], json!({ "why": "none" }));
    assert!(!nowhere.exists());
    assert!(third.is_ok(), "{third:?}");
}

/// Where the header of a SQLite file keeps its `user_version`, four bytes, the highest first.
const USER_VERSION: usize = 60;

/// Returns the `user_version` that the file at `ledger` holds.
fn version(ledger: &Path) -> u32 {
    let bytes = std::fs::read(ledger).unwrap();
    u32::from_be_bytes(bytes[USER_VERSION..USER_VERSION + 4].try_into().unwrap())
}

/// A store a backup cannot read for its copy is refused as the backup's own `store_uncopied`, by
/// why, and its fix never asks to start or migrate the store, which would make one, or move it
/// forward, before it is copied; the store's version is left as it was.
///
/// Scenario: a directory that is missing; then a directory this build served and stopped by
/// `SIGINT`, its store's `user_version` set to 12, the version before this build's, then to 14,
/// a later release's; `munus backup --data <data> --to <copy>` on each.
///
/// Expected behavior:
/// - each exits 1 with one line, `store_uncopied`, with `why` `none`, `behind` and `ahead`;
/// - each fix names `--data` and asks for no `munus migrate` and no start;
/// - no copy is written, the missing directory is still missing, and the store still holds 12,
///   then 14.
#[test]
fn a_store_that_cannot_be_read_is_refused_as_the_backup_s_own_and_moved_nowhere() {
    let absent = missing("munus-uncopied-absent");
    let data = missing("munus-uncopied");
    let copy = missing("munus-uncopied.copy");
    let mut running = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    assert_eq!(
        running.signalled("INT").and_then(|status| status.code()),
        Some(0)
    );
    let ledger = data.join("ledger");
    let set = |to: u32| {
        let mut bytes = std::fs::read(&ledger).unwrap();
        bytes[USER_VERSION..USER_VERSION + 4].copy_from_slice(&to.to_be_bytes());
        std::fs::write(&ledger, bytes).unwrap();
    };

    let none = backup(&absent, &copy);
    set(12);
    let behind = backup(&data, &copy);
    let held_behind = version(&ledger);
    set(14);
    let ahead = backup(&data, &copy);
    let held_ahead = version(&ledger);

    for ((said, status), why) in [(none, "none"), (behind, "behind"), (ahead, "ahead")] {
        assert_eq!(status, Some(1), "{said}");
        assert_eq!(said["error"]["reason"], json!("store_uncopied"), "{said}");
        assert_eq!(said["error"]["details"], json!({ "why": why }));
        let fix = said["fix"].as_str().unwrap().to_lowercase();
        assert!(fix.contains("`--data`"), "{fix}");
        for move_ in ["munus migrate", "start again", "then start"] {
            assert!(!fix.contains(move_), "{move_}: {fix}");
        }
    }
    assert!(!copy.exists() && !absent.exists());
    assert_eq!((held_behind, held_ahead), (12, 14));
}
