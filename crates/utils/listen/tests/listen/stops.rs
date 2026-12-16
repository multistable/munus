// SPDX-License-Identifier: Apache-2.0
//! A listener's stop: at once, and after a drain.

use std::net::TcpStream;
use std::time::{Duration, Instant};

use munus_listen::{Bounds, Phase, Stop};

use crate::scripted::{Listening, QUICK, bytes, read, waited};

/// A stop at once drops what the listener holds, a call in the middle among it, and its run returns.
///
/// Scenario: a listener that holds one call, stopped now.
///
/// Expected behavior:
/// - its run returns, and its phase is then `Closing`, so that whoever waits for it to close, as a
///   task that feeds an answer does, waits no longer;
/// - the held call's connection is closed with no answer;
/// - a connection to its address is then refused.
#[test]
fn a_stop_now_drops_what_it_holds() {
    let mut listening = Listening::start(QUICK);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    listening.stop(Stop::Now);

    assert!(listening.ran());
    assert_eq!(listening.phases.now(), Phase::Closing);
    waited(listening.phases.closed());
    assert_eq!(read(&mut held), "");
    assert!(TcpStream::connect(listening.address).is_err());
}

/// A listener stopped to drain says so at once while it serves on, then accepts no more, and lets a
/// call in flight end.
///
/// Scenario: a listener that holds one call, stopped to drain for half a second; it is asked its
/// phase until it no longer serves, and once it has closed, the held call is let go.
///
/// Expected behavior:
/// - a call made while it drains is answered, its phase `Draining`, and it closes no sooner than
///   the half second it was given;
/// - once closed, its phase is `Closing`, and a connection to its address is refused;
/// - the held call is then answered whole, and the run returns.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "how long the drain served on is what the test holds, and no clock is handed to it"
)]
fn a_drain_serves_on_then_lets_calls_end() {
    let mut listening = Listening::start(QUICK);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    let (given, stopped) = (Duration::from_millis(500), Instant::now());
    listening.stop(Stop::Draining(given));
    let draining = std::iter::repeat_with(|| listening.call("/phase", b""))
        .find(|phase| phase != "200 Serving");
    waited(listening.phases.closed());
    let served_on = stopped.elapsed();
    let closed = listening.phases.now();
    let refused = eventually_refused(&listening);
    listening.let_go();

    assert_eq!(draining.as_deref(), Some("200 Draining"));
    assert!(served_on >= given, "it served on for {served_on:?}");
    assert_eq!(closed, Phase::Closing);
    assert!(refused, "the address was still taking connections");
    assert_eq!(read(&mut held), "200 let go");
    assert!(listening.ran());
}

/// A listener stopped to drain ends serving at once, so that a call held open can end first, and
/// closes after the drain.
///
/// Scenario: a listener that holds one call, stopped to drain for half a second; its end of serving
/// is waited for, then its close, and the held call is let go.
///
/// Expected behavior:
/// - the wait for its end of serving ends while it drains, its phase `Draining`;
/// - it then closes, its phase `Closing`, and the held call is answered whole.
#[test]
fn a_drain_ends_serving_at_once_and_closes_after() {
    let mut listening = Listening::start(QUICK);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    listening.stop(Stop::Draining(Duration::from_millis(500)));
    waited(listening.phases.draining());
    let ended_serving = listening.phases.now();
    waited(listening.phases.closed());
    let closed = listening.phases.now();
    listening.let_go();

    assert_eq!(ended_serving, Phase::Draining);
    assert_eq!(closed, Phase::Closing);
    assert_eq!(read(&mut held), "200 let go");
    assert!(listening.ran());
}

/// A call that does not end within the bound on a drain's time is dropped, so that a stop ends.
///
/// Scenario: a listener whose bound on a drain's time is a tenth of a second, holding a call that is
/// never let go, stopped to drain for no time.
///
/// Expected behavior:
/// - its run returns;
/// - the held call's connection is closed with no answer.
#[test]
fn a_drain_drops_a_call_past_its_time() {
    let bounds = Bounds {
        drain_time: Duration::from_millis(100),
        ..QUICK
    };
    let mut listening = Listening::start(bounds);
    let mut held = listening.opened(&bytes("/held", b""));
    listening.holds();

    listening.stop(Stop::Draining(Duration::ZERO));

    assert!(listening.ran());
    assert_eq!(read(&mut held), "");
}

/// Says whether a connection to the address of `listening` comes to be refused: the listener is
/// dropped just after its phase says that it closes.
fn eventually_refused(listening: &Listening) -> bool {
    (0..1_000).any(|_| {
        std::thread::yield_now();
        TcpStream::connect(listening.address).is_err()
    })
}
