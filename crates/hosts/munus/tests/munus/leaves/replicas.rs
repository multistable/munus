// SPDX-License-Identifier: Apache-2.0
//! Replicas of one runtime, which share a registration, through the built program against a running
//! munus, each with a state directory of its own, as on a machine of its own: one that joins is
//! shown what it takes and never what another is working on, so that neither its pulls nor the end
//! of its turn ends another's task; and a session that started anew is shown what the one before
//! it held, and not what a replica took since (§3.3).

use serde_json::{Value, json};

use super::started_again::Fleet;
use super::{Place, leaf};

/// A replica of `bo`'s runtime, its session's file kept in a directory of its own.
struct Replica(Place);

impl Replica {
    /// Starts a replica that joins `bo`'s registration at the incarnation `incarnation` of
    /// `fleet`'s munus, its file in a directory named for `name`.
    fn joins(fleet: &Fleet, name: &str, incarnation: &str) -> Self {
        let replica = Self(Place::made(name));
        let data = fleet.place.path().join("data");
        let data = data.to_str().unwrap();
        let words = ["register", "--data", data, "--port", &fleet.port];
        let joining = [&words[..], &["--incarnation", incarnation]].concat();
        let joined = replica.ran(&joining);
        assert_eq!(joined["register"]["hold"], fleet.hold.as_str(), "{joined}");
        replica
    }

    /// Runs `words` as the replica, which must print `ok`, and returns its result.
    fn ran(&self, words: &[&str]) -> Value {
        let line = leaf(&self.0, "bo", words);
        assert_eq!(line["ok"], true, "{words:?}: {line}");
        line["result"].clone()
    }

    /// Pulls new work, and returns each task shown.
    fn pulled(&self) -> Vec<Value> {
        let shown = self.ran(&["pull"])["pull"]["shown"].as_array().cloned();
        (shown.unwrap_or_default().iter())
            .map(|shown| shown["task"].clone())
            .collect()
    }
}

/// A replica that joins is not shown the task another works on, and its turn's attend leaves that
/// task open, so the answer of the one that works on it reaches the sender.
///
/// Scenario: a running munus; `ana` sends `bo` `a long question`; `bo`'s session pulls it, and
/// works on it; a replica joins with the live incarnation, 1; `ana` sends `a short one`; the
/// replica pulls, answers what it is shown, pulls again, and attends its turn; `bo`'s session
/// answers the long question, and `ana` waits on it.
///
/// Expected behavior:
/// - the replica's pulls show the short one first, and then nothing;
/// - `ana`'s wait ends with the answer `the real answer`.
#[test]
fn a_replica_s_turn_never_ends_the_task_another_is_working_on() {
    let fleet = Fleet::started("replicas-turn");
    let long = fleet.sent("a long question");
    let before = fleet.pulled();

    let replica = Replica::joins(&fleet, "replicas-turn-joined", "1");
    let short = fleet.sent("a short one");
    let first = replica.pulled();
    replica.ran(&["answer", &short, "--text", "done"]);
    let then = replica.pulled();
    replica.ran(&["attend"]);
    fleet.ran("bo", &["answer", &long, "--text", "the real answer"]);
    let waited = fleet.ran("ana", &["wait", &long, "--seconds", "5"]);

    assert_eq!(before, json!([[long, "a long question"]]));
    assert_eq!(waited["answer"]["text"], "the real answer", "{waited}");
    assert_eq!((first, then), (vec![json!(short)], Vec::new()));
}

/// The pulls of replicas that join never count against the task another works on: however many
/// come and go, it is not set aside, and the answer of the one that works on it lands.
///
/// Scenario: a running munus; `ana` sends `bo` `a long job`; `bo`'s session pulls it; four
/// replicas, one after another, join with the live incarnation and pull, one more than the line of
/// three showings; `ana` reads the task; `bo`'s session answers it, and `ana` waits on it (§4.5).
///
/// Expected behavior:
/// - each replica is shown nothing, and the task still reads `taken`;
/// - `ana`'s wait ends with the answer `finished`.
#[test]
fn the_pulls_of_replicas_never_set_aside_the_task_another_is_working_on() {
    let fleet = Fleet::started("replicas-count");
    let task = fleet.sent("a long job");
    fleet.pulled();

    let shown: Vec<Vec<Value>> = (0..4)
        .map(|nth| Replica::joins(&fleet, &format!("replicas-count-{nth}"), "1").pulled())
        .collect();
    let read = fleet.ran("ana", &["read", "task", &task]);
    fleet.ran("bo", &["answer", &task, "--text", "finished"]);
    let waited = fleet.ran("ana", &["wait", &task, "--seconds", "5"]);

    assert_eq!(shown, vec![Vec::<Value>::new(); 4]);
    assert_eq!(read["task"]["position"], "taken", "{read}");
    assert_eq!(waited["answer"]["text"], "finished", "{waited}");
}

/// A session that started anew is shown what the one before it held by its first pull of new work
/// alone: a task that a replica takes after it is the replica's.
///
/// Scenario: a running munus; `ana` sends `bo` `status?`; `bo`'s session pulls it and dies; a new
/// one starts at the same key, and pulls; a replica joins it with the incarnation it began, 2;
/// `ana` sends `and the docs?`, and the replica pulls; the new session pulls again.
///
/// Expected behavior:
/// - the replica is shown the second task alone;
/// - the new session's pulls each show the first task alone.
#[test]
fn a_session_that_starts_again_is_not_shown_what_a_replica_took_after_its_first_pull() {
    let fleet = Fleet::started("replicas-after");
    let first = fleet.sent("status?");
    fleet.pulled();

    fleet.starts("bo");
    let inherited = fleet.pulled();
    let replica = Replica::joins(&fleet, "replicas-after-joined", "2");
    let second = fleet.sent("and the docs?");
    let taken = replica.pulled();
    let after = fleet.pulled();

    assert_eq!(taken, [json!(second)]);
    let its_own = json!([[first, "status?"]]);
    assert_eq!([inherited, after], [its_own.clone(), its_own]);
}
