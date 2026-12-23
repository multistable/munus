// SPDX-License-Identifier: Apache-2.0
//! What the log says of what its space's ledger takes: each act that landed and each task that
//! ended, as `act.landed` and `task.ended`, told from the feed by a loop of its own
//! ([`machine::follow::tell`]), so that no act waits on the log. The loop is started again after a
//! pause when it fails, the failure told as `teller.failed`, and goes on from the last line it
//! told. It begins at the head the space had once its start had made it and its charter, and at
//! the server's stop, once every call is answered, it reads on once more, so that the log says
//! what landed last before `server.stopped`. An act the plane refuses is told by the machine as
//! it answers it, as `act.refused` ([`refusals`]): it is no entry of the ledger, so no feed holds
//! it.

use std::sync::Arc;
use std::time::Duration;

use cli::serve::{ActLanded, ActRefused, Event, Logs, TaskEnded};
use kernel::shape::ledger::{Name, Space};
use machine::follow::{self, Through};
use machine::{Failed, Landed, Machine, Refused};
use store::Anchor;
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

use super::loops::{self, Kept, kept};
use super::repeats::Repeats;
use super::seam::Seam;

/// What tells the log of a served space's acts, and how far it has.
pub struct Telling<S, A> {
    /// The machine whose space it is.
    machine: Arc<Machine<S, A>>,
    /// The space's name.
    space: String,
    /// How far the ledger was told.
    through: Arc<Through>,
    /// The log.
    log: Arc<dyn Logs>,
    /// The loop.
    running: JoinHandle<()>,
}

impl<S: Kept, A: Anchor + Send + Sync + 'static> Telling<S, A> {
    /// Starts on `runtime` the loop that tells `log` what lands in `space`, which `machine`
    /// serves, after `through`, at each nudge of `seam`; each failure told to `repeats`.
    pub fn started(
        runtime: &Runtime,
        (machine, through): (&Arc<Machine<S, A>>, Through),
        (space, seam): (&str, &Seam),
        (log, repeats): (Arc<dyn Logs>, &Arc<Repeats>),
    ) -> Self {
        let (machine, through) = (Arc::clone(machine), Arc::new(through));
        let reading = (
            Arc::clone(&machine),
            Arc::clone(&through),
            Arc::clone(&log),
            seam.clone(),
            space.to_owned(),
        );
        let logged = (Arc::clone(repeats), space.to_owned());
        let running = runtime.spawn(kept(
            move || {
                let (machine, through, log, seam, space) = reading.clone();
                async move {
                    let named = Space(Name(space.clone()));
                    let landed = |by| seam.landed(&named, by);
                    let said = |landed| told(&*log, &space, landed);
                    follow::tell(&*machine, landed, &through, said).await
                }
            },
            move |failed| stalled(&logged.0, &logged.1, &failed),
            tokio::time::sleep,
        ));
        Self {
            machine,
            space: space.to_owned(),
            through,
            log,
            running,
        }
    }

    /// Ends the loop, and tells the log what landed since its last line, in at most `within`: a
    /// store that does not answer by then leaves it unsaid, and the ledger holds it. The bound is
    /// Postgres's: the embedded store answers each call at once, so its read runs to its end.
    pub fn ended(self, runtime: &Runtime, within: Duration) {
        self.running.abort();
        let mut last = |landed| told(&*self.log, &self.space, landed);
        runtime.block_on(async {
            let _aborted = self.running.await;
            let reading = self.machine.tell_on(&self.through, &mut last);
            let _read = tokio::time::timeout(within, reading).await;
        });
    }
}

/// Tells `repeats` that the loop that tells the log what lands in `space` failed, as `failed`.
fn stalled(repeats: &Repeats, space: &str, failed: &Failed) {
    loops::told(repeats, space, Event::TellerFailed, failed);
}

/// Returns what tells `log` each act the plane refuses in `space`, as `act.refused`, as the
/// machine answers it: held for the writer, as every line, so that no call waits on the log. A
/// log that cannot be written has no reader left, and the server goes on.
pub fn refusals(log: Arc<dyn Logs>, space: &str) -> impl Fn(Refused) + Send + Sync + 'static {
    let space = space.to_owned();
    move |refused| {
        let _told = log.event(&Event::ActRefused(ActRefused {
            space: space.clone(),
            act: refused.act,
            id: refused.id,
            made_as: refused.made_as,
            reason: refused.reason,
        }));
    }
}

/// Tells `log` of `landed`, in `space`: its act, then each task it ended. A log that cannot be
/// written has no reader left, and the server goes on.
fn told(log: &dyn Logs, space: &str, landed: Landed) {
    let revision = landed.revision;
    let _told = log.event(&Event::ActLanded(ActLanded {
        space: space.to_owned(),
        act: landed.act,
        id: landed.id,
        revision,
        made_as: landed.made_as,
        task: landed.task,
        to: landed.to,
        opened: landed.opened,
    }));
    for ended in landed.ended {
        let _told = log.event(&Event::TaskEnded(TaskEnded {
            space: space.to_owned(),
            task: ended.task,
            ending: ended.ending,
            detail: ended.detail,
            revision,
            seconds: ended.seconds,
        }));
    }
}

#[cfg(test)]
mod tests;
