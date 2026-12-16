// SPDX-License-Identifier: Apache-2.0
//! A task read as it changes (`Speak::task_changes`): the task with the messages that joined it
//! after those its reader has, read as a read with its messages reads them, at once where it
//! changed past the revision its reader read it at, and else once it changes or a length passes.
//!
//! It waits as a wait does (`wait.rs`): it reads the task, is held by the space's follower, and
//! reads it again before it sleeps, so that no change lands unseen between its first read and its
//! hold; then it reads again only when the follower wakes it. The follower wakes it at an entry
//! that names the task; the hold the task is taken under, whose end gives the task back (§3.3,
//! rule 5) without naming it; or a hold its reader reads as its seat by, whose end ends its sight
//! of the task (§8.3). Any other change is read when the length passes. A task changed past a
//! revision where it noted what it read as after it (§4.5), or where a message joined it past
//! those its reader has.

use store::{Anchor, Beside, Ledger};
use wire::{Natural, Text};

use super::with_messages::{Pick, TaskWithMessages};
use crate::machine::follower::On;
use crate::machine::{Failed, Machine};
use crate::wait::CEILING;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads the task that `read` names, made by the principal named `principal` as a seat, as
    /// [`Machine::task_with_messages`] does, with the messages that joined it after the first
    /// `placed`, once it has changed past the revision `after`: at once where it has, and else
    /// when it does, or when `seconds` have passed, at most the ceiling of a wait, whatever it
    /// then reads. It writes nothing. None where the read shows no such task, which a reader that
    /// stopped being shown it meets as one that never was.
    ///
    /// # Errors
    ///
    /// As [`Machine::task_with_messages`]; and the store's, where its time is not read.
    pub async fn task_changes(
        &self,
        principal: &Text,
        read: &wire::Read,
        (placed, after, seconds): (usize, Natural, u64),
    ) -> Result<Option<TaskWithMessages>, Failed> {
        let pick = Pick::After(placed);
        let Some((found, on)) = self.task_with(principal, read, pick).await? else {
            return Ok(None);
        };
        if seconds == 0 || changed(&found, placed, &after) {
            return Ok(Some(found));
        }
        let began = self.store.time().await.map_err(Failed::Store)?;
        let length = seconds.min(CEILING.0);
        let deadline =
            kernel::shape::ledger::Time(began.0.saturating_add(length).saturating_add(1));
        let mut listening = self.follower.listen(On::Facts(on), deadline);
        loop {
            let Some((found, _)) = self.task_with(principal, read, pick).await? else {
                return Ok(None);
            };
            let now = self.store.time().await.map_err(Failed::Store)?;
            if changed(&found, placed, &after) || now >= deadline {
                return Ok(Some(found));
            }
            (&mut listening).await;
        }
    }
}

/// Returns whether `found` changed past the revision `after`, where its reader had the first
/// `placed` of the messages that joined it: it noted what it read as after a later step, or more
/// messages joined it.
fn changed(found: &TaskWithMessages, placed: usize, after: &Natural) -> bool {
    found.task.joined_messages.len() > placed
        || (found.positions.last()).is_some_and(|(at, _)| at.get() > after.get())
}
