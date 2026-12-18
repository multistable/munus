// SPDX-License-Identifier: Apache-2.0
//! A front that a newer start at its seat replaced: munus refuses its next act `superseded`, and
//! it ends, leaving every task to the newer start.

use std::time::Duration;

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place};
use crate::serve::running::{dev, registration};

/// A newer start at the front's seat ends the command at its next act: one refusal, `superseded`,
/// and it takes no other task, and gives back none of those it held, which are the newer start's.
///
/// Scenario: the front runs, and holds the task of `ana`'s `slow`, which the agent works on until
/// told; `bo` registers the front's seat anew; then `ana` sends the seat `bonjour`.
///
/// Expected behavior:
/// - the front ends, its last line the refusal `superseded`, exit 4, as its class says;
/// - the task it held reads `working` still, and the later one `waiting`.
#[test]
fn a_newer_start_at_the_front_s_seat_ends_it() {
    let place = Place::made("replaced");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let held = place.send("ana", "n1", &json!("slow"), &[]);
    let working = place.reads("ana", &held, "working");

    (place.running.client("bo"))
        .act(&dev(), &registration("bo"))
        .unwrap();
    let later = place.send("ana", "n2", &json!("bonjour"), &[]);
    let ended = (front.out).until_quiet(|text| text.contains(r#""ok":false"#), CARRIED);
    let status = front.exited(Duration::from_secs(5));
    let written = front.written();

    assert!(working && ended, "{written}");
    assert_eq!(
        status.and_then(|status| status.code()),
        Some(4),
        "{written}"
    );
    let last: Value =
        serde_json::from_str(written.lines().rfind(|line| line.starts_with('{')).unwrap()).unwrap();
    assert_eq!(last["error"]["reason"], "superseded", "{written}");
    let left = [&held, &later].map(|task| place.task("ana", task)["position"].clone());
    assert_eq!(left, ["working", "waiting"], "{written}");
}
