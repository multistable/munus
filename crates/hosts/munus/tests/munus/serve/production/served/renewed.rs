// SPDX-License-Identifier: Apache-2.0
//! A run that makes several calls, against a served munus, whose credential the server stops taking
//! as the run begins: the credential is got again once, and each call after it goes out with the
//! one got again.

use serde_json::{Value, json};

use super::{Issuer, Place, leaf, now, opened, served};
use crate::serve::running::Running;

/// Starts a served munus in `place`, whose owner declares `agent`, open to any principal, `ana` and
/// `bo` registered and two messages of `ana`'s sent to `bo`, whose command prints a valid
/// credential on its first `valid` runs, then one that expired an hour ago, then a valid one from
/// then on. Returns it with the two tasks.
fn two_sent(place: &Place, valid: usize) -> (Running, [String; 2]) {
    let issuer = Issuer::new();
    let (running, url) = served(place, &issuer);
    place.profile(Some(&url));
    let signed = |sub: &str, at: u64| issuer.signed(sub, "munus-dev", at);
    let good = signed("agent:bo", now());
    let expired = signed("agent:bo", now() - 7_200);
    let mut printing = vec![good.as_str(); valid];
    printing.extend([expired.as_str(), good.as_str()]);
    place.issues("setup", &[&signed("operator:7", now())]);
    place.issues("ana", &[&signed("agent:ana", now())]);
    place.issues("bo", &printing);
    let rule = ["rule", "agent", "--eligible", "any", "--scope", "key"];
    ran(place, "setup", &rule);
    for key in ["ana", "bo"] {
        ran(place, key, &["register", "--role", "agent"]);
    }
    let sent = |text| ran(place, "ana", &["send", "agent/bo", "--text", text]);
    (running, ["one", "two"].map(|text| opened(&sent(text))))
}

/// Runs `words` as the session at `key` in `place`, and returns the line printed.
fn ran(place: &Place, key: &str, words: &[&str]) -> Value {
    leaf(place, key, words, &[]).line
}

/// An attend of a turn that showed two tasks goes through with one renewal: both cursors, the
/// attend and the reads after it go out with the credential got again.
///
/// Scenario: a served munus; `bo` was sent two tasks and pulls them; from then on his command
/// prints a credential that expired an hour ago, then a valid one; `munus attend`.
///
/// Expected behavior:
/// - the attend prints its receipt, and the command ran twice for it;
/// - `ana` reads each task closed, completed by attention, and `bo`'s session names neither.
#[test]
fn an_attend_of_two_tasks_goes_through_with_one_renewal() {
    let place = Place::made("renewed-attend");
    let (_running, tasks) = two_sent(&place, 2);
    let pulled = ran(&place, "bo", &["pull"]);
    let before = place.runs("bo");

    let attended = ran(&place, "bo", &["attend"]);

    let shown = pulled["result"]["pull"]["shown"].as_array().map(Vec::len);
    assert_eq!((shown, before), (Some(2), 2), "{pulled}");
    assert!(attended["result"]["id"].is_string(), "{attended}");
    assert_eq!(place.runs("bo"), 4);
    for task in &tasks {
        let read = ran(&place, "ana", &["read", "task", task]);
        assert_eq!(read["result"]["task"]["detail"], "attention", "{read}");
    }
    let kept = std::fs::read_to_string(place.path().join("state/sessions/bo.json")).unwrap();
    let kept: Value = serde_json::from_str(&kept).unwrap();
    assert_eq!(kept["turn"]["named"], json!([]), "{kept}");
}

/// A pull of new work goes through with one renewal: its read of the seat, its takes and the pull
/// itself.
///
/// Scenario: a served munus; `bo` was sent two tasks; from then on his command prints a credential
/// that expired an hour ago, then a valid one; `munus pull`.
///
/// Expected behavior:
/// - the pull shows both tasks, and the command ran twice for it.
#[test]
fn a_pull_of_new_work_goes_through_with_one_renewal() {
    let place = Place::made("renewed-pull");
    let (_running, _) = two_sent(&place, 1);

    let pulled = ran(&place, "bo", &["pull"]);

    let shown = pulled["result"]["pull"]["shown"].as_array().map(Vec::len);
    assert_eq!((shown, place.runs("bo")), (Some(2), 3), "{pulled}");
}
