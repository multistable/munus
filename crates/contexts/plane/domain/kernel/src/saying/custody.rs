// SPDX-License-Identifier: Apache-2.0
//! Custody (§4.4): a take moves it, a holder's own act at a seat that parties hold takes the task
//! on, and a custodian's `release` or the end of the hold it was taken under gives the task back
//! to its seat; at one of its two lines the plane takes it back and sets it aside, and tells its
//! sender and the scope's owner (§4.5). Each transition takes the position it leaves by value and
//! names every field of it; a custody that ends becomes a [`Former`] of the task's history, with
//! how it changed; [`had`] says what a read gives of each custody a task has had.

pub mod had;

use alloc::vec::Vec;

use crate::saying::task;
use crate::saying::turn::RELEASES;
use crate::seats::read;
use crate::shape::ask::Fault;
use crate::shape::ledger::{Bookmark, Time};
use crate::shape::parties::Party;
use crate::shape::task::{Changed, Custody, Former, History, Taken, Task, Waiting, Working};
use crate::shape::turn::{Item, Served};

/// A take of a task as it lands (§4.4): at an agent's seat it moves custody and lays no duty;
/// at a seat that parties hold it is the holder's own act, and takes the task on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landing {
    /// At an agent's seat: the task is `taken`.
    Moves,
    /// At a seat that parties hold: the task is `working`.
    TakesOn,
}

/// Returns the task that a take under `custody` leaves, recorded at `place` and at `now` (§4.4): one
/// the plane had is `taken`, or `working` where the take takes it on; the time the seat first took
/// it on stays, and the task keeps the take's place, which says what was fetched under it (§4.5).
///
/// # Errors
///
/// A [`Fault`] for a task that is not with the plane: whether it may be taken is admission's.
pub fn took(
    task: Task,
    custody: Custody,
    landing: Landing,
    (place, now): (Bookmark, Time),
) -> Result<Task, Fault> {
    match task {
        Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on,
            aside: _,
            mut history,
        }) => {
            history.hands.taken = Some(place);
            Ok(match landing {
                Landing::Moves => Task::Taken(Taken {
                    id,
                    envelope,
                    message,
                    to,
                    custody,
                    taken_on,
                    history,
                }),
                Landing::TakesOn => Task::Working(Working {
                    id,
                    envelope,
                    message,
                    to,
                    custody,
                    taken_on: taken_on.unwrap_or(now),
                    history,
                }),
            })
        }
        Task::Gated(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => {
            Err(Fault("a take of a task the plane does not have"))
        }
    }
}

/// Returns the place among the custodies `found` has had of the one it is in, or of its next where
/// no holder has it: how many ended before it. Each that ends is kept in the task's history, so a
/// task given back and taken again is in another; it says which custody a report of the task is
/// under (§4.6).
#[must_use]
pub fn place(found: &Task) -> u64 {
    u64::try_from(task::history(found).formers.len()).unwrap_or(u64::MAX)
}

/// Returns a task its custodian has taken on at `now`, by a report on it (§4.4): from then
/// attention no longer completes it. One already taken on stays as it is.
///
/// # Errors
///
/// A [`Fault`] for a task that no holder has in hand.
pub fn taken_on(task: Task, now: Time) -> Result<Task, Fault> {
    match task {
        Task::Taken(Taken {
            id,
            envelope,
            message,
            to,
            custody,
            taken_on,
            history,
        }) => Ok(Task::Working(Working {
            id,
            envelope,
            message,
            to,
            custody,
            taken_on: taken_on.unwrap_or(now),
            history,
        })),
        Task::Working(working) => Ok(Task::Working(working)),
        Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => {
            Err(Fault("a task taken on that no holder has"))
        }
    }
}

/// Returns a task that was set aside offered again by a redrive at `now` (§4.5): with the plane,
/// no longer set aside, its redrives counted and its releases started again, and handed again at
/// once where a door has handed it (`again`); none for a task that is not set aside.
#[must_use]
pub fn redriven(task: Task, now: Time) -> Option<Task> {
    match task {
        Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on,
            aside: Some(_),
            mut history,
        }) => {
            history.redrives = history.redrives.saturating_add(1);
            history.releases = 0;
            again(&mut history, now);
            Some(Task::Waiting(Waiting {
                id,
                envelope,
                message,
                to,
                taken_on,
                aside: None,
                history,
            }))
        }
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => {
            None
        }
    }
}

/// Returns a task whose custody `changed` at `now`, back with the plane at its seat (§4.4): by
/// its custodian's `release`, which counts once towards the line of releases (§4.5), by the
/// end of the hold it was taken under (§3.3, rule 5), or by the plane's take back of a task taken
/// at a door and never fetched (§8.2, step 9). Whether the seat had taken it on stays; where a door
/// has handed it, it is handed again at once (`again`).
///
/// # Errors
///
/// A [`Fault`] for a task that no holder has in hand.
pub fn back(task: Task, changed: Changed, now: Time) -> Result<Task, Fault> {
    let (id, envelope, message, to, custody, taken_on, mut history) = match task {
        Task::Taken(Taken {
            id,
            envelope,
            message,
            to,
            custody,
            taken_on,
            history,
        }) => (id, envelope, message, to, custody, taken_on, history),
        Task::Working(Working {
            id,
            envelope,
            message,
            to,
            custody,
            taken_on,
            history,
        }) => (id, envelope, message, to, custody, Some(taken_on), history),
        Task::Gated(_) | Task::Waiting(_) | Task::Closed(_) => {
            return Err(Fault("a custody given back of a task that no holder has"));
        }
    };
    if changed == Changed::Released {
        history.releases = history.releases.saturating_add(1);
    }
    history.formers.push(Former {
        custody,
        ended: now,
        changed,
    });
    again(&mut history, now);
    Ok(Task::Waiting(Waiting {
        id,
        envelope,
        message,
        to,
        taken_on,
        aside: None,
        history,
    }))
}

/// Makes a task whose `history` says a door has handed it due to be handed again at `now`, as it
/// comes back to its seat: the courier hands it at the door that serves its seat, where one still
/// does (§8.2, step 10).
fn again(history: &mut History, now: Time) {
    history.hands.taken = None;
    if !history.hands.counts.is_empty() {
        history.hands.next = Some(now);
    }
}

/// Returns each of `tasks`, held under a hold that ended at `at`, back with the plane at its seat,
/// its custody ended as returned (§3.3, rule 5; §4.4): what was owed stays at the thing.
///
/// # Errors
///
/// A [`Fault`] for a task that no holder has in hand.
pub fn returned(tasks: &[Task], at: Time) -> Result<Vec<Task>, Fault> {
    tasks
        .iter()
        .map(|task| back(task.clone(), Changed::Returned, at))
        .collect()
}

/// Returns a task the plane takes back at one of its two lines at `now`, set aside: with the
/// plane, not handed again by itself, its custody, where it had one, ended as taken back (§4.5).
///
/// # Errors
///
/// A [`Fault`] for a task that has ended or waits at a cap: no line sets either aside.
pub fn aside(task: Task, now: Time) -> Result<Task, Fault> {
    let waiting = match task {
        Task::Taken(_) | Task::Working(_) => back(task, Changed::TakenBack, now)?,
        Task::Waiting(waiting) => Task::Waiting(waiting),
        Task::Gated(_) | Task::Closed(_) => {
            return Err(Fault("a task set aside that has ended or waits at a cap"));
        }
    };
    match waiting {
        Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on,
            aside: _,
            history,
        }) => Ok(Task::Waiting(Waiting {
            id,
            envelope,
            message,
            to,
            taken_on,
            aside: Some(now),
            history,
        })),
        Task::Gated(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => {
            Err(Fault("a task given back that is not with the plane"))
        }
    }
}

/// Returns whom setting `found` aside tells, by what it serves to their heads (§4.5, §4.6): its
/// `aside`, to its sender, then to its scope's `owner` seat; none to a sender that is no seat. None
/// where its scope has no `owner` seat the kernel names.
#[must_use]
pub fn told(found: &Task) -> Option<Vec<Served>> {
    let envelope = task::envelope(found);
    let owner = read::owner(&envelope.scope)?;
    let sender = match task::sender(envelope) {
        Some(Party::Seat(seat)) => Some(seat.clone()),
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => None,
    };
    let served = sender.into_iter().chain([owner]).map(|seat| Served {
        seat,
        word: Item::Aside,
        fact: task::id(found).clone(),
    });
    Some(served.collect())
}

/// What a custodian's `release` of a task leaves (§4.4, §4.5): the task back with the plane at its
/// seat, and whether its line of releases set it aside in the same step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Released {
    /// The task, back with the plane, or set aside.
    pub task: Task,
    /// Whether this release met the line of releases, and set the task aside.
    pub aside: bool,
}

/// Returns what a custodian's `release` of `task` leaves at `now` (§4.5): it counts once towards
/// the line of releases, [`RELEASES`] by default, and the release that meets the line sets the task
/// aside in the step that records it.
///
/// # Errors
///
/// A [`Fault`] for a task that no holder has in hand.
pub fn released(task: Task, now: Time) -> Result<Released, Fault> {
    let back = back(task, Changed::Released, now)?;
    let met = crate::saying::task::history(&back).releases >= RELEASES;
    if !met {
        return Ok(Released {
            task: back,
            aside: false,
        });
    }
    Ok(Released {
        task: aside(back, now)?,
        aside: true,
    })
}
