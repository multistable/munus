// SPDX-License-Identifier: Apache-2.0
//! The operator's read of a space's health (§8.2, §8.3, §8.4, §12), made through the kernel's
//! `HealthProject` as the principal that calls, and answered in the wire's words: the time it was
//! read at, the task that has waited longest, the doors that read `unreached`, when the oldest of
//! what waits for the courier fell due, and the tasks set aside. The kernel decides who sees it and
//! what it shows, the space's owner alone; the machine answers what it asks and spells each task
//! as a read of it as the owner does (`worded`), with its id, so that the two cannot disagree. A
//! principal that is not the owner is shown nothing. The server's release and its log's count are
//! its host's, which the machine never learns.

use kernel::project::health::{HealthProject, HealthRead};
use kernel::project::{self, Seen as Shown};
use kernel::saying::task;
use kernel::shape::ledger::Name;
use kernel::shape::parties::{Credential, Principal};
use store::{Anchor, Beside, Followers, Ledger};
use wire::{HealthAside, HealthCourier, HealthDoor, HealthDoors, Natural, Seen, TaskSeen, Text};

use crate::answer::{spelled, text};
use crate::converse::{AGAIN, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};

/// What the plane shows its operator of a space's health, in the wire's words: all of
/// `wire::Health` but the server's release and its log's count, which its host gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Health {
    /// The time it was read at, in the store's seconds.
    pub at: Natural,
    /// The task that has waited longest, with its id, where one waits.
    pub waiting: Option<TaskSeen>,
    /// The doors that read `unreached`.
    pub doors: HealthDoors,
    /// When the oldest of what waits for the courier fell due.
    pub courier: HealthCourier,
    /// The tasks set aside, each with its id.
    pub set_aside: HealthAside,
}

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Reads the health of the space it serves, made by the principal named `principal`, at the
    /// store's time, through the kernel's `HealthProject`, each list cut at `wire::SHOWN`; none
    /// where the principal is not the space's owner. It writes nothing.
    ///
    /// # Errors
    ///
    /// Not built, where the kernel stops at a check it has not built; a fault, where its answers do
    /// not fit together or a task it shows does not read as one; and the store's error, where a
    /// call fails, its `unavailable` where the head moves under 64 reads in a row.
    pub async fn health(&self, principal: &Text) -> Result<Option<Health>, Failed> {
        self.health_shown(principal, wire::SHOWN).await
    }

    /// Reads the health of the space it serves as [`Machine::health`] does, each list cut at
    /// `shown`, its count of what was cut whole: the one read both the operator's health and its
    /// metrics are made of.
    ///
    /// # Errors
    ///
    /// As [`Machine::health`].
    pub(super) async fn health_shown(
        &self,
        principal: &Text,
        shown: usize,
    ) -> Result<Option<Health>, Failed> {
        let acting = Principal(Name(principal.as_str().to_owned()));
        let read = HealthRead {
            credential: Credential(principal.as_str().to_owned()),
            space: self.setting.space.clone(),
            shown,
        };
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            let shown = match self
                .converse::<HealthProject>(&read, &acting, &UNASSERTED, now)
                .await
            {
                Ok(Conversed::Gave { output, .. }) => output,
                Ok(Conversed::Stopped(Failed::NotBuilt(what))) if project::unseen(&what) => {
                    return Ok(None);
                }
                Ok(Conversed::Stopped(stopped)) => return Err(stopped),
                Err(Halt::Moved) => continue,
                Err(Halt::Failed(failed)) => return Err(failed),
            };
            let mut tasks = Vec::with_capacity(shown.set_aside.shown.len());
            for each in &shown.set_aside.shown {
                tasks.push(self.task_shown(&acting, each).await?);
            }
            let waiting = match &shown.waiting {
                Some(each) => Some(self.task_shown(&acting, each).await?),
                None => None,
            };
            let doors = (shown.unreached.shown.iter())
                .map(|(registration, seat)| {
                    let seat = seat.as_ref().map(|seat| text(&spelled(seat))).transpose()?;
                    Ok(HealthDoor::new(text(&registration.0)?, seat))
                })
                .collect::<Result<_, Failed>>()?;
            return Ok(Some(Health {
                at: Natural::from(now.0),
                waiting,
                doors: HealthDoors::new(doors, count(shown.unreached.more)),
                courier: HealthCourier::new(shown.oldest_due.map(|due| due.0)),
                set_aside: HealthAside::new(tasks, count(shown.set_aside.more)),
            }));
        }
        Err(overtaken())
    }

    /// Returns the task `shown` is, as a read of it as the owner shows it, with its id.
    ///
    /// # Errors
    ///
    /// A fault, where it is no task; and whatever reading its answer fails with.
    async fn task_shown(&self, acting: &Principal, shown: &Shown) -> Result<TaskSeen, Failed> {
        let Shown::Task { task: found, .. } = shown else {
            return Err(Failed::Fault(format!(
                "a space's health shows {shown:?} as a task"
            )));
        };
        match self.worded(acting, shown, None).await? {
            Some(Seen::Task(mut seen)) => {
                seen.id = Some(text(&task::id(found).0)?);
                Ok(seen)
            }
            other => Err(Failed::Fault(format!(
                "a task of a space's health read as {other:?}"
            ))),
        }
    }
}

/// Returns `more` as the count it travels as.
fn count(more: usize) -> u64 {
    u64::try_from(more).unwrap_or(u64::MAX)
}
