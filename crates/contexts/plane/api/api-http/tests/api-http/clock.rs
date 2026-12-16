// SPDX-License-Identifier: Apache-2.0
//! The held clock's route: no route without a held clock; a move answered once the courier's loop
//! has reported a pass at the time moved to, never on a report of an earlier one; a move to the
//! time held, or behind it, moving nothing; the token asked, but no principal; a move past the year
//! 9999 refused before it moves; and a move no pass answers within its bound answered `unavailable`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

use munus_api_http::{Clock, HeldClock};
use wire::{Open, Reason};

use crate::routes::{a_seat, answering};
use crate::served::{Answer, QUICK, Served, eventually};

/// How long a test watches a move for an answer that must not come yet.
const QUIET: Duration = Duration::from_millis(300);

/// A clock held at `at`, and how many times it has nudged.
fn held_at(at: u64) -> (Arc<HeldClock>, Arc<AtomicUsize>) {
    let nudges = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&nudges);
    let clock = HeldClock::new(at, move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    (Arc::new(clock), nudges)
}

/// A server over a machine that answers every read, on `clock`.
fn served_on(clock: &Arc<HeldClock>) -> Served {
    Served::clocked(answering(a_seat()), QUICK, Clock::Held(Arc::clone(clock)))
}

/// The move of the clock to `to`, as the wire carries it.
fn to(to: u64) -> String {
    format!(r#"{{"to":"{to}"}}"#)
}

/// Where the server holds no clock, `/v1/clock` is no route, whatever its method, and lacking the
/// token is answered as for any route.
///
/// Scenario: a server on the system's clock. Ana posts a move to 160 to `/v1/clock`, and `GET`s
/// it, each with the token; then posts the move without it.
///
/// Expected behavior:
/// - the two with the token are answered 404 `unknown_route`, naming `/v1/clock`;
/// - the one without is answered 401 `unauthenticated`.
#[test]
fn without_a_held_clock_the_clock_s_route_is_no_route() {
    let served = Served::start(answering(a_seat()), QUICK);

    let posted = served.call("POST", "/v1/clock", &to(160)).send();
    let got = served.call("GET", "/v1/clock", "").send();
    let bare = (served.call("POST", "/v1/clock", &to(160)))
        .without("authorization")
        .send();

    for answer in [&posted, &got] {
        let problem = answer.problem();
        assert_eq!(
            (answer.status, problem.refusal().reason()),
            (404, &Open::Known(Reason::UnknownRoute))
        );
        assert_eq!(problem.refusal().details()["path"], "/v1/clock");
    }
    assert_eq!(bare.status, 401);
}

/// A move is answered once the courier's loop has reported a pass at the time moved to, and never
/// on a report of an earlier pass.
///
/// Scenario: a clock held at 100, the loop having reported a pass at 100. Ana moves it to 160; the
/// loop then reports a pass at 100, made before the move, and one at 159; then one at 160.
///
/// Expected behavior:
/// - the clock holds 160 at once, and has nudged once;
/// - no answer comes on the reports at 100 or 159;
/// - on the report at 160 the move is answered 200, `{"now":"160","held":"0"}`.
#[test]
fn a_move_is_answered_once_a_pass_at_its_time_is_reported_never_on_an_earlier_one() {
    let (clock, nudges) = held_at(100);
    clock.reported(100);
    let served = served_on(&clock);
    let call = served.call("POST", "/v1/clock", &to(160));
    let (tell, told) = channel::<Answer>();
    let moving = std::thread::spawn(move || tell.send(call.send()));

    let moved = eventually(|| clock.now() == 160 && nudges.load(Ordering::SeqCst) == 1);
    clock.reported(100);
    let after_earlier = told.recv_timeout(QUIET).ok();
    clock.reported(159);
    let after_159 = told.recv_timeout(QUIET).ok();
    clock.reported(160);
    let answer = told.recv_timeout(Duration::from_secs(3)).unwrap();

    assert!(
        moved,
        "the clock holds {} and nudged {nudges:?}",
        clock.now()
    );
    assert_eq!((after_earlier, after_159), (None, None));
    assert_eq!(
        (answer.status, answer.body.as_str()),
        (200, r#"{"now":"160","held":"0"}"#)
    );
    assert!(moving.join().unwrap().is_ok());
}

/// A move to the time the clock holds, or behind it, moves nothing and is answered that time, at
/// once where a pass at it was reported, so that a move sent again is answered as the first.
///
/// Scenario: a clock held at 100, the loop having reported a pass at 100. Ana moves it to 100, then
/// to 40.
///
/// Expected behavior:
/// - each is answered 200, `{"now":"100","held":"0"}`;
/// - the clock still holds 100, and has never nudged.
#[test]
fn a_move_to_the_time_held_or_behind_it_moves_nothing_and_is_answered_that_time() {
    let (clock, nudges) = held_at(100);
    clock.reported(100);
    let served = served_on(&clock);

    let answers = [100, 40].map(|at| served.call("POST", "/v1/clock", &to(at)).send());

    for answer in &answers {
        assert_eq!(
            (answer.status, answer.body.as_str()),
            (200, r#"{"now":"100","held":"0"}"#),
            "{answer:?}"
        );
    }
    assert_eq!((clock.now(), nudges.load(Ordering::SeqCst)), (100, 0));
}

/// The clock's route asks the token and no principal, takes `POST` alone, and refuses a move that
/// is not the shape.
///
/// Scenario: a clock held at 100, the loop having reported a pass at 300. Ana moves it to 200
/// without `munus-principal`; then without the token; `GET`s the route; and posts a move whose time
/// is a JSON number.
///
/// Expected behavior:
/// - the first is answered 200, `{"now":"200","held":"0"}`;
/// - the second 401, the third 405 with `Allow: POST`, the fourth 400 `malformed`;
/// - the machine is asked nothing.
#[test]
fn the_clock_s_route_asks_the_token_and_no_principal() {
    let (clock, _nudges) = held_at(100);
    clock.reported(300);
    let served = served_on(&clock);
    let call = served.call("POST", "/v1/clock", &to(200));

    let unstated = call.clone().without("munus-principal").send();
    let bare = call.without("authorization").send();
    let got = served.call("GET", "/v1/clock", "").send();
    let number = served.call("POST", "/v1/clock", r#"{"to":200}"#).send();

    assert_eq!(
        (unstated.status, unstated.body.as_str()),
        (200, r#"{"now":"200","held":"0"}"#)
    );
    assert_eq!((bare.status, got.status), (401, 405));
    assert_eq!(got.header("allow"), Some("POST"));
    assert_eq!(
        (number.status, number.problem().refusal().reason()),
        (400, &Open::Known(Reason::Malformed))
    );
    assert_eq!(served.machine.asked(), []);
}

/// A move past the last second of the year 9999 is refused before it moves anything, so that no
/// move leaves the clock past what the store holds; a move to that second is taken.
///
/// Scenario: a clock held at 100, the loop having reported a pass at 100. Ana moves it to the
/// second after the year 9999, 253402300800; to 2^63 − 1, the last time the store holds; to 2^63;
/// and to 2^64 − 1. Then she moves it to 253402300799, and the loop reports a pass there.
///
/// Expected behavior:
/// - each of the first four is answered 400 `malformed`, its `said` naming the time and the
///   furthest one;
/// - after them the clock still holds 100, and has never nudged;
/// - the last is answered 200, `{"now":"253402300799","held":"0"}`.
#[test]
fn a_move_past_the_year_9999_is_refused_before_it_moves_anything() {
    let (clock, nudges) = held_at(100);
    clock.reported(100);
    let served = served_on(&clock);

    let past = [253_402_300_800, (1 << 63) - 1, 1 << 63, u64::MAX]
        .map(|at| served.call("POST", "/v1/clock", &to(at)).send());
    let held = (clock.now(), nudges.load(Ordering::SeqCst));
    clock.reported(253_402_300_799);
    let furthest = served
        .call("POST", "/v1/clock", &to(253_402_300_799))
        .send();

    for (answer, at) in past.iter().zip([
        "253402300800",
        "9223372036854775807",
        "9223372036854775808",
        "18446744073709551615",
    ]) {
        let problem = answer.problem();
        assert_eq!(
            (answer.status, problem.refusal().reason()),
            (400, &Open::Known(Reason::Malformed)),
            "{answer:?}"
        );
        assert_eq!(
            problem.refusal().details()["said"],
            format!(
                "`to` is {at}, past 253402300799, the last second of the year 9999, the furthest the held clock moves to"
            )
        );
    }
    assert_eq!(held, (100, 0));
    assert_eq!(
        (furthest.status, furthest.body.as_str()),
        (200, r#"{"now":"253402300799","held":"0"}"#)
    );
}

/// A move that no pass of the courier's loop answers within the bound is answered `unavailable`,
/// and leaves the clock moved, so that the same move sent again, once a pass is reported, is
/// answered.
///
/// Scenario: a clock held at 100, the loop having reported a pass at 100, served within bounds
/// that wait a second for a pass. Ana moves it to 160, and no pass is reported; then
/// the loop reports a pass at 160, and she sends the same move again.
///
/// Expected behavior:
/// - the first is answered 503 `unavailable`, within three seconds;
/// - the clock holds 160 after it;
/// - the second is answered 200, `{"now":"160","held":"0"}`.
#[test]
fn a_move_no_pass_answers_within_the_bound_is_answered_unavailable_and_leaves_the_clock_moved() {
    let (clock, _nudges) = held_at(100);
    clock.reported(100);
    let served = served_on(&clock);
    let call = served.call("POST", "/v1/clock", &to(160));

    let unpassed = call.clone().send();
    let held = clock.now();
    clock.reported(160);
    let again = call.send();

    assert_eq!(
        (unpassed.status, unpassed.problem().refusal().reason()),
        (503, &Open::Known(Reason::Unavailable)),
        "{unpassed:?}"
    );
    assert_eq!(held, 160);
    assert_eq!(
        (again.status, again.body.as_str()),
        (200, r#"{"now":"160","held":"0"}"#)
    );
}
