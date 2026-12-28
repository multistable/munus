// SPDX-License-Identifier: Apache-2.0
//! Replicas of one runtime, which share a registration, through the built program against a running
//! munus, each with a state directory of its own, as on a machine of its own: one that joins is
//! shown what it takes and never what another is working on, so that neither its pulls nor the end
//! of its turn ends another's task, one it gave back among them; and a session that started anew is
//! shown what the one before it held, and not what a replica took since (§3.3).

use serde_json::{Value, json};

use super::started_again::Fleet;
use super::{Place, leaf};
use crate::serve::held::moved;
use crate::serve::running::Running;

/// A replica of `bo`'s runtime, its session's file kept in a directory of its own.
struct Replica(Place);

impl Replica {
    /// Starts a replica that joins `bo`'s registration at the incarnation `incarnation` of
    /// `fleet`'s munus, its file in a directory named for `name`.
    fn joins(fleet: &Fleet, name: &str, incarnation: &str) -> Self {
        let replica = Self(Place::made(name));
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
/// replica pulls, says a word about what it is shown, which it has taken on then, and attends its
/// turn; `bo`'s session answers the long question, and `ana` waits on it (§4.4).
///
/// Expected behavior:
/// - `ana`'s wait ends with the answer `the real answer`;
/// - the replica's pull shows the short one alone.
#[test]
fn a_replica_s_turn_never_ends_the_task_another_is_working_on() {
    let fleet = Fleet::started("replicas-turn");
    let long = fleet.sent("a long question");
    let before = fleet.pulled();

    let replica = Replica::joins(&fleet, "replicas-turn-joined", "1");
    let short = fleet.sent("a short one");
    let shown = replica.pulled();
    replica.ran(&["send", "agent/ana", "--about", &short, "--text", "on it"]);
    replica.ran(&["attend"]);
    fleet.ran("bo", &["answer", &long, "--text", "the real answer"]);
    let waited = fleet.ran("ana", &["wait", &long, "--seconds", "5"]);

    assert_eq!(before, json!([[long, "a long question"]]));
    assert_eq!(waited["answer"]["text"], "the real answer", "{waited}");
    assert_eq!(shown, [json!(short)]);
}

/// A task that a session gave back and a replica took is not ended by the session's attend, so the
/// replica's answer reaches the sender.
///
/// Scenario: a running munus; `ana` sends `bo` `a long question` and `a short one`; `bo`'s session
/// pulls, and is shown both; it gives the long one back and answers the short one; a replica joins
/// with the live incarnation, 1, and pulls; `bo`'s session attends its turn; the replica answers
/// the long question, and `ana` waits on it.
///
/// Expected behavior:
/// - the replica is shown the long one, which still reads `taken` after `bo`'s attend;
/// - `ana`'s wait ends with the replica's answer, `the real answer`.
#[test]
fn a_task_given_back_and_taken_by_a_replica_is_not_ended_by_the_session_that_gave_it_back() {
    let fleet = Fleet::started("replicas-given");
    let long = fleet.sent("a long question");
    let short = fleet.sent("a short one");
    fleet.pulled();
    fleet.ran("bo", &["release", &long]);
    fleet.ran("bo", &["answer", &short, "--text", "done"]);

    let replica = Replica::joins(&fleet, "replicas-given-joined", "1");
    let shown = replica.pulled();
    fleet.ran("bo", &["attend"]);
    let found = fleet.ran("ana", &["read", "task", &long]);

    assert_eq!(shown, [json!(long)]);
    assert_eq!(found["task"]["position"], "taken", "{found}");
    replica.ran(&["answer", &long, "--text", "the real answer"]);
    let waited = fleet.ran("ana", &["wait", &long, "--seconds", "5"]);
    assert_eq!(waited["answer"]["text"], "the real answer", "{waited}");
}

/// A later pull by the session that gave a task back does not make the task its own again: the
/// plane lists it, its seat holding it still by the replica's take, and the session's attend
/// leaves it open.
///
/// Scenario: a running munus; `ana` sends `bo` `a long question` and `a short one`; `bo`'s session
/// pulls, and is shown both; it gives the long one back; a replica joins with the live
/// incarnation, 1, and pulls; `bo`'s session pulls again, answers the short one and attends its
/// turn; the replica answers the long question, and `ana` waits on it.
///
/// Expected behavior:
/// - the long one still reads `taken` after `bo`'s attend;
/// - `ana`'s wait ends with the replica's answer, `the real answer`.
#[test]
fn a_task_given_back_and_taken_by_a_replica_stays_its_own_through_a_later_pull_of_the_session() {
    let fleet = Fleet::started("replicas-pulled-again");
    let long = fleet.sent("a long question");
    let short = fleet.sent("a short one");
    fleet.pulled();
    fleet.ran("bo", &["release", &long]);
    let replica = Replica::joins(&fleet, "replicas-pulled-again-joined", "1");
    replica.pulled();

    fleet.ran("bo", &["pull"]);
    fleet.ran("bo", &["answer", &short, "--text", "done"]);
    fleet.ran("bo", &["attend"]);
    let found = fleet.ran("ana", &["read", "task", &long]);

    assert_eq!(found["task"]["position"], "taken", "{found}");
    replica.ran(&["answer", &long, "--text", "the real answer"]);
    let waited = fleet.ran("ana", &["wait", &long, "--seconds", "5"]);
    assert_eq!(waited["answer"]["text"], "the real answer", "{waited}");
}

/// A pull by name that is refused `not_held` leaves nothing owed, so a task given back, pulled so
/// and then taken by a replica is still the replica's through a later pull of the session.
///
/// Scenario: a running munus; `ana` sends `bo` `a long question` and `a short one`; `bo`'s session
/// pulls, and is shown both; it gives the long one back, and pulls it by name; a replica joins
/// with the live incarnation, 1, and pulls; `bo`'s session pulls again, answers the short one and
/// attends its turn.
///
/// Expected behavior:
/// - the pull by name is refused `not_held`;
/// - the long one still reads `taken` after `bo`'s attend.
#[test]
fn a_task_given_back_and_pulled_by_name_stays_the_replica_s_that_took_it() {
    let fleet = Fleet::started("replicas-pulled-by-name");
    let long = fleet.sent("a long question");
    let short = fleet.sent("a short one");
    fleet.pulled();
    fleet.ran("bo", &["release", &long]);
    let refused = leaf(&fleet.place, "bo", &["pull", &long]);
    let replica = Replica::joins(&fleet, "replicas-pulled-by-name-joined", "1");
    replica.pulled();

    fleet.ran("bo", &["pull"]);
    fleet.ran("bo", &["answer", &short, "--text", "done"]);
    fleet.ran("bo", &["attend"]);
    let found = fleet.ran("ana", &["read", "task", &long]);

    assert_eq!(refused["error"]["reason"], "not_held", "{refused}");
    assert_eq!(found["task"]["position"], "taken", "{found}");
}

/// The pulls of replicas that join never count against the task another works on: at the line of
/// three showings it is not set aside, and the answer of the one that works on it lands.
///
/// Scenario: a running munus on the held clock; `ana` sends `bo` `a long job`; `bo`'s session pulls
/// it, and two replicas join with the live incarnation and pull; the clock is moved 3,700 seconds
/// on, past the hour a turn lasts, so that each of the three turns has ended with nothing said of
/// the task; a replica pulls again; `bo`'s session answers the task, and `ana` waits on it (§4.5).
///
/// Expected behavior:
/// - `ana`'s wait ends with the answer `finished`;
/// - no pull of a replica shows anything.
#[test]
fn the_pulls_of_replicas_never_set_aside_the_task_another_is_working_on() {
    let place = Place::made("replicas-count");
    let words = "--data data --port 0 --space dev --owner owner --clock held";
    let words: Vec<&str> = words.split(' ').collect();
    let running = Running::start_in(place.path(), &words);
    let fleet = Fleet::over(place, running);
    let task = fleet.sent("a long job");
    fleet.pulled();

    let replicas =
        ["replicas-count-one", "replicas-count-two"].map(|name| Replica::joins(&fleet, name, "1"));
    let mut shown: Vec<Value> = replicas.iter().flat_map(Replica::pulled).collect();
    let (_, now) = moved(&fleet.running, 0);
    moved(&fleet.running, now.unwrap() + 3_700);
    shown.extend(replicas[0].pulled());
    fleet.ran("bo", &["answer", &task, "--text", "finished"]);
    let waited = fleet.ran("ana", &["wait", &task, "--seconds", "0"]);

    assert_eq!(waited["answer"]["text"], "finished", "{waited}");
    assert_eq!(shown, Vec::<Value>::new());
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
