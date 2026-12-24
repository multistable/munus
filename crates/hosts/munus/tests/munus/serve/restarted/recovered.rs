// SPDX-License-Identifier: Apache-2.0
//! The way back that `store_unopened`'s fix gives, end to end: a data directory whose store stands
//! with no anchor, or beside an anchor that lacks its space, is refused by every start; `munus
//! backup` copies its store, `munus restore` puts the copy back, making or raising the anchor,
//! and the next start records the restore and serves.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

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

/// Returns what the way back gave on `data`, whose store stands and whose start is refused: the
/// reason of the start before it, the backup's exit, the plan's, the apply's and its anchor, and
/// whether the start after it said it was ready and served ana's take and send.
fn recovered(
    data: &Path,
    copy: &Path,
) -> (Value, Option<i32>, Option<i32>, Option<i32>, Value, bool) {
    let before = refused(data);
    let (_, backed) = munus(&[
        "backup",
        "--data",
        data.to_str().unwrap(),
        "--to",
        copy.to_str().unwrap(),
    ]);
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
    let mut after = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let ready = after.ready().is_some();
    let again = act(
        r#"{"id":"r-ana-again","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#,
    );
    let served = ready
        && after.client("ana").act(&dev(), &again).is_ok()
        && after.client("ana").act(&dev(), &send(2)).is_ok();
    assert!(after.signalled("INT").is_some(), "{}", after.err());
    (
        before,
        backed,
        planned,
        applied,
        apply["result"]["restore"]["anchor"].clone(),
        served && ready,
    )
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

    let (before, backed, planned, applied, anchor, served) = recovered(&data, &copy);

    assert_eq!(before, "store_unopened");
    assert_eq!((backed, planned, applied), (Some(0), Some(0), Some(0)));
    assert_eq!(anchor["made"], true, "{anchor}");
    assert!(served);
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

    let (before, backed, planned, applied, anchor, served) = recovered(&data, &copy);

    assert_eq!(before, "store_unopened");
    assert_eq!((backed, planned, applied), (Some(0), Some(0), Some(0)));
    assert_eq!(anchor["made"], false, "{anchor}");
    let raised = anchor["raised"].as_array().cloned().unwrap_or_default();
    assert!(
        raised.contains(&json!({ "space": "dev", "value": "generation", "from": 0, "to": 1 })),
        "{anchor}"
    );
    assert!(served);
}
