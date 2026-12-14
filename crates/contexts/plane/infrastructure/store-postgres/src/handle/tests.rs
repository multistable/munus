// SPDX-License-Identifier: Apache-2.0
//! What a connection's task decides once its deadline has passed: it cuts the connection only
//! where that deadline, read again under its lock, still stands, so that a call that set its own
//! deadline after the task woke is never cut by the one before it.

use std::future::{Pending, pending};
use std::pin::Pin;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use super::kept;

/// A connection that never ends.
fn connection() -> Pin<Box<Pending<()>>> {
    Box::pin(pending())
}

/// A connection whose deadline passed is cut where that deadline still stands, and kept where a
/// call set its own, or took it off, after the task woke to it.
///
/// Scenario: a deadline a second past, read again as the task decides: still set; then set again
/// a minute ahead, as a call that takes the connection does; then taken off, as a call that lets it
/// go does; and still set once its client was let go, its sender dropped.
///
/// Expected behavior:
/// - the deadline still set cuts the connection, and so does the one left once its client was let
///   go;
/// - the deadline set again, and the one taken off, keep it.
#[test]
fn a_passed_deadline_cuts_only_where_it_still_stands_when_the_task_decides() {
    let past = Instant::now().checked_sub(Duration::from_secs(1));
    let ahead = Instant::now().checked_add(Duration::from_secs(60));
    let (deadline, read) = watch::channel(past);

    let standing = kept(connection(), &read).is_none();
    deadline.send_replace(ahead);
    let set_again = kept(connection(), &read).is_some();
    deadline.send_replace(None);
    let taken_off = kept(connection(), &read).is_some();
    deadline.send_replace(past);
    drop(deadline);
    let let_go = kept(connection(), &read).is_none();

    assert_eq!(
        (standing, set_again, taken_off, let_go),
        (true, true, true, true)
    );
}
