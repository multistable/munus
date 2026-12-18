// SPDX-License-Identifier: Apache-2.0
//! A connection that is not made within the time to connect: it fails as one not made, never as
//! a late answer, and is tried again only for as long as the caller lets connections fail in a
//! row.

use std::time::Duration;

use munus_client::{Class, Transport};

use crate::given::{act, client, read, space};
use crate::scripted::swallowing;

/// A connection not made within the time to connect fails `Unconnected`, for each call, and ends
/// the call once connections have failed in a row for the time its caller states.
///
/// Scenario: an address on the loopback that answers no attempt to connect; a client that waits
/// 200 ms for a connection, ends a call once connections fail in a row for 300 ms, and is cut 5 s
/// after its first attempt, reads the task `t1`, then sends the act `a1`.
///
/// Expected behavior:
/// - the read fails `Unconnected`, not `Late`, within 2 s: well before its deadline;
/// - the act fails so too, and hands back its retry, as no answer said whether it landed.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test measures how long a real connection that is never made is tried"
)]
fn a_connection_not_made_in_time_fails_unconnected_and_ends_with_the_time_for_failing_ones() {
    let silent = swallowing();
    let client = client(silent.address())
        .connect_within(Duration::from_millis(200))
        .refused_within(Duration::from_millis(300))
        .deadline(Duration::from_secs(5));

    let begun = std::time::Instant::now();
    let failed = client.read(&space(), &read()).unwrap_err();
    let took = begun.elapsed();
    let acted = client.act(&space(), &act()).unwrap_err();

    assert_eq!(failed.class(), &Class::Transport(Transport::Unconnected));
    assert!(took < Duration::from_secs(2), "{took:?}");
    assert_eq!(acted.class(), &Class::Transport(Transport::Unconnected));
    assert!(acted.retry().is_some(), "{acted:?}");
}
