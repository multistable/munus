// SPDX-License-Identifier: Apache-2.0
//! The seam's listeners, each with its own last look, polled once each with no runtime: on the
//! held clock a listener waits for a nudge alone, so a poll says whether it has one. On the
//! system's clock a listener also waits for its time, on a runtime's timer, in the system's time.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Waker};
use std::time::Duration;

use cli::serve::Clock;
use kernel::shape::ledger::{Name, Space, Time};
use machine::follow::Nudge;

use super::super::clock::seconds;
use super::Seam;

/// Returns the space named `name`.
fn space(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Returns whether `future` is ready at its first poll.
fn ready(future: impl Future<Output = ()>) -> bool {
    let mut future = pin!(future);
    future
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
}

/// Returns whether the follower of `dev`, what tells the log of its acts and the courier's loop
/// each return at once, in that order.
fn looked(seam: &Seam) -> (bool, bool, bool) {
    (
        ready(seam.nudged(&space("dev"), Time(0))),
        ready(seam.landed(&space("dev"), Time(0))),
        ready(seam.nudged_any(Time(0))),
    )
}

/// A nudge of a space reaches its follower, what tells the log of its acts and the courier's loop,
/// each once, and none takes another's.
///
/// Scenario: the seam of the space `dev` on the held clock. Each listener looks once before any
/// nudge; the machine nudges `dev`, and each looks twice, the follower first; it nudges `dev`
/// again, and each looks once, the loop first.
///
/// Expected behavior:
/// - before the nudge none returns;
/// - after it each returns at its first look and not at its second;
/// - after the second nudge each returns at once, whichever looks first.
#[test]
fn a_nudge_reaches_the_space_s_follower_and_the_courier_s_loop_each_once() {
    let seam = Seam::new(&[space("dev")], Clock::Held);

    let before = looked(&seam);
    seam.nudge(&space("dev"));
    let first = looked(&seam);
    let second = looked(&seam);
    seam.nudge(&space("dev"));
    let any_first = ready(seam.nudged_any(Time(0)));
    let landed_next = ready(seam.landed(&space("dev"), Time(0)));
    let follower_after = ready(seam.nudged(&space("dev"), Time(0)));

    assert_eq!(before, (false, false, false));
    assert_eq!((first, second), ((true, true, true), (false, false, false)));
    assert_eq!((any_first, landed_next, follower_after), (true, true, true));
}

/// A move of the held clock nudges every listener, and a nudge of a space not served reaches the
/// courier's loop alone.
///
/// Scenario: the seam of `dev` on the held clock. The clock moves, and each listener looks; then
/// the machine nudges the space `eng`, which the seam does not serve, and each looks.
///
/// Expected behavior:
/// - after the move each returns;
/// - after the nudge of `eng` the loop returns and neither listener of `dev` does.
#[test]
fn a_move_of_the_clock_nudges_every_listener_and_another_space_the_loop_alone() {
    let seam = Seam::new(&[space("dev")], Clock::Held);

    seam.nudge_every();
    let moved = looked(&seam);
    seam.nudge(&space("eng"));
    let other = looked(&seam);

    assert_eq!(moved, (true, true, true));
    assert_eq!(other, (false, false, true));
}

/// On the system's clock, a listener that no nudge reaches returns once the system's time
/// reaches the second it waits for, never later, and a nudge ends a wait whose second is far.
///
/// Scenario: the seam of `dev` on the system's clock, on a runtime of one thread with its timer.
/// The follower of `dev` and the courier's loop each wait for the second after the system's
/// current one, with no nudge, each for at most three seconds; then the courier's loop waits for
/// a second an hour away, `dev` nudged first.
///
/// Expected behavior:
/// - each of the two first waits returns within the three seconds, at that second or after it;
/// - the third returns at once.
#[test]
fn on_the_system_s_clock_a_listener_returns_at_its_second() {
    let seam = Seam::new(&[space("dev")], Clock::System);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let within = Duration::from_secs(3);

    let waited = runtime.block_on(async {
        let by = Time(seconds() + 1);
        let follower = tokio::time::timeout(within, seam.nudged(&space("dev"), by)).await;
        let at_follower = seconds();
        let by_any = Time(seconds() + 1);
        let any = tokio::time::timeout(within, seam.nudged_any(by_any)).await;
        (
            follower.is_ok(),
            at_follower >= by.0,
            any.is_ok(),
            seconds() >= by_any.0,
        )
    });
    seam.nudge(&space("dev"));
    let far = ready(seam.nudged_any(Time(seconds() + 3_600)));

    assert_eq!(waited, (true, true, true, true));
    assert!(far);
}
