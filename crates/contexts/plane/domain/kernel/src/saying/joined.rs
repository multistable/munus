// SPDX-License-Identifier: Apache-2.0
//! Joining (§4.3): a send about an open task, by one of the task's two parties, its sender and the
//! seat it is addressed to, to the other, opens no task; its message joins the task. Which party a
//! message is by is decided by the seat it is said as, never by its principal, so a principal's
//! other seat is a third party, whose message opens a task of its own.
//!
//! A custodian's joined message that names a time to reply by is a question: the task's own
//! deadline does not run until its sender's next joined message, or that time, and every pause
//! of one task, taken together, stays within the task's own length, from its opening to its
//! deadline as first set (§4.3, §5). A later question replaces the time to reply by, and the
//! pause keeps its start. A time to reply by on any other message stops no clock, as the
//! reference model has it. A question whose time to reply runs out has gone unanswered, and the
//! task's clock runs again from that time (§5).

use crate::saying::task;
use crate::shape::envelope::End;
use crate::shape::ledger::{Id, Revision, Time};
use crate::shape::parties::Party;
use crate::shape::seats::{Live, Seat};
use crate::shape::task::{Reply, Task};

/// Which of a task's two parties a message about it is by, said to the other (§4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Its sender, to the seat it is addressed to.
    Sender,
    /// The seat it is addressed to, by a holder of it, to its sender.
    Addressed,
}

/// Returns the side by which a message about `found`, said as `seat` to `to`, joins it, or none
/// where the message opens a task of its own (§4.3): the task is open, and the message is said as
/// its sender to its address, or, where `hold` is the hold of the address that `seat` holds (its
/// registration of the address, or a binding of it), to its sender.
#[must_use]
pub fn side(found: &Task, seat: &Seat, hold: Option<&Live>, to: &Seat) -> Option<Side> {
    let sender = match task::sender(task::envelope(found)) {
        Some(Party::Seat(sender)) => sender,
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => return None,
    };
    if !task::open(found) {
        None
    } else if seat == sender && to == task::to(found) {
        Some(Side::Sender)
    } else if hold.is_some() && to == sender {
        Some(Side::Addressed)
    } else {
        None
    }
}

/// Returns `found` with the message `id` joined to it (§4.3).
#[must_use]
pub fn joined(mut found: Task, id: Id) -> Task {
    task::parts_mut(&mut found).1.joined.push(id);
    found
}

/// Returns `found` with its clock stopped at `now` by its custodian's question, recorded at the
/// revision `at`, to be replied to by `by` (§4.3): a question while another is open replaces the
/// time to reply by and is the one that stands, and the pause keeps its start; the time to reply by
/// is cut to what the task's own length leaves; and where nothing is left the question stops no
/// clock, and the task is as it was.
#[must_use]
pub fn asked(mut found: Task, by: Time, (at, now): (Revision, Time)) -> Task {
    let pause = &mut task::parts_mut(&mut found).1.pause;
    let left = pause.length.0.saturating_sub(pause.taken.0);
    if left > 0 {
        let since = pause.reply.map_or(now, |open| open.since);
        pause.reply = Some(Reply {
            since,
            by: Time(by.0.min(since.0.saturating_add(left))),
            asked: at,
        });
    }
    found
}

/// Returns `found` with the pause of its open question ended at `now` by its sender's next
/// message about it (§4.3): its deadline moves on by the time its clock stood, and that time
/// counts against the task's own length. A task with no open question is as it was.
#[must_use]
pub fn answered(mut found: Task, now: Time) -> Task {
    let (envelope, history) = task::parts_mut(&mut found);
    if let Some(open) = history.pause.reply.take() {
        let stood = now.0.saturating_sub(open.since.0);
        history.pause.taken = Time(history.pause.taken.0.saturating_add(stood));
        let deadline = envelope.lifetime.ends.iter_mut().find_map(|end| match end {
            End::Deadline(at) => Some(at),
            End::Lease(_) | End::Term(_) | End::Source(_) | End::Condition(_) => None,
        });
        if let Some(at) = deadline {
            *at = Time(at.0.saturating_add(stood));
        }
    }
    found
}

/// Returns `found` with its open question gone unanswered at `by`, its time to reply by (§5): its
/// clock runs again from that time, however late that is seen, and the question is counted among
/// those unanswered. A task with no open question is as it was.
#[must_use]
pub fn unanswered(mut found: Task, by: Time) -> Task {
    let pause = &mut task::parts_mut(&mut found).1.pause;
    if pause.reply.is_some() {
        pause.unanswered = pause.unanswered.saturating_add(1);
    }
    answered(found, by)
}

/// How a task's clock stands at a time (§4.3, §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// It runs: no question is open; or the task has ended, and has no clock left to stop.
    Runs,
    /// A question stops it, and its time to reply by is still to come.
    Stopped,
    /// A question stopped it, and its time to reply by, this one, has come.
    RanOut(Time),
}

/// Returns how the clock of `found` stands at `now` (§4.3, §5): stopped while a question is open
/// and its time to reply by is still to come, run out from that time on, and running otherwise. A
/// task that ended with its question open keeps it as it stood, and nothing falls due of it.
#[must_use]
pub fn clock(found: &Task, now: Time) -> Clock {
    match (task::history(found).pause.reply).filter(|_| task::open(found)) {
        Some(open) if now < open.by => Clock::Stopped,
        Some(open) => Clock::RanOut(open.by),
        None => Clock::Runs,
    }
}
