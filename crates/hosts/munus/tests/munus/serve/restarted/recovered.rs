// SPDX-License-Identifier: Apache-2.0
//! The way back that `store_unopened`'s fix gives, end to end: a data directory whose store stands
//! with no anchor, or beside an anchor that lacks its space, is refused by every start; `munus
//! backup` copies its store, `munus restore` puts the copy back, making or raising the anchor,
//! and the next start records the restore and serves. And a copy put back over a store served on
//! after it: the plan says what the restore loses, and the start after it records the restore,
//! the space at its next generation, past every revision issued. And the same way back on Postgres,
//! with what a restore there never says and the role it needs (`postgres`).

mod postgres;

use std::path::Path;
use std::process::Command;

use anchor_file::FileAnchor;
use kernel::shape::ledger::{Name, Revision, Space};
use serde_json::{Value, json};
use store::Anchor as _;

use super::restored::landed;
use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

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

/// Returns the reason a start of the program on `data` was refused with, or panics where it
/// serves.
fn refused(data: &Path) -> Value {
    let mut start = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let status = start.ended();
    let printed = start.out_once(|_| false);
    assert!(status.is_some(), "{printed}");
    let refusal: Value = serde_json::from_str(&printed).unwrap();
    refusal["error"]["reason"].clone()
}

/// Ana's send to `agent/bo` under the id `a<n>`.
fn send(n: u32) -> wire::Act {
    act(&format!(
        r#"{{"id":"a{n}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{n}"}}"#
    ))
}

/// Serves `data` as `munus serve --data` does: the owner declares `agent`, ana and bo register,
/// and ana sends bo `1`; then it is stopped by `SIGINT`.
fn served(data: &Path) {
    let mut running = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    running.client("ana").act(&dev(), &send(1)).unwrap();
    assert!(running.signalled("INT").is_some(), "{}", running.err());
}

/// What the way back gave on a directory.
struct Way {
    /// The reason of the start before it.
    before: Value,
    /// The backup's exit.
    backed: Option<i32>,
    /// The plan's exit and its result's `restore`.
    planned: (Option<i32>, Value),
    /// The apply's exit and its result's `restore`.
    applied: (Option<i32>, Value),
    /// Whether the start after it said it was ready and served ana's take and send.
    served: bool,
}

/// Returns the heads that `munus backup` of `data` into `copy` printed, and its exit.
fn backed(data: &Path, copy: &Path) -> (Value, Option<i32>) {
    let (said, code) = munus(&[
        "backup",
        "--data",
        data.to_str().unwrap(),
        "--to",
        copy.to_str().unwrap(),
    ]);
    (said["result"]["backup"]["heads"].clone(), code)
}

/// Returns what the way back gave on `data`, whose store stands and whose start is refused.
fn recovered(data: &Path, copy: &Path) -> Way {
    let before = refused(data);
    let (_, backed) = backed(data, copy);
    let (planned, applied) = put_back(data, copy);
    let served = served_again(data, 2);
    Way {
        before,
        backed,
        planned,
        applied,
        served,
    }
}

/// Returns the exit and the result's `restore` of `munus restore` of `copy` in `data` with
/// `--plan`, then with `--apply` and the digest the plan printed.
fn put_back(data: &Path, copy: &Path) -> ((Option<i32>, Value), (Option<i32>, Value)) {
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
    let (apply, applied) = munus(&applying);
    (
        (planned, plan["result"]["restore"].clone()),
        (applied, apply["result"]["restore"].clone()),
    )
}

/// Returns whether a start of the program on `data` said it was ready and served ana's take,
/// under an id of its own, and her send `n`; then stops it.
fn served_again(data: &Path, n: u32) -> bool {
    let mut after = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let ready = after.ready().is_some();
    let again = act(&format!(
        r#"{{"id":"r-ana-{n}","act":"take","as":{{"seat":"agent/ana"}},"declared":["agent/ana"]}}"#
    ));
    let served = ready
        && after.client("ana").act(&dev(), &again).is_ok()
        && after.client("ana").act(&dev(), &send(n)).is_ok();
    assert!(after.signalled("INT").is_some(), "{}", after.err());
    served
}

/// Returns whether a plan's or an apply's `restore` says the values it takes of the anchor are
/// unknown exactly where it raises one: `raises` of a plan, `raised` of an apply.
fn unknown_where_raised(restore: &Value, key: &str) -> bool {
    let any = (restore["anchor"][key].as_array()).is_some_and(|values| !values.is_empty());
    restore.get("unknown").is_some() == any
}

/// A directory whose store stands with no anchor is refused `store_unopened`; `munus backup`
/// copies it, `munus restore` puts the copy back and makes the anchor, and the next start serves.
///
/// Scenario: the built program served a directory of the test's own (`served`); its file `anchor`
/// is removed. A start; `munus backup --data <data> --to <copy>`; `munus restore` of that copy
/// with `--plan`, then with `--apply` and the digest the plan printed; and a start, where ana takes
/// her seat again and sends `2`.
///
/// Expected behavior:
/// - the first start is refused `store_unopened`;
/// - the backup, the plan and the apply each exit `0`, the apply having made the anchor;
/// - the last start says it is ready, and ana's take and send land.
#[test]
fn a_store_with_no_anchor_is_backed_up_restored_and_served() {
    let data = missing("munus-recovered-unanchored");
    let copy = missing("munus-recovered-unanchored.copy");
    served(&data);
    std::fs::remove_file(data.join("anchor")).unwrap();

    let way = recovered(&data, &copy);

    assert_eq!(way.before, "store_unopened");
    assert_eq!(
        (way.backed, way.planned.0, way.applied.0),
        (Some(0), Some(0), Some(0))
    );
    let anchor = &way.applied.1["anchor"];
    assert_eq!(anchor["made"], true, "{anchor}");
    assert!(
        unknown_where_raised(&way.planned.1, "raises"),
        "{}",
        way.planned.1
    );
    assert!(
        unknown_where_raised(&way.applied.1, "raised"),
        "{}",
        way.applied.1
    );
    assert!(way.served);
}

/// A directory whose store stands beside an anchor that lacks its space is refused
/// `store_unopened`; `munus backup` copies it, `munus restore` puts the copy back and raises the
/// anchor, and the next start serves.
///
/// Scenario: the built program served a directory of the test's own (`served`), and another with
/// `--space other`, where the owner declares `agent`; the first's `anchor` is replaced by the
/// second's, which holds `other` alone. Then as for a store with no anchor.
///
/// Expected behavior:
/// - the first start is refused `store_unopened`;
/// - the backup, the plan and the apply each exit `0`, the apply having made no anchor and raised
///   the space's generation, among others;
/// - the last start says it is ready, and ana's take and send land.
#[test]
fn a_store_beside_an_anchor_that_lacks_its_space_is_backed_up_restored_and_served() {
    let data = missing("munus-recovered-lacking");
    let other = missing("munus-recovered-other");
    let copy = missing("munus-recovered-lacking.copy");
    served(&data);
    let mut running = Running::start(&[
        "--port",
        "0",
        "--data",
        other.to_str().unwrap(),
        "--space",
        "other",
    ]);
    let rule = act(&RULE.replace(r#""id":"o1""#, r#""id":"o2""#));
    let other_space = wire::Text::new("other").unwrap();
    running.client("owner").act(&other_space, &rule).unwrap();
    assert!(running.signalled("INT").is_some(), "{}", running.err());
    std::fs::copy(other.join("anchor"), data.join("anchor")).unwrap();

    let way = recovered(&data, &copy);

    assert_eq!(way.before, "store_unopened");
    assert_eq!(
        (way.backed, way.planned.0, way.applied.0),
        (Some(0), Some(0), Some(0))
    );
    let anchor = &way.applied.1["anchor"];
    assert_eq!(anchor["made"], false, "{anchor}");
    assert!(
        unknown_where_raised(&way.planned.1, "raises"),
        "{}",
        way.planned.1
    );
    assert!(
        unknown_where_raised(&way.applied.1, "raised"),
        "{}",
        way.applied.1
    );
    let raised = anchor["raised"].as_array().cloned().unwrap_or_default();
    assert!(
        raised.contains(&json!({ "space": "dev", "value": "generation", "from": 0, "to": 1 })),
        "{anchor}"
    );
    assert!(way.served);
}

/// A copy put back over a store served on after it: the plan says, for the space, the entries
/// served after the copy as what it loses, and no value of the anchor it raises, so nothing
/// unknown; the start after the apply records the restore and serves past every revision issued.
///
/// Scenario: the built program served a directory of the test's own (`served`); `munus backup`
/// takes the copy. Started again, ana sends `2` and `3`, each landing as one entry, and it is
/// stopped. The anchor is read: its highest revision issued in `dev`. `munus restore` of the copy
/// with `--plan`, then `--apply` and its digest; a start, where ana takes her seat again and sends
/// `4`; it is stopped, and `munus backup` takes a second copy.
///
/// Expected behavior:
/// - the plan's `lost` is `dev`'s two entries served after the copy;
/// - neither the plan nor the apply raises a value of the anchor, which holds more than the copy
///   needs, and neither says `unknown`;
/// - after the restore, ana's take and send land, each at a revision past the highest the anchor
///   issued before the restore;
/// - the second copy's head of `dev` is at the generation past the first copy's: the restore is
///   recorded.
#[test]
fn a_copy_put_back_over_a_store_served_on_says_what_it_loses_and_is_recorded() {
    let data = missing("munus-recovered-served-on");
    let copy = missing("munus-recovered-served-on.copy");
    let again = missing("munus-recovered-served-on-again.copy");
    served(&data);
    let (heads, _) = backed(&data, &copy);
    let mut running = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    for n in 2..=3 {
        running.client("ana").act(&dev(), &send(n)).unwrap();
    }
    let after_copy = landed(&running, 2).len();
    assert!(running.signalled("INT").is_some(), "{}", running.err());
    let anchor = FileAnchor::at(&data.join("anchor")).unwrap();
    let held = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(anchor.read())
        .unwrap();
    drop(anchor);
    let dev_space = Space(Name("dev".to_owned()));
    let issued = held
        .issued
        .get(&dev_space)
        .copied()
        .unwrap_or(Revision(0))
        .0;

    let (planned, applied) = put_back(&data, &copy);
    let mut start = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let taken =
        act(r#"{"id":"r-ana-4","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#);
    let took = start.client("ana").act(&dev(), &taken).is_ok();
    let sent = start.client("ana").act(&dev(), &send(4)).is_ok();
    let revisions = if took && sent {
        landed(&start, 2)
    } else {
        Vec::new()
    };
    assert!(start.signalled("INT").is_some(), "{}", start.err());
    let (later, _) = backed(&data, &again);

    assert_eq!((planned.0, applied.0), (Some(0), Some(0)));
    assert_eq!(after_copy, 2);
    assert_eq!(
        planned.1["lost"],
        json!([{ "space": "dev", "entries": 2 }]),
        "{}",
        planned.1
    );
    assert_eq!(planned.1["anchor"]["raises"], json!([]), "{}", planned.1);
    assert_eq!(applied.1["anchor"]["raised"], json!([]), "{}", applied.1);
    assert!(planned.1.get("unknown").is_none() && applied.1.get("unknown").is_none());
    assert_eq!(revisions.len(), 2, "{revisions:?}");
    assert!(
        revisions.iter().all(|revision| *revision > issued),
        "{revisions:?} past {issued}"
    );
    let generation = |heads: &Value| heads[0]["generation"].as_u64().unwrap_or_default();
    assert_eq!(
        generation(&later),
        generation(&heads) + 1,
        "{later} after {heads}"
    );
}
