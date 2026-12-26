// SPDX-License-Identifier: Apache-2.0
//! A session that dies and starts again at its address, through the built program against a
//! running munus: its first pull of new work shows what its registration still holds there, with
//! what was said, whether a pull of the session before it took it or a door did, beside what came
//! since; a task the session before it ended is not shown; and one that each session is shown and
//! none sees to is set aside at the line of three showings, however often the session starts (§3.3;
//! §4.5).

use serde_json::{Value, json};
use wire::{MadeAs, Position, Read, Signal, Text, Thing, Waited};

use super::{Place, leaf, opened, rule_of, served};
use crate::serve::regions::Door;
use crate::serve::running::{Running, dev};

/// A running munus, its port, and the sessions of `ana` and `bo` at it.
pub(super) struct Fleet {
    /// The directory of the test's own, the server's and the sessions'.
    pub(super) place: Place,
    /// The server.
    pub(super) running: Running,
    /// The port it listens on.
    pub(super) port: String,
    /// The registration of `agent/bo`, by its hold's id.
    pub(super) hold: String,
}

impl Fleet {
    /// Starts a munus whose owner declared the role `agent`, in a directory named for `name`, and
    /// the sessions of `ana` and `bo` at it.
    pub(super) fn started(name: &str) -> Self {
        let place = Place::made(name);
        let (running, _) = served(&place);
        Self::over(place, running)
    }

    /// Declares the role `agent` at `running`, which keeps its store in `place`, and starts the
    /// sessions of `ana` and `bo` at it.
    pub(super) fn over(place: Place, running: Running) -> Self {
        let port = running.address().port().to_string();
        let ruled = leaf(&place, "setup", &rule_of(&port, &["agent"]));
        assert_eq!(ruled["ok"], true, "{ruled}");
        let mut fleet = Self {
            place,
            running,
            port,
            hold: String::new(),
        };
        fleet.starts("ana");
        fleet.hold = fleet.starts("bo");
        fleet
    }

    /// Runs `words` as the session at `key`, which must print `ok`, and returns its result.
    pub(super) fn ran(&self, key: &str, words: &[&str]) -> Value {
        let line = leaf(&self.place, key, words);
        assert_eq!(line["ok"], true, "{words:?}: {line}");
        line["result"].clone()
    }

    /// Starts the session at `key`, for the first time or again, and returns its hold.
    pub(super) fn starts(&self, key: &str) -> String {
        let words = [
            "register", "--role", "agent", "--data", "data", "--port", &self.port,
        ];
        let hold = &self.ran(key, &words)["register"]["hold"];
        hold.as_str().unwrap_or_default().to_owned()
    }

    /// Sends `text` from `ana` to `agent/bo`, and returns the task it opened.
    pub(super) fn sent(&self, text: &str) -> String {
        let line = leaf(&self.place, "ana", &["send", "agent/bo", "--text", text]);
        assert_eq!(line["ok"], true, "{line}");
        opened(&line)
    }

    /// Pulls new work as `bo`, and returns each task shown, with what was said.
    pub(super) fn pulled(&self) -> Value {
        let pulled = self.ran("bo", &["pull"]);
        let shown = pulled["pull"]["shown"].as_array().cloned();
        (shown.unwrap_or_default().iter())
            .map(|shown| json!([shown["task"], shown["message"]["text"]]))
            .collect()
    }
}

/// A session that dies once it was shown a task, and starts again, is shown the task again by its
/// next pull of new work, with what was said, beside what came since; and its answer reaches the
/// sender.
///
/// Scenario: a running munus; `ana` sends `bo` `status?`; `bo`'s session pulls, and is shown it; it
/// dies, making no more calls; `ana` sends `and the docs?`; a new session of `bo`'s starts at the
/// same key with `munus register --role agent`, and runs `munus pull`, twice; it answers the first
/// task, and `ana` waits on it (§3.3, "The same principal supersedes itself").
///
/// Expected behavior:
/// - the new session's first pull shows the first task, with `status?`, then the second, with `and
///   the docs?`; and so does its second, in the same turn;
/// - `ana`'s wait is answered `ended`, with the new session's answer, `green`.
#[test]
fn a_session_that_starts_again_is_shown_what_the_one_before_it_was_shown() {
    let fleet = Fleet::started("again-shown");
    let first = fleet.sent("status?");
    let before = fleet.pulled();

    let second = fleet.sent("and the docs?");
    let hold = fleet.starts("bo");
    let after = [fleet.pulled(), fleet.pulled()];
    fleet.ran("bo", &["answer", &first, "--text", "green"]);
    let waited = fleet.ran("ana", &["wait", &first, "--seconds", "5"]);

    assert_eq!(before, json!([[first, "status?"]]));
    assert_eq!(hold, fleet.hold, "a new start keeps its registration");
    let both = json!([[first, "status?"], [second, "and the docs?"]]);
    assert_eq!(after, [both.clone(), both]);
    assert_eq!(waited["waited"], "ended", "{waited}");
    assert_eq!(waited["answer"]["text"], "green", "{waited}");
}

/// A task that a session's door took just before the session started again is shown to the new
/// session by its first pull of new work: the registration holds it, and no session's file ever
/// named it.
///
/// Scenario: a running munus; `bo`'s registration opens a door on this machine, which answers each
/// bell `taken`; `ana` sends `bo` `status?`, the door is rung, and the task leaves `waiting`; then
/// `bo`'s session starts again with `munus register --role agent`, and runs `munus pull` (§8.4,
/// rule 2).
///
/// Expected behavior:
/// - the door is rung that task, and the task reads `taken`;
/// - the new session's pull shows it, with `status?`.
#[test]
fn a_session_that_starts_again_is_shown_what_a_door_took_for_it() {
    let mut door = Door::open();
    let fleet = Fleet::started("again-door");
    let bo = fleet.running.client("bo");
    let opening = json!({ "door": { "registration": fleet.hold, "url": door.url() } });
    let signal: Signal = serde_json::from_value(opening).unwrap();
    bo.signal(&dev(), &signal).unwrap();

    let task = fleet.sent("status?");
    let rung = door.rung(1);
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/bo").unwrap()),
        Thing::Task(Text::new(&task).unwrap()),
    );
    let moved = bo.wait_changed(&dev(), &read, 1, (0, Position::Waiting));
    fleet.starts("bo");
    let shown = fleet.pulled();

    assert_eq!(rung.as_slice(), std::slice::from_ref(&task));
    assert!(matches!(moved, Ok(Waited::Changed(_))), "{moved:?}");
    assert_eq!(shown, json!([[task, "status?"]]));
}

/// A session that starts again is not shown a task that the session before it ended: what the
/// registration holds is open, and an ended task is nobody's.
///
/// Scenario: a running munus; `ana` sends `bo` four messages; `bo`'s session pulls them all,
/// answers the first, refuses the second and releases the third, and dies; a new session starts at
/// the same key, and runs `munus pull`.
///
/// Expected behavior:
/// - the first session is shown all four;
/// - the new session is shown the third, which waited for a holder again and which it takes, and
///   the fourth, which its registration held; the first and the second are not shown.
#[test]
fn a_session_that_starts_again_is_not_shown_what_the_one_before_it_ended() {
    let fleet = Fleet::started("again-ended");
    let tasks = ["one", "two", "three", "four"].map(|text| fleet.sent(text));
    let before = fleet.pulled();
    fleet.ran("bo", &["answer", &tasks[0], "--text", "done"]);
    fleet.ran("bo", &["refuse", &tasks[1], "--reason", "declined"]);
    fleet.ran("bo", &["release", &tasks[2]]);

    fleet.starts("bo");
    let after = fleet.pulled();

    assert_eq!(before.as_array().map(Vec::len), Some(4), "{before}");
    assert_eq!(after, json!([[tasks[2], "three"], [tasks[3], "four"]]));
}

/// A task that each of a runtime's sessions is shown, and none sees to, is set aside at the line of
/// three showings, though each showing was another session's: a task that kills its reader does not
/// kill it for ever.
///
/// Scenario: a running munus; `ana` sends `bo` `a trap`; then, four times over, a session of `bo`'s
/// starts at the same key, runs `munus pull` and dies, its turn unattended; `ana` reads the task
/// (§4.5).
///
/// Expected behavior:
/// - the first three are each shown the task, and the fourth nothing;
/// - the task reads `set_aside`.
#[test]
fn a_task_that_each_session_is_shown_and_none_sees_to_is_set_aside_across_starts() {
    let fleet = Fleet::started("again-aside");
    let task = fleet.sent("a trap");

    let mut shown = Vec::new();
    for _ in 0..4 {
        fleet.starts("bo");
        shown.push(fleet.pulled());
    }
    let read = fleet.ran("ana", &["read", "task", &task]);

    let once = json!([[task, "a trap"]]);
    assert_eq!(shown, [once.clone(), once.clone(), once, json!([])]);
    assert_eq!(read["task"]["position"], "set_aside", "{read}");
}
