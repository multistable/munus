// SPDX-License-Identifier: Apache-2.0
//! A session that a newer start at its address replaced, through the built program against a
//! running munus: each session keeps its file in a state directory of its own, as two machines do.
//! Its acts are refused and change nothing, and the newer session goes on with its tasks; and a
//! session whose registration ended is refused under the one begun since, though both count the
//! same incarnation (§3.3, rule 3 and "The same principal supersedes itself"), its pull among them
//! where a task waits; a session that rejoins under a registration of its own is not, whatever take
//! the one before it left unsure. A start anew at a key that another session's file holds keeps none
//! of what that session left unsure.

use serde_json::{Value, json};

use super::kept::kept_take;
use super::started_again::Fleet;
use super::{Place, leaf, leaf_named, start_of};
use crate::serve::running::{act, dev};

/// Starts a session of `bo`'s at `fleet`'s server whose file is kept in `elsewhere`, and returns
/// its hold.
fn starts(fleet: &Fleet, elsewhere: &Place) -> Value {
    let data = fleet.place.path().join("data");
    let data = data.to_str().unwrap();
    let words = [
        "register",
        "--role",
        "agent",
        "--data",
        data,
        "--port",
        &fleet.port,
    ];
    let line = leaf(elsewhere, "bo", &words);
    assert_eq!(line["ok"], true, "{line}");
    line["result"]["register"]["hold"].clone()
}

/// Releases the registration of `fleet`'s `bo`, by an act of its client's own.
fn released(fleet: &Fleet) {
    let release = format!(
        r#"{{"id":"e1","act":"release","as":{{"seat":"agent/bo"}},"declared":[["hold","{}"]]}}"#,
        fleet.hold
    );
    (fleet.running.client("bo"))
        .act(&dev(), &act(&release))
        .unwrap();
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
    assert_eq!(hold, fleet.hold.as_str(), "the same registration");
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

/// A pull by a session whose registration was released is refused where a task waits at its seat,
/// which a later start of the same principal holds, and leaves both tasks there to that later one.
///
/// Scenario: a running munus; `bo`'s registration is released, and another session of `bo`'s starts
/// with a state directory of its own; the first session pulls; `ana` sends `bo` `status?` and `and
/// the docs?`; the first session pulls again, then the later one pulls.
///
/// Expected behavior:
/// - where nothing waits, the first session's pull is answered, with nothing shown;
/// - where the two wait, it is refused `not_holder`, and its one next action is `munus pull --help`,
///   not the start that would take the seat from the later session;
/// - the later session's pull shows both tasks.
#[test]
fn a_pull_by_a_session_whose_registration_ended_is_refused_where_a_task_waits() {
    let fleet = Fleet::started("released-pull");
    let elsewhere = Place::made("released-pull-later");
    released(&fleet);
    starts(&fleet, &elsewhere);

    let empty = leaf(&fleet.place, "bo", &["pull"]);
    let tasks = [fleet.sent("status?"), fleet.sent("and the docs?")];
    let former = leaf(&fleet.place, "bo", &["pull"]);
    let later = leaf(&elsewhere, "bo", &["pull"]);

    assert_eq!(empty["ok"], true, "{empty}");
    assert_eq!(empty["result"]["pull"]["shown"], json!([]), "{empty}");
    assert_eq!(former["error"]["reason"], "not_holder", "{former}");
    let next = former["next_actions"].as_array().unwrap();
    assert_eq!(next.len(), 1, "{former}");
    assert_eq!(next[0]["command"], "munus pull --help", "{former}");
    let shown = later["result"]["pull"]["shown"].as_array().unwrap();
    let shown: Vec<&Value> = shown.iter().map(|one| &one["task"]).collect();
    assert_eq!(shown, [&json!(tasks[0]), &json!(tasks[1])], "{later}");
}

/// A session that rejoins the seat once the registration has ended holds a new one, and is not kept
/// from the tasks that wait there by a take that the session before it left unsure under the old.
///
/// Scenario: a running munus; `ana` sends `bo` `status?` and `and the docs?`; `bo`'s session keeps a
/// take of the first, made under its start, as a lost answer leaves it, and its registration is
/// released; a session of `bo`'s named `b` starts at the same key and state directory with
/// `--incarnation 1`, then pulls.
///
/// Expected behavior:
/// - the start begins another hold;
/// - the pull is answered, and shows the second task.
#[test]
fn a_session_that_rejoins_over_another_s_unsure_take_is_shown_what_else_waits() {
    let fleet = Fleet::started("rejoined");
    let first = fleet.sent("status?");
    let second = fleet.sent("and the docs?");
    kept_take(&fleet.place, &fleet.port, &first);
    released(&fleet);

    let words = [&start_of(&fleet.port, "agent")[..], &["--incarnation", "1"]].concat();
    let started = leaf_named(&fleet.place, "bo", Some("b"), &words);
    let pulled = leaf_named(&fleet.place, "bo", Some("b"), &["pull"]);

    assert_eq!(started["ok"], true, "{started}");
    let hold = &started["result"]["register"]["hold"];
    assert_ne!(hold, fleet.hold.as_str(), "{started}");
    let shown = pulled["result"]["pull"]["shown"].as_array();
    let shown: Vec<&Value> = (shown.into_iter().flatten())
        .map(|one| &one["task"])
        .collect();
    assert_eq!(shown, [second.as_str()], "{pulled}");
}

/// A start anew at a key whose file another session, named by `MUNUS_SESSION` or by none, holds
/// keeps none of what that session left unsure: what landed is recorded, and the rest, made under
/// the start it replaced, would be refused. So its pull takes the task that a lost take named.
///
/// Scenario: a running munus; `ana` sends `bo` `status?`; `bo`'s session keeps a take of it, made
/// under its start, as a lost answer leaves it; a session of `bo`'s named `b` starts anew at the
/// same key and state directory, then pulls.
///
/// Expected behavior:
/// - the newer session's file keeps no act;
/// - its pull takes the task and shows it, with what `ana` said.
#[test]
fn a_start_anew_keeps_none_of_another_session_s_unsure_acts_and_takes_their_task() {
    let fleet = Fleet::started("another-s");
    let task = fleet.sent("status?");
    kept_take(&fleet.place, &fleet.port, &task);

    let words = [
        "register",
        "--role",
        "agent",
        "--data",
        "data",
        "--port",
        &fleet.port,
    ];
    let started = leaf_named(&fleet.place, "bo", Some("b"), &words);
    let sessions = cli::session::Sessions::of(&fleet.place.path().join("state"));
    let unsure = sessions.read("bo").unwrap().unwrap().unsure;
    let pulled = leaf_named(&fleet.place, "bo", Some("b"), &["pull"]);

    assert_eq!(started["ok"], true, "{started}");
    assert!(
        unsure.is_empty(),
        "{:?}",
        unsure.iter().map(|kept| &kept.says).collect::<Vec<_>>()
    );
    assert_eq!(pulled["ok"], true, "{pulled}");
    let shown = &pulled["result"]["pull"]["shown"];
    assert_eq!(shown[0]["task"], task.as_str(), "{pulled}");
    assert_eq!(shown[0]["message"]["text"], "status?", "{pulled}");
}
