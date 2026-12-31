// SPDX-License-Identifier: Apache-2.0
//! A directory that an earlier release's own program wrote, served on by this build: the agents
//! that were at work as it was upgraded go on with the turn they had open, a task reported shown to
//! that release is to be reported again, and what came back to a seat is news until it is reported.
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
use wire::{AgentSeat, Cursor, MadeAs, News, Pull, Read, Seen, Signal, Signalled, Text, Thing};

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

/// Starts this build's program, on a held clock, on the directory that a release's program left,
/// `release`, in the folder `name`.
fn started(name: &str, release: [(&str, &[u8]); 2]) -> Running {
    let folder = kept_folder_named(name);
    for (file, bytes) in release {
        std::fs::write(folder.join("kept").join(file), bytes).unwrap();
    }
    let words = ["--port", "0", "--clock", "held", "--data", "kept"];
    Running::start_in(&folder, &words)
}

/// Starts this build's program on the directory that a release's program left, `release`, in the
/// folder `name`, where bo's turn `u1` was open, its turn and its cursor kept in the spelling
/// `spelling`; and goes on with that turn as the agent at work would, giving what each step gave.
fn goes_on(name: &str, release: [(&str, &[u8]); 2], spelling: u64) -> Went {
    let running = started(name, release);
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

/// A task reported shown to an earlier release is not completed by the end of its turn under this
/// build: it stays with its holder until this build is told that it was shown.
///
/// Scenario: the directory that 0.1.0's program left, where bo held `task-1` and `task-2`, both
/// pulled into the turn `u1`, and had reported `task-1` shown; and ana held `task-4`, pulled into
/// `v1` and reported shown. This build's program starts on it. Bo attends `u1`, and ana `v1`; then
/// bo pulls his two tasks into `u2`, reports `task-1` shown, and attends `u2` (§4.5, §4.6).
///
/// Expected behavior:
/// - after `u1` and `v1` each of the three is taken, and none has ended;
/// - after `u2`, `task-1` is closed, completed by attention, and `task-2` is still taken.
#[test]
fn a_task_reported_before_an_upgrade_is_not_completed_by_its_turn_and_stays_held() {
    let running = started("munus-older-reported", RELEASE_0_1_0);
    let attends = |who: &str, id: &str, turn: &str| {
        let line = format!(
            r#"{{"id":"{id}","act":"attend","as":{{"seat":"agent/{who}"}},"declared":["{turn}"]}}"#
        );
        running.client(who).act(&dev(), &act(&line)).unwrap()
    };
    let stands = |who: &str, task: &str| {
        let seat = MadeAs::Seat(text(&format!("agent/{who}")));
        let read = Read::new(seat, Thing::Task(text(task)));
        let seen = running.client(who).read(&dev(), &read).unwrap();
        let seen = serde_json::to_value(seen).unwrap();
        (
            seen["task"]["position"].clone(),
            seen["task"]["detail"].clone(),
        )
    };

    let _receipts = [attends("bo", "b3", "u1"), attends("ana", "a5", "v1")];
    let left = [("bo", "task-1"), ("bo", "task-2"), ("ana", "task-4")]
        .map(|(who, task)| stands(who, task));
    let bo_s = running.client("bo");
    let pull = Pull::new(bo(), text("u2"), vec![text("task-1"), text("task-2")]);
    let _pulled = bo_s.signal(&dev(), &Signal::Pull(pull)).unwrap();
    let cursor = Signal::Cursor(Cursor::new(bo(), text("task-1")));
    let _reported = bo_s.signal(&dev(), &cursor).unwrap();
    let _receipt = attends("bo", "b4", "u2");

    let held = (json!("taken"), Value::Null);
    assert_eq!(left, [held.clone(), held.clone(), held.clone()]);
    assert_eq!(
        stands("bo", "task-1"),
        (json!("closed"), json!("attention"))
    );
    assert_eq!(stands("bo", "task-2"), held);
}

/// Every seat's place starts before anything after an upgrade, so that an answer a later report had
/// passed under the earlier release is news again.
///
/// Scenario: the directory that 0.1.0's program left, where bo's answer to ana's `task-3` had come
/// back to her, and she had then reported `task-4`, which came after it: that release kept her seat
/// as shown through 3. This build's program starts on it. Ana reports `task-4` shown again, reads
/// her news, and reports its last item shown (§4.6).
///
/// Expected behavior:
/// - her report of `task-4` is answered the position 0;
/// - her news holds the message that joined `task-3` and its ending, and not `task-4`;
/// - the report of the last of them is answered the position 2, and nothing is left.
#[test]
fn what_came_back_before_an_upgrade_is_news_until_it_is_reported() {
    let running = started("munus-older-news", RELEASE_0_1_0);
    let ana = running.client("ana");
    let at = AgentSeat::new(text("agent/ana"));
    let news = || {
        let seat = text("agent/ana");
        let read = Read::new(MadeAs::Seat(seat.clone()), Thing::News(seat));
        let Seen::News(news) = ana.read(&dev(), &read).unwrap() else {
            panic!("a seat's news was seen as something else");
        };
        news.items
    };

    let cursor = Signal::Cursor(Cursor::new(at.clone(), text("task-4")));
    let task = ana.signal(&dev(), &cursor).unwrap();
    let items = news();
    let mark = items.last().unwrap().mark.clone();
    let shown = ana
        .signal(&dev(), &Signal::News(News::new(at, mark)))
        .unwrap();
    let after = news();

    let line = |signalled: &Signalled| serde_json::to_value(signalled).unwrap();
    assert_eq!(
        line(&task),
        json!({"cursor": {"kept": "0", "task": "task-4"}})
    );
    let facts: Vec<(Value, &str)> = (items.iter())
        .map(|item| {
            (
                serde_json::to_value(&item.word).unwrap(),
                item.fact.as_str(),
            )
        })
        .collect();
    assert_eq!(
        facts,
        [(json!("joined"), "message-4"), (json!("ending"), "task-3")]
    );
    assert_eq!(line(&shown), json!({"news": {"kept": "2"}}));
    assert_eq!(after, Vec::new());
}
