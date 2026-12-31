// SPDX-License-Identifier: Apache-2.0
//! A directory that an earlier release's own program wrote, served on by this build: the agents
//! that were at work as it was upgraded go on with the turn they had open.
//!
//! `older/` keeps, for each release whose spelling this build reads and no longer writes, the
//! `ledger` and the `anchor` its program left, byte for byte, and not the directory's token: that
//! of 0.1.0-alpha.4, spelling 4, of 0.1.0-alpha.6, spelling 6, which 0.1.0-alpha.5 wrote too, of
//! 0.1.0-alpha.11, spelling 7, which each release from 0.1.0-alpha.7 to it wrote too, and of 0.1.0,
//! spelling 8. Each was written over HTTP by `munus serve --data <dir> --clock held`, its clock
//! moved to 4,102,444,800, the first second of 2100, before the first act, so that a start on a
//! held clock, which is never behind the time the directory kept, finds its turn within its hour
//! whenever the test runs; and stopped by `SIGTERM`.

use serde_json::{Value, json};
use wire::{AgentSeat, Cursor, Pull, Signal, Text};

use crate::serve::kept_folder_named;
use crate::serve::running::{Running, act, dev};

/// What the program of 0.1.0-alpha.4 left: its store and its anchor.
const ALPHA_4: [(&str, &[u8]); 2] = [
    ("ledger", include_bytes!("older/0.1.0-alpha.4/ledger")),
    ("anchor", include_bytes!("older/0.1.0-alpha.4/anchor")),
];

/// What the program of 0.1.0-alpha.6 left: its store and its anchor.
const ALPHA_6: [(&str, &[u8]); 2] = [
    ("ledger", include_bytes!("older/0.1.0-alpha.6/ledger")),
    ("anchor", include_bytes!("older/0.1.0-alpha.6/anchor")),
];

/// What the program of 0.1.0-alpha.11 left: its store and its anchor.
const ALPHA_11: [(&str, &[u8]); 2] = [
    ("ledger", include_bytes!("older/0.1.0-alpha.11/ledger")),
    ("anchor", include_bytes!("older/0.1.0-alpha.11/anchor")),
];

/// What the program of 0.1.0 left: its store and its anchor.
const RELEASE_0_1_0: [(&str, &[u8]); 2] = [
    ("ledger", include_bytes!("older/0.1.0/ledger")),
    ("anchor", include_bytes!("older/0.1.0/anchor")),
];

/// The text `text`.
fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// Bo's seat.
fn bo() -> AgentSeat {
    AgentSeat::new(text("agent/bo"))
}

/// Whether `bytes` hold `wanted`.
fn holds(bytes: &[u8], wanted: &str) -> bool {
    bytes
        .windows(wanted.len())
        .any(|window| window == wanted.as_bytes())
}

/// What going on with bo's turn gave: whether the release's ledger keeps the turn and the cursor in
/// its spelling, the task and the text the first pull showed, what each act came to, the task the
/// second pull showed, and the position the cursor of that task answers.
#[derive(Debug, PartialEq)]
struct Went {
    spelled: [bool; 2],
    first: [Value; 2],
    landed: Vec<Result<(), String>>,
    second: Value,
    cursor: Value,
}

/// What going on with bo's turn gives, whichever release left the directory: the turn and the
/// cursor kept in its spelling, `task-1` shown with ana's `status?`, each act landed, `task-2`
/// shown, and the position 0, where the seat's place starts: the 1 that the release kept is read no
/// more.
fn went_on() -> Went {
    Went {
        spelled: [true, true],
        first: [json!("task-1"), json!("status?")],
        landed: vec![Ok(()); 4],
        second: json!("task-2"),
        cursor: json!("0"),
    }
}

/// Starts this build's program on the directory that a release's program left, `release`, in the
/// folder `name`, where bo's turn `u1` was open, its turn and its cursor kept in the spelling
/// `spelling`; and goes on with that turn as the agent at work would, giving what each step gave.
fn goes_on(name: &str, release: [(&str, &[u8]); 2], spelling: u64) -> Went {
    let folder = kept_folder_named(name);
    for (file, bytes) in release {
        std::fs::write(folder.join("kept").join(file), bytes).unwrap();
    }
    let words = ["--port", "0", "--clock", "held", "--data", "kept"];
    let running = Running::start_in(&folder, &words);
    let agent = running.client("bo");
    let pull = |turn: &str, task: &str| {
        let pull = Signal::Pull(Pull::new(bo(), text(turn), vec![text(task)]));
        serde_json::to_value(agent.signal(&dev(), &pull).unwrap()).unwrap()
    };
    let lands = |line: &str| {
        (agent.act(&dev(), &act(line)))
            .map(|_| ())
            .map_err(|error| format!("{error:?}"))
    };

    let again = pull("u1", "task-1");
    let landed = [
        r#"{"id":"b3","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"green"}"#,
        r#"{"id":"b4","act":"release","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#,
        r#"{"id":"b5","act":"attend","as":{"seat":"agent/bo"},"declared":["u1"]}"#,
        r#"{"id":"b6","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#,
    ]
    .map(lands);
    let next = pull("u2", "task-2");
    let cursor = Signal::Cursor(Cursor::new(bo(), text("task-2")));
    let reported = serde_json::to_value(agent.signal(&dev(), &cursor).unwrap()).unwrap();

    let spelled = [
        format!(r#"{{"spelling":{spelling},"turn":{{"Open""#),
        format!(r#"{{"spelling":{spelling},"cursor":1}}"#),
    ]
    .map(|written| holds(release[0].1, &written));
    let shown = &again["pull"]["shown"][0];
    Went {
        spelled,
        first: [shown["task"].clone(), shown["message"]["text"].clone()],
        landed: landed.to_vec(),
        second: next["pull"]["shown"][0]["task"].clone(),
        cursor: reported["cursor"]["kept"].clone(),
    }
}

/// A turn that was open as the release 0.1.0-alpha.4 was upgraded goes on under this build: its
/// agent is shown a task of it again, does its work, ends it, and goes on in a turn of this
/// build's.
///
/// Scenario: the directory that 0.1.0-alpha.4's program left, where the owner had declared `agent`,
/// ana and bo had registered, ana had sent bo `status?` and `and the other?`, and bo had taken
/// both, pulled them into the turn `u1` and reported `task-1` shown: the turn and the cursor are
/// kept in that release's spelling, 4. This build's program starts on the directory with the held
/// clock. Bo pulls `task-1` into `u1` a second time, answers it, releases `task-2`, and attends
/// `u1`, which rests on the turn; then he takes `task-2` again, pulls it into
/// `u2`, and reports it shown (§4.6).
///
/// Expected behavior:
/// - the first pull shows `task-1` with ana's message, and the second `task-2`;
/// - each act lands, the attend among them;
/// - his cursor answers the position 0: the 1 that the earlier release kept is read no more.
#[test]
fn a_turn_open_as_the_release_before_was_upgraded_goes_on_and_ends() {
    assert_eq!(goes_on("munus-older", ALPHA_4, 4), went_on());
}

/// A turn that was open as the release 0.1.0-alpha.6 was upgraded goes on under this build, which
/// spells two kinds more, as one open as 0.1.0-alpha.4 was upgraded does.
///
/// Scenario: the directory that 0.1.0-alpha.6's program left, where the owner had declared `agent`,
/// ana and bo had registered, ana had sent bo `status?` and `and the other?`, and bo had taken
/// both, pulled them into the turn `u1` and reported `task-1` shown: the turn and the cursor are
/// kept in that release's spelling, 6. This build's program starts on the directory with the held
/// clock, and bo goes on as in the case of 0.1.0-alpha.4 (§4.6).
///
/// Expected behavior:
/// - the first pull shows `task-1` with ana's message, and the second `task-2`;
/// - each act lands, the attend among them;
/// - his cursor answers the position 0: the 1 that the earlier release kept is read no more.
#[test]
fn a_turn_open_as_0_1_0_alpha_6_was_upgraded_goes_on_and_ends() {
    assert_eq!(goes_on("munus-older-6", ALPHA_6, 6), went_on());
}

/// A turn that was open as the release 0.1.0-alpha.11 was upgraded goes on under this build, which
/// keeps when each pull was made, though that release's own pulls keep no time.
///
/// Scenario: the directory that 0.1.0-alpha.11's program left, where the owner had declared `agent`,
/// ana and bo had registered, ana had sent bo `status?` and `and the other?`, and bo had taken
/// both, pulled them into the turn `u1` and reported `task-1` shown: the turn and the cursor are
/// kept in that release's spelling, 7. This build's program starts on the directory with the held
/// clock, and bo goes on as in the case of 0.1.0-alpha.4 (§4.6).
///
/// Expected behavior:
/// - the first pull shows `task-1` with ana's message, and the second `task-2`;
/// - each act lands, the attend among them;
/// - his cursor answers the position 0: the 1 that the earlier release kept is read no more.
#[test]
fn a_turn_open_as_0_1_0_alpha_11_was_upgraded_goes_on_and_ends() {
    assert_eq!(goes_on("munus-older-11", ALPHA_11, 7), went_on());
}

/// A turn that was open as the release 0.1.0 was upgraded goes on under this build, which keeps
/// what was reported shown by its task, and a seat's place by its position alone.
///
/// Scenario: the directory that 0.1.0's program left, where the owner had declared `agent`, ana and
/// bo had registered, ana had sent bo `status?` and `and the other?`, and bo had taken both, pulled
/// them into the turn `u1` and reported `task-1` shown: the turn and the cursor are kept in that
/// release's spelling, 8. He had then answered a third message of ana's, `task-3`, and sent her
/// `task-4`, which she had taken, pulled into the turn `v1` and reported shown. This build's
/// program starts on the directory with the held clock, and bo goes on as in the case of
/// 0.1.0-alpha.4 (§4.6).
///
/// Expected behavior:
/// - the first pull shows `task-1` with ana's message, and the second `task-2`;
/// - each act lands, the attend among them;
/// - his cursor answers the position 0: the 1 that the earlier release kept is read no more.
#[test]
fn a_turn_open_as_0_1_0_was_upgraded_goes_on_and_ends() {
    assert_eq!(goes_on("munus-older-release", RELEASE_0_1_0, 8), went_on());
}
