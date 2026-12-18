// SPDX-License-Identifier: Apache-2.0
//! A session that a newer start at its address replaced, through the built program against a
//! running munus: each session keeps its file in a state directory of its own, as two machines do.
//! Its acts are refused and change nothing, and the newer session goes on with its tasks; and a
//! session whose registration ended is refused under the one begun since, though both count the
//! same incarnation (§3.3, rule 3 and "The same principal supersedes itself").

use serde_json::{Value, json};

use super::started_again::Fleet;
use super::{Place, leaf};
use crate::serve::running::{act, dev};

/// Starts a session of `bo`'s at `fleet`'s server whose file is kept in `elsewhere`, and returns
/// its hold.
fn starts(fleet: &Fleet, elsewhere: &Place) -> Value {
    let data = fleet.place.path().join("data");
    let data = data.to_str().unwrap();
    let words = ["register", "--data", data, "--port", &fleet.port];
    let line = leaf(elsewhere, "bo", &words);
    assert_eq!(line["ok"], true, "{line}");
    line["result"]["register"]["hold"].clone()
}

/// The acts of a session that a newer start replaced are refused `superseded`, its answer to the
/// task in its hands among them, and the newer session answers that task.
///
/// Scenario: a running munus; `ana` sends `bo` `status?`; `bo`'s session pulls it; a newer session
/// of `bo`'s starts with a state directory of its own; `ana` sends `and the docs?`; the first
/// session answers the first task, takes the second and attends its turn; the newer session pulls,
/// and answers the first; `ana` waits on it.
///
/// Expected behavior:
/// - each act of the first session is refused `superseded`, with that reason's fix and no next
///   action, which would lead it back;
/// - the newer session is shown both tasks, and `ana`'s wait ends with its answer, `green`.
#[test]
fn the_acts_of_a_replaced_session_are_refused_and_the_newer_one_goes_on() {
    let fleet = Fleet::started("replaced");
    let elsewhere = Place::made("replaced-newer");
    let first = fleet.sent("status?");
    let before = fleet.pulled();

    let hold = starts(&fleet, &elsewhere);
    let second = fleet.sent("and the docs?");
    let refused = [
        vec!["answer", &first, "--text", "too late"],
        vec!["take", &second],
        vec!["attend"],
    ]
    .map(|words| leaf(&fleet.place, "bo", &words));
    let pulled = leaf(&elsewhere, "bo", &["pull"]);
    let answered = leaf(&elsewhere, "bo", &["answer", &first, "--text", "green"]);
    let waited = fleet.ran("ana", &["wait", &first, "--seconds", "5"]);

    assert_eq!(before, json!([[first, "status?"]]));
    assert_eq!(
        hold,
        fleet.hold.as_str(),
        "a new start keeps its registration"
    );
    for line in &refused {
        assert_eq!(line["error"]["reason"], "superseded", "{line}");
        assert_eq!(line["fix"], wire::Reason::Superseded.fix(), "{line}");
        assert_eq!(line["next_actions"], json!([]), "{line}");
    }
    let shown = pulled["result"]["pull"]["shown"].as_array();
    assert_eq!(shown.map(Vec::len), Some(2), "{pulled}");
    assert_eq!(answered["ok"], true, "{answered}");
    assert_eq!(waited["answer"]["text"], "green", "{waited}");
}

/// A session whose registration was released acts under none: the registration that a later start
/// began, at the same incarnation, is not its own.
///
/// Scenario: a running munus; `bo`'s session starts twice at its key, which makes its incarnation
/// 2, and its registration is released; another session of `bo`'s starts with a state directory of
/// its own, which begins a registration at incarnation 2; `ana` sends `bo` `status?`; each session
/// takes it, the first one first.
///
/// Expected behavior:
/// - the later start begins another hold;
/// - the first session's take is refused `not_holder`, and the later session's lands.
#[test]
fn a_session_whose_registration_ended_is_refused_under_the_one_begun_since() {
    let fleet = Fleet::started("released");
    let elsewhere = Place::made("released-later");
    let again = fleet.starts("bo");
    let release = format!(
        r#"{{"id":"e1","act":"release","as":{{"seat":"agent/bo"}},"declared":[["hold","{again}"]]}}"#
    );
    (fleet.running.client("bo"))
        .act(&dev(), &act(&release))
        .unwrap();

    let later = starts(&fleet, &elsewhere);
    let task = fleet.sent("status?");
    let former = leaf(&fleet.place, "bo", &["take", &task]);
    let live = leaf(&elsewhere, "bo", &["take", &task]);

    assert_ne!(later, again.as_str());
    assert_eq!(former["error"]["reason"], "not_holder", "{former}");
    assert_eq!(live["ok"], true, "{live}");
}
