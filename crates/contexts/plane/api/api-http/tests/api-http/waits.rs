// SPDX-License-Identifier: Apache-2.0
//! A wait: answered what the machine answers, for its `seconds`, 0 among them and none where none
//! is given, and until what its `until` says; refused past 300; let go when its caller leaves, or at a stop; and held within the
//! waits' share of the connections, so that an act is still served beside them, and a wait past
//! the share, or during a drain, is refused `busy`.

use std::io::Write as _;
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::time::Duration;

use munus_api_http::Stop;
use wire::{Open, Position, Reason, Refusal, Seen, TaskSeen, Waited};

use crate::routes::{ACT, READ, a_seat, answering};
use crate::scripted::Holds;
use crate::served::{QUICK, Served, eventually, read};

/// A wait on `t1`, as the wire carries it.
const WAIT: &str = r#"{"as":{"seat":"agent/ana"},"of":{"task":"t1"}}"#;

/// What the scripted machine answers a wait: `t1` has ended, closed.
fn ended() -> Waited {
    Waited::Ended(vec![Seen::Task(TaskSeen::new(Position::Closed))])
}

/// A wait is answered what the machine answers, for the seconds it gives: 0 is a length, never
/// none, and a wait that gives none is given none.
///
/// Scenario: a server over a machine that answers a wait at once, `t1` ended. Ana waits on `t1`
/// giving no `seconds`, `seconds=0`, `seconds=60` and `seconds=300`.
///
/// Expected behavior:
/// - each is answered 200, `{"waited":"ended",…}`, as the wire writes the machine's answer;
/// - the machine was asked each, for none, 0, 60 and 300 seconds.
#[test]
fn a_wait_is_answered_what_the_machine_answers_for_its_seconds_0_among_them() {
    let served = Served::start(
        answering(a_seat()).waiting(Ok(ended()), Holds::AtOnce),
        QUICK,
    );
    let route = "/v1/spaces/dev/waits";

    let answers = ["", "?seconds=0", "?seconds=60", "?seconds=300"]
        .map(|query| served.call("POST", &format!("{route}{query}"), WAIT).send());

    let expected = serde_json::to_string(&ended()).unwrap();
    for answer in &answers {
        assert_eq!(
            (answer.status, &answer.body),
            (200, &expected),
            "{answer:?}"
        );
    }
    let lengths: Vec<String> = (served.machine.asked().iter())
        .map(|asked| asked.value.rsplit(" for ").next().unwrap().to_owned())
        .collect();
    assert_eq!(lengths, ["none", "0", "60", "300"]);
}

/// A wait past 300 seconds, or whose `seconds` is no whole number, or that gives another parameter,
/// is refused `malformed`, and the machine is not asked it.
///
/// Scenario: a server over a machine that answers every wait. Ana waits on `t1` with
/// `seconds=301`, `seconds=-1`, `seconds=ten`, `seconds` twice, and `deadline=5`.
///
/// Expected behavior:
/// - each is answered 400 `malformed`, whose `said` names `seconds`;
/// - the machine is asked nothing.
#[test]
fn a_wait_past_300_seconds_or_of_no_length_is_refused_malformed() {
    let served = Served::start(
        answering(a_seat()).waiting(Ok(ended()), Holds::AtOnce),
        QUICK,
    );
    let queries = [
        "seconds=301",
        "seconds=-1",
        "seconds=ten",
        "seconds=5&seconds=6",
        "deadline=5",
    ];

    let answers = queries
        .map(|query| (served.call("POST", &format!("/v1/spaces/dev/waits?{query}"), WAIT)).send());

    for answer in &answers {
        let problem = answer.problem();
        assert_eq!(
            (answer.status, problem.refusal().reason()),
            (400, &Open::Known(Reason::Malformed)),
            "{answer:?}"
        );
        let said = problem.refusal().details()["said"].as_str().unwrap();
        assert!(said.contains("`seconds`"), "{said}");
    }
    assert_eq!(served.machine.asked(), []);
}

/// A wait is held until what its `until` says, the end where it gives none, and one whose `until`
/// is neither `ended` nor `asked` is refused `malformed`.
///
/// Scenario: a server over a machine that answers a wait at once, `t1` asking. Ana waits on `t1`
/// with `until=asked`, `seconds=30&until=asked`, `until=ended`; then with `until=soon` and
/// `until` twice.
///
/// Expected behavior:
/// - the first three are answered 200, `{"waited":"asked",…}`;
/// - the machine was asked them until asked for none, until asked for 30, and for none;
/// - the last two are answered 400 `malformed`, whose `said` names `until`, and not asked.
#[test]
fn a_wait_is_held_until_what_its_until_says_and_refused_for_another() {
    let asked = Waited::Asked(vec![Seen::Task(TaskSeen::new(Position::InputRequired))]);
    let served = Served::start(
        answering(a_seat()).waiting(Ok(asked.clone()), Holds::AtOnce),
        QUICK,
    );
    let call =
        |query: &str| (served.call("POST", &format!("/v1/spaces/dev/waits?{query}"), WAIT)).send();

    let held = ["until=asked", "seconds=30&until=asked", "until=ended"].map(call);
    let refused = ["until=soon", "until=asked&until=ended"].map(call);

    let expected = serde_json::to_string(&asked).unwrap();
    for answer in &held {
        assert_eq!(
            (answer.status, &answer.body),
            (200, &expected),
            "{answer:?}"
        );
    }
    let lengths: Vec<String> = (served.machine.asked().iter())
        .map(|asked| asked.value.rsplit(" for ").next().unwrap().to_owned())
        .collect();
    assert_eq!(lengths, ["none until asked", "30 until asked", "none"]);
    for answer in &refused {
        let problem = answer.problem();
        assert_eq!(
            (answer.status, problem.refusal().reason()),
            (400, &Open::Known(Reason::Malformed)),
            "{answer:?}"
        );
        let said = problem.refusal().details()["said"].as_str().unwrap();
        assert!(said.contains("`until`"), "{said}");
    }
}

/// A caller that leaves lets its wait go: the machine's wait is dropped, unanswered.
///
/// Scenario: a server over a machine that holds every wait until it is told to answer. Ana sends a
/// wait on a connection of her own, the machine holds it, and she closes the connection.
///
/// Expected behavior:
/// - the machine holds one wait, then none, and has let one go unanswered.
#[test]
fn a_caller_that_leaves_lets_its_wait_go() {
    let served = Served::start(answering(a_seat()).waiting(Ok(ended()), Holds::Held), QUICK);
    let waits = &served.machine.waits;
    let mut caller = TcpStream::connect(served.address).unwrap();
    caller
        .write_all(&served.post("waits", WAIT).bytes())
        .unwrap();

    let held = eventually(|| waits.held.load(Ordering::SeqCst) == 1);
    drop(caller);
    let let_go = eventually(|| waits.let_go.load(Ordering::SeqCst) == 1);

    assert!(held, "the wait was never held");
    assert!(let_go, "the wait was kept after its caller left");
    assert_eq!(waits.held.load(Ordering::SeqCst), 0);
}

/// A stop lets every wait go: each is dropped unanswered, and each caller's connection closes with
/// no answer.
///
/// Scenario: a server over a machine that holds every wait. Three callers each send a wait, the
/// machine holds the three, and the server is stopped.
///
/// Expected behavior:
/// - the run returns without a failure;
/// - the machine holds none, and has let the three go unanswered;
/// - each caller's connection is closed with no answer.
#[test]
fn a_stop_lets_every_wait_go() {
    let mut served = Served::start(answering(a_seat()).waiting(Ok(ended()), Holds::Held), QUICK);
    let bytes = served.post("waits", WAIT).bytes();
    let mut callers: Vec<TcpStream> = (0..3)
        .map(|_| {
            let mut caller = TcpStream::connect(served.address).unwrap();
            caller.write_all(&bytes).unwrap();
            caller
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            caller
        })
        .collect();
    let held = eventually(|| served.machine.waits.held.load(Ordering::SeqCst) == 3);

    let ran = served.stop();
    let cut: Vec<_> = callers.iter_mut().map(read).collect();

    assert!(held, "the three waits were never held");
    assert!(ran.is_ok(), "{ran:?}");
    let waits = &served.machine.waits;
    assert_eq!(
        (
            waits.held.load(Ordering::SeqCst),
            waits.let_go.load(Ordering::SeqCst)
        ),
        (0, 3)
    );
    assert!(
        cut.iter()
            .all(|answer| answer.closed && answer.raw.is_empty()),
        "{cut:?}"
    );
}

/// Waits hold at most their share of the connections: past it a wait is refused `busy`, 503, with
/// `Retry-After`, and an act and a read are still served beside the waits held.
///
/// Scenario: a server of eight connections, six of them for waits, over a machine that holds every
/// wait. Six callers each send a wait, the machine holds the six; then ana sends a seventh wait, an
/// act and a read; then the machine answers the waits held.
///
/// Expected behavior:
/// - the seventh wait is answered 503 `busy`, of the code `transient`, with `Retry-After: 1`;
/// - the act and the read are each answered 200 while the six waits are held;
/// - each of the six is then answered 200.
#[test]
fn past_their_share_a_wait_is_refused_busy_and_an_act_is_still_served() {
    let served = Served::start(answering(a_seat()).waiting(Ok(ended()), Holds::Held), QUICK);
    let bytes = served.post("waits", WAIT).bytes();
    let mut waiting: Vec<TcpStream> = (0..6)
        .map(|_| {
            let mut caller = TcpStream::connect(served.address).unwrap();
            caller.write_all(&bytes).unwrap();
            caller
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            caller
        })
        .collect();
    let waits = &served.machine.waits;
    let held = eventually(|| waits.held.load(Ordering::SeqCst) == 6);

    let busy = served.post("waits", WAIT).send();
    let act = served.post("acts", ACT).send();
    let read_of = served.post("reads", READ).send();
    let still_held = waits.held.load(Ordering::SeqCst);
    waits.answer.notify_waiters();
    let answered: Vec<u16> = waiting
        .iter_mut()
        .map(|caller| read(caller).status)
        .collect();

    assert!(held, "the six waits were never held");
    let problem = busy.problem();
    assert_eq!(
        (busy.status, problem.refusal().reason()),
        (503, &Open::Known(Reason::Busy))
    );
    assert_eq!(busy.header("retry-after"), Some("1"));
    assert_eq!((act.status, read_of.status, still_held), (200, 200, 6));
    assert_eq!(answered, [200; 6]);
}

/// A wait on a seat takes `seconds` alone: one that names `until`, whatever its value, is refused
/// `malformed`, saying what a seat's wait takes, before the machine is asked; one that names
/// `seconds` alone is asked.
///
/// Scenario: a server over a machine that answers every wait `nothing`; ana waits on her own seat
/// with `until=asked`, then with `until=ended`, then with `until=changed&joined=0&position=working`,
/// then with `seconds=0` alone.
///
/// Expected behavior:
/// - the first three are answered 400 `malformed`, saying that a wait on a seat takes `seconds`
///   alone, and no `until`;
/// - the third is answered 200, and the machine was asked that wait alone.
#[test]
fn a_wait_on_a_seat_that_names_until_is_refused_malformed() {
    let served = Served::start(
        answering(a_seat()).waiting(Ok(Waited::Nothing), Holds::AtOnce),
        QUICK,
    );
    let seat = r#"{"as":{"seat":"agent/ana"},"of":{"seat":"agent/ana"}}"#;
    let path = |query: &str| format!("/v1/spaces/dev/waits?{query}");

    let asked = served.call("POST", &path("until=asked"), seat).send();
    let ended = served
        .call("POST", &path("until=ended&seconds=5"), seat)
        .send();
    let changed = served
        .call(
            "POST",
            &path("until=changed&joined=0&position=working"),
            seat,
        )
        .send();
    let seconds = served.call("POST", &path("seconds=0"), seat).send();

    for refused in [&asked, &ended, &changed] {
        let problem = refused.problem();
        assert_eq!(
            (refused.status, problem.refusal().reason()),
            (400, &Open::Known(Reason::Malformed))
        );
        let said = problem.refusal().details()["said"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert!(
            said.starts_with("a wait on a seat takes `seconds` alone, and no `until`"),
            "{said}"
        );
    }
    assert_eq!(seconds.status, 200);
    let waits = (served.machine.asked().iter())
        .filter(|asked| asked.call == "waited" || asked.call == "changed_since")
        .count();
    assert_eq!(waits, 1);
}

/// A wait the plane refuses is answered its refusal, 409, as an act it refuses is: a wait on a
/// seat its waiter does not attend, `not_holder`.
///
/// Scenario: a server over a machine that refuses every wait `not_holder`; ana waits on `t1`.
///
/// Expected behavior:
/// - the wait is answered 409 `not_holder`.
#[test]
fn a_wait_the_plane_refuses_is_answered_its_refusal() {
    let served = Served::start(
        answering(a_seat()).refusing_waits(Refusal::not_holder()),
        QUICK,
    );

    let refused = served.post("waits", WAIT).send();

    assert_eq!(
        (refused.status, refused.problem().refusal().reason()),
        (409, &Open::Known(Reason::NotHolder))
    );
}

/// A drain holds no wait that comes during it: the wait is refused `busy`, 503, its `Retry-After`
/// what is left of the drain, before the machine is asked it; a read is still served.
///
/// Scenario: a server over a machine that holds every wait, stopped to drain for a second and a
/// half; once `/readyz` fails, ana sends a wait and a read.
///
/// Expected behavior:
/// - the wait is answered 503 `busy`, with `Retry-After: 2`, what is left of the drain rounded up,
///   and the machine is asked no wait;
/// - the read is answered 200;
/// - the run returns without a failure.
#[test]
fn a_wait_that_comes_during_a_drain_is_refused_busy_until_the_drain_is_over() {
    let mut served = Served::start(answering(a_seat()).waiting(Ok(ended()), Holds::Held), QUICK);

    served.stopping(Stop::Draining(Duration::from_millis(1_500)));
    let draining = eventually(|| served.call("GET", "/readyz", "").send().status == 503);
    let busy = served.post("waits", WAIT).send();
    let read_of = served.post("reads", READ).send();
    let ran = served.ran();

    assert!(draining, "`/readyz` was never answered 503");
    let problem = busy.problem();
    assert_eq!(
        (busy.status, problem.refusal().reason()),
        (503, &Open::Known(Reason::Busy))
    );
    assert_eq!(busy.header("retry-after"), Some("2"));
    let waited = (served.machine.asked().iter()).any(|asked| asked.call == "waited");
    assert!(!waited, "the machine was asked the wait");
    assert_eq!(read_of.status, 200);
    assert!(ran.is_ok(), "{ran:?}");
}

/// A wait until a task changes is asked of the machine with what its caller saw, the messages
/// joined and the position, and its seconds, and answered what the machine answers; one that lacks
/// what it saw is refused `malformed` before the machine is asked.
///
/// Scenario: a server over a machine that answers every wait at once, `t1` ended; ana waits on `t1`
/// `until=changed&joined=2&position=working&seconds=30`, then `until=changed&position=working`.
///
/// Expected behavior:
/// - the first is answered 200, `ended`, and the machine was asked it past 2 joined and `working`,
///   for 30 seconds, and asked no other wait;
/// - the second is answered 400 `malformed`.
#[test]
fn a_wait_until_a_change_is_asked_with_what_its_caller_saw() {
    let served = Served::start(
        answering(a_seat()).waiting(Ok(ended()), Holds::AtOnce),
        QUICK,
    );
    let path = |query: &str| format!("/v1/spaces/dev/waits?{query}");

    let answered = served
        .call(
            "POST",
            &path("until=changed&joined=2&position=working&seconds=30"),
            WAIT,
        )
        .send();
    let lacking = served
        .call("POST", &path("until=changed&position=working"), WAIT)
        .send();

    assert_eq!(answered.status, 200);
    assert!(
        String::from_utf8_lossy(&answered.raw).contains(r#"{"waited":"ended""#),
        "{answered:?}"
    );
    let asked: Vec<(&str, String)> = (served.machine.asked().into_iter())
        .filter(|asked| asked.call == "waited" || asked.call == "changed_since")
        .map(|asked| (asked.call, asked.value))
        .collect();
    assert_eq!(
        asked,
        [(
            "changed_since",
            format!("{WAIT} past 2 joined and \"working\" for 30")
        )]
    );
    assert_eq!(
        (lacking.status, lacking.problem().refusal().reason()),
        (400, &Open::Known(Reason::Malformed))
    );
}

/// A drain holds no wait until a change that comes during it, as it holds no other wait: it is
/// refused `busy`, 503, before the machine is asked it.
///
/// Scenario: a server over a machine that holds every wait, stopped to drain for a second and a
/// half; once `/readyz` fails, ana waits on `t1` `until=changed&joined=0&position=working`.
///
/// Expected behavior:
/// - the wait is answered 503 `busy`, with `Retry-After: 2`, and the machine is asked no wait;
/// - the run returns without a failure.
#[test]
fn a_wait_until_a_change_that_comes_during_a_drain_is_refused_busy() {
    let mut served = Served::start(answering(a_seat()).waiting(Ok(ended()), Holds::Held), QUICK);

    served.stopping(Stop::Draining(Duration::from_millis(1_500)));
    let draining = eventually(|| served.call("GET", "/readyz", "").send().status == 503);
    let busy = served
        .call(
            "POST",
            "/v1/spaces/dev/waits?until=changed&joined=0&position=working",
            WAIT,
        )
        .send();
    let ran = served.ran();

    assert!(draining, "`/readyz` was never answered 503");
    assert_eq!(
        (busy.status, busy.problem().refusal().reason()),
        (503, &Open::Known(Reason::Busy))
    );
    assert_eq!(busy.header("retry-after"), Some("2"));
    let asked = (served.machine.asked().iter())
        .any(|asked| asked.call == "waited" || asked.call == "changed_since");
    assert!(!asked, "the machine was asked the wait");
    assert!(ran.is_ok(), "{ran:?}");
}
