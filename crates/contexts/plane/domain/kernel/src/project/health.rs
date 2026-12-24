// SPDX-License-Identifier: Apache-2.0
//! What the operator of an installation is shown of its space's health (§8.2, §8.3, §8.4, §12,
//! §13): the work that waits longest, the doors that have stopped answering, how long what has
//! fallen due has waited for the courier, and the tasks set aside. The operator is the owner of
//! the installation (§12), so [`HealthProject`] shows this to the space's owner alone, by the
//! check [`OwnerProject`](crate::project::owner::OwnerProject) makes, and to any other reader
//! nothing.
//!
//! It is shown at the grade of the envelope. A task is shown as a read of it as the owner shows it
//! (`task_seen`), and nothing else is read off it: so the operator's read of its health and its
//! read of the task cannot disagree. A door is shown only while its registration lives, by the
//! registration and the seat it covers, as its envelope names them, never its URL, a hand or what
//! a hand carried:
//! the plane's own `change status` to `unreached` is an entry of the ledger (§1.1; §8.4, rule 8),
//! the audit seam receives entries with their content left out (§12), and an implementation
//! answers the reads of §13, `{door}`'s `state` among them, as the operator reads.
//!
//! It is read as of one revision, and says none (§1.1: outside the plane a revision is never
//! shown). Its two lists are ordered, and cut at the length the read asks for, with a count of
//! what was cut: the tasks set aside by when each was opened, oldest first, then by id; the doors
//! by their registrations' ids as text, the live ones alone counted. What has fallen due is read
//! off the one read of every open task, by each one's own due time. How long something waited,
//! and whether that is too long, is not its to judge: it shows the times, and its reader compares
//! them.

use alloc::vec::Vec;

use crate::project::owner::{owns, reads_owner};
use crate::project::{Seen, task_seen};
use crate::saying::{task, turn};
use crate::seats::door;
use crate::shape::ask::{Decider, Round, Stop, Written, kind};
use crate::shape::ledger::{Fact, Id, Space, Time};
use crate::shape::parties::Credential;
use crate::shape::rules::Scope;
use crate::shape::seats::{Hold, Live, Seat};
use crate::shape::task::{Position, Task};

/// The end of time a read of what falls due reads to, the last time a store keeps (`2^63 - 1`):
/// such a read finds every fact that falls due at all, which is every open task (§8.2).
pub const EVER: Time = Time(9_223_372_036_854_775_807);

/// A read of a space's health, by the operator: who reads, by its credential, the space, and how
/// many of each list to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthRead {
    /// The credential it reads with.
    pub credential: Credential,
    /// The space whose health it reads.
    pub space: Space,
    /// The most items of each list it shows.
    pub shown: usize,
}

/// The first items of a list, in its order, and how many more it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed<T> {
    /// The items shown, at most as many as the read asks for.
    pub shown: Vec<T>,
    /// How many the list holds past those.
    pub more: usize,
}

impl<T> Listed<T> {
    /// Returns the first `shown` of `all`, and how many more there are.
    fn cut(mut all: Vec<T>, shown: usize) -> Self {
        let more = all.len().saturating_sub(shown);
        all.truncate(shown);
        Self { shown: all, more }
    }
}

/// What the operator is shown of a space's health, at the time it is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    /// The open task that has waited longest at its seat, unattended and neither gated nor set
    /// aside, as a read of it as the owner shows it; none where no task waits.
    pub waiting: Option<Seen>,
    /// Each live registration's door that reads `unreached` (§8.4, rule 8), by its registration,
    /// ordered by the registrations' ids as text, with the seat whose head was told so (§4.6),
    /// where its region names one. A registration that has ended is no longer attended, and its
    /// door is not shown.
    pub unreached: Listed<(Id, Option<Seat>)>,
    /// The earliest time the oldest task or door fell due at, among those that have fallen due by
    /// the time of the read and wait for the courier; none where nothing has (§8.2).
    pub oldest_due: Option<Time>,
    /// Each task set aside (§4.5), as a read of it as the owner shows it.
    pub set_aside: Listed<Seen>,
}

/// A read writes nothing: what it sees is as it is.
impl Written for Health {
    fn noted(self) -> Result<Self, crate::shape::ask::Fault> {
        Ok(self)
    }
}

/// The decider of the operator's read of a space's health (§8.3, §12, §13).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HealthProject;

impl Decider for HealthProject {
    type Happened = HealthRead;
    type Output = Health;

    /// Names the owner's check first, and what the space holds only once the reader is known to
    /// be its owner: a reader that is not reads nothing of it.
    fn reads(read: &HealthRead, _: Time, round: &mut Round<'_>) {
        reads_owner(&read.credential, &read.space, round);
        if owns(&read.credential, &read.space, round).is_ok() {
            round.read::<kind::Due>(EVER);
            round.read::<kind::Doors>(());
        }
    }

    fn checks(read: &HealthRead, now: Time, round: &mut Round<'_>) -> Result<Health, Stop> {
        owns(&read.credential, &read.space, round)?;
        let scope = Scope::Space(read.space.clone());
        let open = tasks(round.need::<kind::Due>(EVER)?, &scope);
        let doors = round.need::<kind::Doors>(())?;
        let waits =
            |found: &&Task| task::position(found) == Position::Waiting && task::unattended(found);
        let waiting = open
            .iter()
            .copied()
            .filter(waits)
            .min_by_key(|found| opened(found));
        let aside = Listed::cut(
            ordered(
                open.iter()
                    .copied()
                    .filter(|found| task::position(found) == Position::SetAside),
            ),
            read.shown,
        );
        let unreached: Vec<&Id> = (doors.iter())
            .filter(|(_, hands)| hands.unreached)
            .map(|(registration, _)| registration)
            .collect();
        for shown in waiting.iter().chain(aside.shown.iter()) {
            if let Some(turns) = round.read::<kind::Shown>(task::id(shown).clone()) {
                for each in turns {
                    round.read::<kind::Hold>(turn::key(each).0);
                }
            }
        }
        for registration in &unreached {
            round.read::<kind::Hold>((*registration).clone());
        }
        let mut live = Vec::with_capacity(unreached.len());
        for registration in unreached {
            if let Some(registered) = attended(registration, round)? {
                live.push((registration.clone(), door::told(&registered.region)));
            }
        }
        live.sort_by(|one, other| one.0.cmp(&other.0));
        let oldest_due = (open.iter())
            .filter_map(|found| crate::ledger::keys::due(found))
            .chain(doors.iter().filter_map(|(_, hands)| door::due(hands)))
            .filter(|at| *at <= now)
            .min();
        Ok(Health {
            waiting: waiting
                .map(|found| task_seen(found, now, round))
                .transpose()?,
            unreached: Listed::cut(live, read.shown),
            oldest_due,
            set_aside: Listed {
                shown: (aside.shown.iter())
                    .map(|found| task_seen(found, now, round))
                    .collect::<Result<_, _>>()?,
                more: aside.more,
            },
        })
    }
}

/// The tasks of `scope` among `facts`.
fn tasks<'f>(facts: &'f [Fact], scope: &Scope) -> Vec<&'f Task> {
    (facts.iter().filter_map(task::of))
        .filter(|found| task::envelope(found).scope == *scope)
        .collect()
}

/// When `found` was opened, then its id: the order the operator is shown tasks in.
fn opened(found: &Task) -> (Time, Id) {
    (
        task::envelope(found).lifetime.started,
        task::id(found).clone(),
    )
}

/// `found`, in the order [`opened`] gives.
fn ordered<'t>(found: impl Iterator<Item = &'t Task>) -> Vec<&'t Task> {
    let mut found: Vec<&Task> = found.collect();
    found.sort_by_key(|each| opened(each));
    found
}

/// Returns the registration `registration` where it lives; none where it has ended, so that no
/// one attends its door.
///
/// # Errors
///
/// [`Stop::Ask`] where its hold is not known; the fault of a registration that names no hold.
fn attended<'a>(registration: &Id, round: &mut Round<'a>) -> Result<Option<&'a Live>, Stop> {
    match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) => Ok(Some(live)),
        Some(Hold::Ended(_)) => Ok(None),
        None => Err(Stop::Fault(crate::shape::ask::Fault(NO_HOLD))),
    }
}

/// The fault of a door whose registration names no hold.
const NO_HOLD: &str = "a door whose registration names no hold";
