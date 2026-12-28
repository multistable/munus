// SPDX-License-Identifier: Apache-2.0
//! Waits and the held clock over the machine as a host runs it, through the client where it can
//! send them and byte for byte where it cannot: a wait answered once its task ends, run out once
//! the clock passes its seconds, answered at once at 0, refused past 300, and a hidden thing waited
//! on answered as a missing one, a task until it changes and a seat among them; many waits beside acts; and the clock answered after the
//! courier's loop has passed at its time, moved again to it, and moved back.

use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use client::{Class, Withheld};
use wire::{MadeAs, Read, Text, Thing, Waited};

use super::live::{Live, START};
use super::served::{act, dev};

/// Ana's send to `agent/bo`, which opens `task-1`, due at `deadline` where one is given.
fn send(id: &str, deadline: Option<u64>) -> String {
    let due = deadline.map_or_else(String::new, |at| format!(r#",["deadline","{at}"]"#));
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"{due}],"content":"status?"}}"#
    )
}

/// A read of `task` made as `agent/<who>`.
fn task(who: &str, task: &str) -> Read {
    Read::new(
        MadeAs::Seat(Text::new(&format!("agent/{who}")).unwrap()),
        Thing::Task(Text::new(task).unwrap()),
    )
}

/// The answer `raw` holds: its status and its body.
fn answered(raw: &[u8]) -> (u16, String) {
    let answer = String::from_utf8_lossy(raw);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    (
        head.split(' ').nth(1).unwrap().parse().unwrap(),
        body.to_owned(),
    )
}

/// The move of the held clock to `to`, as the wire carries it.
fn to(to: u64) -> String {
    format!(r#"{{"to":"{to}"}}"#)
}

/// A wait through the client is answered once its task ends, and many waits held beside acts hold
/// none of them out.
///
/// Scenario: a space served over HTTP on a held clock, where ana sent bo `status?`, opening
/// `task-1`. Eight clients of ana's each wait on `task-1` for a minute; meanwhile bo, through his
/// client, takes `task-1` and answers it.
///
/// Expected behavior:
/// - bo's take and answer are each answered their receipt while the waits stand;
/// - each of the eight waits is answered `ended`, `task-1` closed, completed by an answer, the
///   message that it names.
#[test]
fn a_wait_is_answered_once_its_task_ends_and_waits_hold_no_act_out() {
    let live = Arc::new(Live::new("held-answered", &["ana", "bo"]));
    live.client("ana")
        .act(&dev(), &act(&send("a1", None)))
        .unwrap();
    let (tell, told) = channel();
    let waiting: Vec<_> = (0..8)
        .map(|_| {
            let (live, tell) = (Arc::clone(&live), tell.clone());
            std::thread::spawn(move || {
                let waited = live.client("ana").wait(&dev(), &task("ana", "task-1"), 60);
                tell.send(waited).unwrap();
            })
        })
        .collect();

    let bo = live.client("bo");
    let take =
        r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    let answer = r#"{"id":"b3","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"ready"}"#;
    let taken = bo.act(&dev(), &act(take));
    let answered_by_bo = bo.act(&dev(), &act(answer));
    let waits: Vec<Waited> = (0..8)
        .map(|_| told.recv_timeout(Duration::from_secs(5)).unwrap().unwrap())
        .collect();
    for thread in waiting {
        thread.join().unwrap();
    }

    assert!(
        taken.is_ok() && answered_by_bo.is_ok(),
        "{taken:?} {answered_by_bo:?}"
    );
    let ended = r#"{"waited":"ended","seen":[{"task":{"position":"closed","ending":"completed","detail":"answer","unattended":false,"message":"message-1","joined_messages":["message-2"],"answer":"message-2","from":"agent/ana","to":"agent/bo","opened_at":"100","ended_at":"100","deadline":"1209700","custodies":[{"seat":"agent/bo","taken_at":"100","ended":"ended","ended_at":"100"}]}}]}"#;
    for waited in &waits {
        assert_eq!(serde_json::to_string(waited).unwrap(), ended);
    }
}

/// A wait runs out once the held clock passes its seconds, and is answered `not_ended`.
///
/// Scenario: a space served over HTTP on a held clock at 100, where ana sent bo `status?`. Ana's
/// client waits five seconds on `task-1`; until it is answered, the clock is moved five seconds on,
/// through its route, every tenth of a second.
///
/// Expected behavior:
/// - the wait is answered `not_ended`, `task-1` waiting and unattended.
#[test]
fn a_wait_runs_out_once_the_held_clock_passes_its_seconds() {
    let live = Arc::new(Live::new("held-runs-out", &["ana", "bo"]));
    live.client("ana")
        .act(&dev(), &act(&send("a1", None)))
        .unwrap();
    let (tell, told) = channel();
    let waiting = {
        let live = Arc::clone(&live);
        std::thread::spawn(move || {
            tell.send(live.client("ana").wait(&dev(), &task("ana", "task-1"), 5))
                .unwrap();
        })
    };

    let mut waited = None;
    for _ in 0..30 {
        match told.recv_timeout(Duration::from_millis(100)) {
            Ok(answer) => {
                waited = Some(answer);
                break;
            }
            Err(RecvTimeoutError::Timeout) => {
                let next = live.clock.now() + 5;
                live.sent(&live.post("owner", "/v1/clock", &to(next)));
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    waiting.join().unwrap();

    let waited = waited.unwrap().unwrap();
    assert_eq!(
        serde_json::to_string(&waited).unwrap(),
        r#"{"waited":"not_ended","seen":[{"task":{"position":"waiting","unattended":true,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"100","deadline":"1209700"}}]}"#
    );
}

/// A wait of 0 seconds is answered at once, `not_ended`; one past 300 is withheld by the client,
/// and refused `malformed` by the server.
///
/// Scenario: a space served over HTTP on a held clock, where ana sent bo `status?`. Ana's client
/// waits 0 seconds on `task-1`, then 301; and ana sends the wait of 301 seconds byte for byte.
///
/// Expected behavior:
/// - the wait of 0 is answered `not_ended`, the clock never moved;
/// - the client withholds the wait of 301 as too long;
/// - the server answers the one sent byte for byte 400.
#[test]
fn a_wait_of_0_is_answered_at_once_and_one_past_300_is_refused() {
    let live = Live::new("held-zero", &["ana", "bo"]);
    let ana = live.client("ana");
    ana.act(&dev(), &act(&send("a1", None))).unwrap();
    let read = serde_json::to_string(&task("ana", "task-1")).unwrap();

    let at_once = ana.wait(&dev(), &task("ana", "task-1"), 0);
    let too_long = ana.wait(&dev(), &task("ana", "task-1"), 301);
    let refused = live.sent(&live.post("ana", "/v1/spaces/dev/waits?seconds=301", &read));

    assert!(matches!(at_once, Ok(Waited::NotEnded(_))), "{at_once:?}");
    assert_eq!(live.clock.now(), START);
    let failure = too_long.unwrap_err();
    assert_eq!(failure.class(), &Class::Withheld(Withheld::TooLong));
    assert_eq!(answered(&refused).0, 400);
}

/// A wait on what its waiter may not see is answered as one on what does not exist, byte for byte,
/// and at once: a wait for an ending, a wait until a task changes, and a wait on a seat.
///
/// Scenario: a space served over HTTP on a held clock, where ana sent bo `status?` and cy holds
/// `agent/cy`. Cy waits, as `agent/cy`, each byte for byte: a minute on `task-1`, which she may not
/// see, and on `task-9`, which names nothing; a minute until each changes, having seen it waiting
/// with none joined; and a minute on the seats `agent/bo`, which she does not attend,
/// `agent/nobody`, which no one holds, and `nothing/at-all`, of a role never declared.
///
/// Expected behavior:
/// - the two waits for an ending are the same bytes, 200, `{"waited":"nothing","seen":[]}`, and so
///   are the two waits until a change;
/// - the three waits on a seat are the same bytes, 409, `not_holder`.
#[test]
fn a_hidden_thing_waited_on_is_answered_as_a_missing_one_byte_for_byte() {
    let live = Live::new("held-hidden", &["ana", "bo", "cy"]);
    live.client("ana")
        .act(&dev(), &act(&send("a1", None)))
        .unwrap();

    let waited = |query: &str, of: &str| {
        let read = serde_json::to_string(&task("cy", of)).unwrap();
        live.sent(&live.post("cy", &format!("/v1/spaces/dev/waits?{query}"), &read))
    };
    let changed = "until=changed&joined=0&position=waiting&seconds=60";
    let [hidden, missing] = ["task-1", "task-9"].map(|of| waited("seconds=60", of));
    let [hidden_change, missing_change] = ["task-1", "task-9"].map(|of| waited(changed, of));
    let [unattended, unheld, nonsense] = ["agent/bo", "agent/nobody", "nothing/at-all"].map(|of| {
        let read = format!(r#"{{"as":{{"seat":"agent/cy"}},"of":{{"seat":"{of}"}}}}"#);
        live.sent(&live.post("cy", "/v1/spaces/dev/waits?seconds=60", &read))
    });

    let nothing = (200, r#"{"waited":"nothing","seen":[]}"#.to_owned());
    for (one, other) in [(&hidden, &missing), (&hidden_change, &missing_change)] {
        assert_eq!(String::from_utf8_lossy(one), String::from_utf8_lossy(other));
        assert_eq!(answered(one), nothing);
    }
    for other in [&unheld, &nonsense] {
        assert_eq!(
            String::from_utf8_lossy(&unattended),
            String::from_utf8_lossy(other)
        );
    }
    let (status, body) = answered(&unattended);
    assert_eq!(status, 409, "{body}");
    assert!(body.contains(r#""reason":"not_holder""#), "{body}");
}

/// A move of the held clock is answered after the courier's loop has passed at its time; moved
/// again to that time, or back, it moves nothing and is answered that time.
///
/// Scenario: a space served over HTTP on a held clock at 100, where ana sent bo `status?` due at
/// 160. The clock is moved to 160 through its route, and ana's client reads `task-1` once it is
/// answered; then the clock is moved to 160 again, and to 120.
///
/// Expected behavior:
/// - the move is answered 200, `{"now":"160","held":"0"}`, and `task-1` reads already closed, expired: the
///   pass at 160 ended it before the answer;
/// - the two later moves are each answered 200, `{"now":"160","held":"0"}`, and the clock holds 160.
#[test]
fn the_clock_is_answered_after_the_courier_has_passed_at_its_time() {
    let live = Live::new("held-clock", &["ana", "bo"]);
    let ana = live.client("ana");
    ana.act(&dev(), &act(&send("a1", Some(START + 60))))
        .unwrap();

    let moved = answered(&live.sent(&live.post("owner", "/v1/clock", &to(START + 60))));
    let seen = ana.read(&dev(), &task("ana", "task-1")).unwrap();
    let again = answered(&live.sent(&live.post("owner", "/v1/clock", &to(START + 60))));
    let back = answered(&live.sent(&live.post("owner", "/v1/clock", &to(START + 20))));

    let now = (200, r#"{"now":"160","held":"0"}"#.to_owned());
    assert_eq!(moved, now);
    assert_eq!(
        serde_json::to_string(&seen).unwrap(),
        r#"{"task":{"position":"closed","ending":"expired","unattended":false,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"100","ended_at":"160","deadline":"160"}}"#
    );
    assert_eq!((again, back), (now.clone(), now));
    assert_eq!(live.clock.now(), START + 60);
}
