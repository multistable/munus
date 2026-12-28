// SPDX-License-Identifier: Apache-2.0
//! What outlives a server kept in memory, met by the next one at its address, which uses its token
//! again: a runtime that goes on, an open turn, and an act whose answer was lost. Each names a hold
//! or a task of the earlier server by its id, and reaches none of the next one's, since the ids of
//! the two begin apart.

use serde_json::Value;
use wire::{AgentSeat, Pull, Signal, Text};

use super::kept::{kept_answer, kept_take};
use super::{Place, leaf, opened};
use crate::booked::{Booked, booked};
use crate::serve::running::{Running, act, dev};

/// An address where one server kept in memory follows another, and the sessions kept beside it.
struct Address {
    /// The directory of the test's own, the servers' and the sessions'.
    place: Place,
    /// The port of each server, held for them.
    booked: Booked,
}

impl Address {
    /// Returns an address, in a directory named for `name`, where an earlier server was: `bo` had a
    /// session there, at the role `agent`, `cy` one at a role of its own, and `cy` had sent `bo` a
    /// task. With it, that task's id, after `left` did, at the earlier server, what the test needs
    /// of it: it is given the address and the task.
    fn after(name: &str, left: impl FnOnce(&Self, &str)) -> (Self, String) {
        let address = Self {
            place: Place::made(name),
            booked: booked(),
        };
        let mut earlier = address.serves();
        address.starts("bo", "agent");
        address.starts("cy", "cy");
        let task = address.sent("an earlier question");
        left(&address, &task);
        assert!(earlier.signalled("KILL").is_some());
        (address, task)
    }

    /// Starts `munus serve` with no data directory at the address, once it is ready; its A2A at a
    /// port the system chooses.
    fn serves(&self) -> Running {
        let state = self.place.path().join("state");
        let variables = [
            ("MUNUS_STATE_DIR", state.to_str().unwrap()),
            ("MUNUS_A2A_PORT", "0"),
        ];
        let words = ["--port", &self.port()];
        let running = Running::start_with(self.place.path(), &words, &variables);
        assert!(running.ready().is_some(), "{}", running.err());
        running
    }

    /// Returns the port, as a word of a line.
    fn port(&self) -> String {
        self.booked.port().to_string()
    }

    /// Runs `words` as the session at `key`, which must print `ok`, and returns the line.
    fn ran(&self, key: &str, words: &[&str]) -> Value {
        let line = leaf(&self.place, key, words);
        assert_eq!(line["ok"], true, "{words:?}: {line}");
        line
    }

    /// Starts the session at `key`, at `role`, by the port alone.
    fn starts(&self, key: &str, role: &str) {
        self.ran(key, &["register", "--role", role, "--port", &self.port()]);
    }

    /// Sends `text` from `cy` to `agent/bo`, and returns the task it opened.
    fn sent(&self, text: &str) -> String {
        opened(&self.ran("cy", &["send", "agent/bo", "--text", text]))
    }

    /// Returns where `cy` reads that `task` stands.
    fn position(&self, task: &str) -> Value {
        self.ran("cy", &["read", "task", task])["result"]["task"]["position"].clone()
    }

    /// Returns the text of `bo`'s session's file; or, given `text`, writes it there first.
    fn session(&self, text: Option<&str>) -> String {
        let file = self.place.path().join("state/sessions/bo.json");
        if let Some(text) = text {
            std::fs::write(&file, text).unwrap();
        }
        std::fs::read_to_string(file).unwrap()
    }
}

/// A runtime that goes on across the restart holds nothing at the next server, though another of
/// its principal's took its seat there.
///
/// Scenario: `bo`'s session at an earlier server; at the next one at the address, a new session of
/// `bo`'s registers, and `cy` sends it a task; then the first session, its file as it was, takes
/// the task.
///
/// Expected behavior:
/// - the take is refused `not_holder`, and the task waits still;
/// - the new session's take of it lands.
#[test]
fn a_runtime_that_outlives_its_server_holds_nothing_at_the_next_one() {
    let (address, _) = Address::after("apart-alive", |_, _| {});
    let first = address.session(None);

    let _next = address.serves();
    address.starts("bo", "agent");
    let new = address.session(None);
    address.starts("cy", "cy");
    let task = address.sent("cy's question");
    address.session(Some(&first));
    let taken = leaf(&address.place, "bo", &["take", &task]);
    let stands = address.position(&task);
    address.session(Some(&new));

    assert_eq!(taken["error"]["reason"], "not_holder", "{taken}");
    assert_eq!(stands, "waiting");
    address.ran("bo", &["take", &task]);
}

/// The attend of a turn left open at an earlier server reports nothing at the next one, so no task
/// there ends that its runtime showed nobody.
///
/// Scenario: `bo` was shown a task at an earlier server, and its turn is open; at the next one at
/// the address, `bo` registers, `cy` sends it a task, and a second runtime of `bo`'s, which calls
/// the server itself, takes it, pulls it and reports nothing; then the first session, its file as it was,
/// attends, and after it the second runtime attends its own turn.
///
/// Expected behavior:
/// - the first attend is refused `not_holder`;
/// - after the second, which lands, the task is `taken` still.
#[test]
fn an_attend_of_an_earlier_server_s_turn_ends_no_task_of_the_next_one() {
    let (address, _) = Address::after("apart-shown", |address, task| {
        let pulled = address.ran("bo", &["pull"]);
        assert_eq!(pulled["result"]["pull"]["shown"][0]["task"], task);
    });
    let first = address.session(None);

    let next = address.serves();
    address.starts("bo", "agent");
    address.starts("cy", "cy");
    let task = address.sent("cy's question");
    let second = next.client("bo");
    let take = format!(
        r#"{{"id":"e1","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
    );
    second.act(&dev(), &act(&take)).unwrap();
    let seat = AgentSeat::new(Text::new("agent/bo").unwrap());
    let pull = Pull::new(
        seat,
        Text::new("t1").unwrap(),
        vec![Text::new(&task).unwrap()],
    );
    second.signal(&dev(), &Signal::Pull(pull)).unwrap();
    address.session(Some(&first));
    let attended = leaf(&address.place, "bo", &["attend"]);
    let attend = r#"{"id":"e2","act":"attend","as":{"seat":"agent/bo"},"declared":["t1"]}"#;
    second.act(&dev(), &act(attend)).unwrap();

    assert_eq!(address.position(&task), "taken");
    assert_eq!(attended["error"]["reason"], "not_holder", "{attended}");
}

/// A take kept unsure at an earlier server, which the next attend sends by itself, takes no task of
/// the next server's.
///
/// Scenario: `bo` keeps a take of an earlier server's second task, as a lost answer leaves it; at the
/// next server at the address, `bo` registers, `cy` sends it a task, and `bo` pulls, which opens its
/// turn; `cy` sends it a second, which it is not shown; and `bo` attends.
///
/// Expected behavior:
/// - the attend lands, and `cy`'s second task waits still.
#[test]
fn a_take_kept_for_an_earlier_server_takes_no_task_of_the_next_one() {
    let (address, _) = Address::after("apart-take", |address, _| {
        let second = address.sent("a second earlier question");
        kept_take(&address.place, &address.port(), &second);
    });

    let _next = address.serves();
    address.starts("bo", "agent");
    address.starts("cy", "cy");
    address.sent("cy's question");
    address.ran("bo", &["pull"]);
    let second = address.sent("cy's second question");
    address.ran("bo", &["attend"]);

    assert_eq!(address.position(&second), "waiting");
}

/// An answer kept unsure at an earlier server withholds no report at the next one: a task shown
/// there ends with its turn.
///
/// Scenario: `bo` keeps an answer to an earlier server's task, as a lost reply leaves it; at the
/// next server at the address, `bo` registers, `cy` sends it a task, and `bo` pulls, is shown it,
/// and attends.
///
/// Expected behavior:
/// - `cy`'s task is closed.
#[test]
fn an_answer_kept_for_an_earlier_server_withholds_no_report_at_the_next_one() {
    let (address, _) = Address::after("apart-answer", |address, task| {
        address.ran("bo", &["take", task]);
        kept_answer(&address.place, &address.port(), task);
    });

    let _next = address.serves();
    address.starts("bo", "agent");
    address.starts("cy", "cy");
    let task = address.sent("cy's question");
    let pulled = address.ran("bo", &["pull"]);
    address.ran("bo", &["attend"]);

    assert_eq!(
        pulled["result"]["pull"]["shown"][0]["task"],
        task.as_str(),
        "{pulled}"
    );
    assert_eq!(address.position(&task), "closed");
}
