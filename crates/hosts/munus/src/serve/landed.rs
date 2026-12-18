// SPDX-License-Identifier: Apache-2.0
//! What the log says of what its space's ledger takes: each act that landed and each task that
//! ended, as `act.landed` and `task.ended`, told from the feed by a loop of its own
//! ([`machine::follow::tell`]), so that no act waits on the log. The loop is started again after a
//! pause when it fails, the failure told as a follower's, and goes on from the last line it told.
//! It begins at the head the space had once its start had made it and its charter, and at the
//! server's stop, once every call is answered, it reads on once more, so that the log says what
//! landed last before `server.stopped`.

use std::sync::Arc;
use std::time::Duration;

use cli::serve::{ActLanded, Event, Logs, TaskEnded};
use kernel::shape::ledger::{Name, Space};
use machine::follow::{self, Through};
use machine::{Landed, Machine};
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
            Space(Name(space.to_owned())),
        );
        let logged = (Arc::clone(repeats), space.to_owned());
        let running = runtime.spawn(kept(
            move || {
                let (machine, through, log, seam, space) = reading.clone();
                async move {
                    let landed = |by| seam.landed(&space, by);
                    follow::tell(&*machine, landed, &through, |landed| told(&*log, landed)).await
                }
            },
            move |failed| loops::told(&logged.0, &logged.1, Event::FollowerFailed, &failed),
            tokio::time::sleep,
        ));
        Self {
            machine,
            through,
            log,
            running,
        }
    }

    /// Ends the loop, and tells the log what landed since its last line, in at most `within`: a
    /// store that does not answer by then leaves it unsaid, and the ledger holds it.
    pub fn ended(self, runtime: &Runtime, within: Duration) {
        self.running.abort();
        let mut last = |landed| told(&*self.log, landed);
        runtime.block_on(async {
            let _aborted = self.running.await;
            let reading = self.machine.tell_on(&self.through, &mut last);
            let _read = tokio::time::timeout(within, reading).await;
        });
    }
}

/// Tells `log` of `landed`: its act, then each task it ended. A log that cannot be written has no
/// reader left, and the server goes on.
fn told(log: &dyn Logs, landed: Landed) {
    let revision = landed.revision;
    let _told = log.event(&Event::ActLanded(ActLanded {
        act: landed.act,
        id: landed.id,
        revision,
        made_as: landed.made_as,
        to: landed.to,
        opened: landed.opened,
    }));
    for ended in landed.ended {
        let _told = log.event(&Event::TaskEnded(TaskEnded {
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
