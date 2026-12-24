// SPDX-License-Identifier: Apache-2.0
//! A start that records a restore says so in its log, `restore.recorded`, once: after its ready
//! line and before its charter's lines, with the place of the restore's own entry and how many
//! holds it ended, as the store's own ledger holds them; a start with no restore to record, and a
//! later start of the same store, say none. On a store in a data directory, and on Postgres
//! (`postgres`).

mod postgres;

use std::path::Path;
use std::process::Command;

use kernel::shape::act::Act;
use kernel::shape::ledger::{Bookmark, Generation, Name, Revision, Space};
use kernel::shape::machine::Reaction;
use serde_json::{Value, json};
use store::{Feed, Followers as _};
use store_embedded::File;

use super::restored::{Still, ran};
use crate::serve::missing;
use crate::serve::running::{Running, act, dev, registration};

/// The charter of `agent` alone, matched exactly, its seats its keys, open to any principal.
const AGENT: &str =
    r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"}]"#;

/// The charter of `agent` and of `runner`, matched by prefix with no scope, each open to any
/// principal.
const ROLES: &str = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"},{"name":"runner","match":"prefix","lease":"none","scope":"none","eligible":"any"}]"#;

/// Ana's send to `agent/bo` under the id `a<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// Bo's take of `task-1`, which ana's first send opens: a task in hand at the backup, which the
/// restore hands back as it ends bo's hold.
fn bo_takes() -> wire::Act {
    act(r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#)
}

/// Ana's take of her seat again, under the id `r-ana-<n>`.
fn taken_again(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"r-ana-{n}","act":"take","as":{{"seat":"agent/ana"}},"declared":["agent/ana"]}}"#
    ))
}

/// Returns the lines `running` wrote before the first of its acts landed, each read as JSON, once
/// that act's line is written: what the start told of itself, the ready line first.
fn told(running: &Running) -> Vec<Value> {
    let landed = |line: &str| line.contains(r#""event":"act.landed""#);
    let text = running.out_when(|text| text.lines().any(landed));
    (text.lines())
        .take_while(|line| !landed(line))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Returns the name of each line of `lines`, in their order.
fn names(lines: &[Value]) -> Vec<&str> {
    (lines.iter())
        .map(|line| line["event"].as_str().unwrap_or_default())
        .collect()
}

/// Returns the line of `restore.recorded` in `space` whose restore's own entry is at `at`, and
/// which ended `ended` holds, as the log writes it.
fn recorded(space: &str, at: Bookmark, ended: usize) -> Value {
    json!({
        "event": "restore.recorded",
        "level": "info",
        "space": space,
        "generation": at.generation.0.to_string(),
        "revision": at.revision.0.to_string(),
        "ended": ended.to_string(),
    })
}

/// Returns what `munus <words>` printed, as JSON, and its exit status.
fn munus(words: &[&str]) -> (Value, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .env_clear()
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let said = serde_json::from_str(line.trim_end()).unwrap_or_else(|_| json!({ "out": line }));
    (said, output.status.code())
}

/// Returns the exit codes of `munus restore --data <data> --from <copy>` with `--plan`, then with
/// `--apply` and the plan's digest.
fn put_back(data: &Path, copy: &Path) -> (Option<i32>, Option<i32>) {
    let line = [
        "restore",
        "--data",
        data.to_str().unwrap(),
        "--from",
        copy.to_str().unwrap(),
    ];
    let mut planning = line.to_vec();
    planning.push("--plan");
    let (plan, planned) = munus(&planning);
    let digest = plan["result"]["restore"]["digest"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let mut applying = line.to_vec();
    applying.extend(["--apply", &digest]);
    (planned, munus(&applying).1)
}

/// Starts `munus serve` on the data directory `data`, its charter `roles`.
fn started(data: &Path, roles: &str) -> Running {
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let folder = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Running::start_with(&folder, &words, &[("MUNUS_CHARTER_ROLES", roles)])
}

/// Ends `running` by `SIGINT`.
fn stopped(mut running: Running) {
    assert!(running.signalled("INT").is_some(), "{}", running.err());
}

/// Returns where the ledger of `dev` in the store at `data` holds its `restore` entry, and how
/// many `end` entries come right after it, read through the store's own port; none where it holds
/// no `restore`.
fn ledger_restore(data: &Path) -> Option<(Bookmark, usize)> {
    let store = File::at(&data.join("ledger"), Still).unwrap();
    let opened = store.open().unwrap();
    let empty = Bookmark {
        generation: Generation(0),
        revision: Revision(0),
    };
    let fed = ran(opened.feed(&Space(Name("dev".to_owned())), empty, 10_000)).unwrap();
    let Feed::Entries(entries) = fed else {
        panic!("the feed from the empty cursor is too old");
    };
    let acts: Vec<(Bookmark, Act)> = (entries.iter())
        .map(|one| {
            (
                one.at,
                machine::spell::read_entry(&one.written).unwrap().act,
            )
        })
        .collect();
    let at = (acts.iter()).position(|(_, made)| *made == Act::Reaction(Reaction::Restore))?;
    let ended = (acts[at + 1..].iter())
        .take_while(|(_, made)| *made == Act::Reaction(Reaction::End))
        .count();
    Some((acts[at].0, ended))
}

/// A start that records a restore says so once: after its ready line and before its charter's
/// lines, with the generation and the revision of the restore's own entry and the number of holds
/// it ended, as the store's ledger holds them; the starts before it, and the start after it, say
/// none.
///
/// Scenario: the built program on a directory of the test's own where nothing is, with the
/// charter of `agent`: ana and bo take their seats, ana sends bo `1`, and bo takes the task it
/// opens; it is stopped by `SIGINT`, and `munus backup` takes a copy; `munus restore` of the copy, `--plan` then `--apply`
/// with its digest. A start with the charter of `agent` and `runner`, where ana takes her seat
/// again; then a start after it, where ana sends `3`. The store's ledger of `dev` is then read
/// through its own port.
///
/// Expected behavior:
/// - the backup, the plan and the apply exit 0;
/// - the start before the restore, and the start after the one that records it, tell
///   `server.ready` and no `restore.recorded`;
/// - the start after the restore tells `server.ready`, `restore.recorded` and `charter.applied`
///   of `runner`, in that order;
/// - its `restore.recorded` line is, whole, `dev`'s, at the generation and the revision of the
///   ledger's `restore` entry, its `ended` the number of `end` entries right after that one, which
///   is not none: the holds alone, and not the task the restore hands back.
#[test]
fn a_start_that_records_a_restore_says_so_once_before_its_charter_s_lines() {
    let data = missing("munus-recorded");
    let copy = missing("munus-recorded.copy");
    let first = started(&data, AGENT);
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    first.client("ana").act(&dev(), &send(1)).unwrap();
    first.client("bo").act(&dev(), &bo_takes()).unwrap();
    let before = told(&first);
    stopped(first);
    let (_, backed) = munus(&[
        "backup",
        "--data",
        data.to_str().unwrap(),
        "--to",
        copy.to_str().unwrap(),
    ]);
    let restored = put_back(&data, &copy);

    let third = started(&data, ROLES);
    let taken = third.client("ana").act(&dev(), &taken_again(4));
    let recording = told(&third);
    stopped(third);
    let fourth = started(&data, ROLES);
    fourth.client("ana").act(&dev(), &send(3)).unwrap();
    let after = told(&fourth);
    stopped(fourth);
    let ledger = ledger_restore(&data);

    assert_eq!((backed, restored), (Some(0), (Some(0), Some(0))));
    assert!(taken.is_ok(), "{taken:?}");
    for lines in [&before, &after] {
        assert_eq!(names(lines).first(), Some(&"server.ready"), "{lines:?}");
        assert!(!names(lines).contains(&"restore.recorded"), "{lines:?}");
    }
    assert_eq!(
        names(&recording),
        ["server.ready", "restore.recorded", "charter.applied"],
        "{recording:?}"
    );
    assert_eq!(recording[2]["role"], json!("runner"), "{recording:?}");
    let (at, ended) = ledger.unwrap();
    assert_ne!(ended, 0);
    assert_eq!(recording[1], recorded("dev", at, ended));
}
