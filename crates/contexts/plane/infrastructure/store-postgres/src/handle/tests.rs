// SPDX-License-Identifier: Apache-2.0
//! What a connection's task decides once its deadline has passed: it cuts the connection only
//! where that deadline, read again under its lock, still stands, and drops the connection before
//! it lets the lock go, so that a call that set its own deadline after the task woke is never cut
//! by the one before it.

use std::future::{Pending, pending};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

use super::kept;

/// How long a dropped probe waits for another thread to set the deadline: long past what an
/// unheld lock takes.
const WAITED: Duration = Duration::from_millis(50);

/// A connection that never ends.
fn connection() -> Pin<Box<Pending<()>>> {
    Box::pin(pending())
}

/// A connection whose drop has another thread set its deadline, as a call's `arm` or `disarm`
/// does, and records whether that thread got through before the drop ended.
struct Probe {
    /// The deadline, as a call sets it.
    deadline: Arc<watch::Sender<Option<Instant>>>,
    /// Whether the other thread set the deadline within [`WAITED`] of the drop.
    through: Arc<AtomicBool>,
}

impl Drop for Probe {
    fn drop(&mut self) {
        let (deadline, (told, heard)) = (Arc::clone(&self.deadline), mpsc::channel());
        drop(thread::spawn(move || {
            deadline.send_replace(None);
            drop(told.send(()));
        }));
        let got = heard.recv_timeout(WAITED).is_ok();
        self.through.store(got, Ordering::SeqCst);
    }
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

/// The task drops a connection it cuts while it still holds the deadline's lock, so that a call
/// that sets its deadline, under the same lock, does so only once the connection is closed: on a
/// runtime of several threads, a call let in between would take a connection about to close.
///
/// Scenario: a deadline a second past; the task decides on a connection whose drop has another
/// thread set the deadline, as a call does, and waits 50 ms for it.
///
/// Expected behavior:
/// - the connection is cut;
/// - the other thread did not set the deadline while the connection was being dropped.
#[test]
fn a_cut_connection_is_dropped_under_the_deadline_s_lock() {
    let past = Instant::now().checked_sub(Duration::from_secs(1));
    let (deadline, read) = watch::channel(past);
    let through = Arc::new(AtomicBool::new(false));
    let probe = Box::pin(Probe {
        deadline: Arc::new(deadline),
        through: Arc::clone(&through),
    });

    let cut = kept(probe, &read).is_none();

    assert_eq!((cut, through.load(Ordering::SeqCst)), (true, false));
}
