// SPDX-License-Identifier: Apache-2.0
//! A task as the wire carries what is seen of it (`wire::TaskSeen`): where it stands and how it
//! ended, its two seats and its times, and its messages by their ids, the answer that ended it
//! among them. Each is of the task's envelope or its history, which every reader the projection
//! shows the task reads, the scope's owner too (§8.3).
//!
//! Which of the messages that joined a task is its answer is the kernel's (`saying::ending`): the
//! machine reads them, the last to join first, until the kernel says one is. It reads none where no
//! answer ended the task. A task that ended never changes and a message never does, so it reads
//! them apart from the read that showed the task.

use kernel::saying::ending;
use kernel::saying::task::{self, Position as Stands};
use kernel::shape::ledger::Id;
use kernel::shape::parties::Principal;
use kernel::shape::task::{By, Canceled, Ending as Ended, Reason, Task};
use store::{Anchor, Beside, Ledger};
use wire::{Detail, Ending, Natural, Open, Position, TaskSeen, Text};

use crate::answer::as_message;
use crate::converse::{AGAIN, Asking, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::speak::message::{seat_of, spelled, text};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns the id of the answer that ended `found`, read as `acting`; none where no answer did.
    ///
    /// # Errors
    ///
    /// A fault, where an answer completed it and none of the messages that joined it is one; and the
    /// store's error, where a call fails, its `unavailable` where the head moves under 64 reads in a
    /// row.
    pub(super) async fn answer_of(
        &self,
        acting: &Principal,
        found: &Task,
    ) -> Result<Option<Text>, Failed> {
        let among = ending::answered_among(found);
        if among.is_empty() {
            return Ok(None);
        }
        for _ in 0..AGAIN {
            match self.answer_among(acting, found, among).await {
                Ok(answer) => return text(&answer.0).map(Some),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns the message of `among`, which joined `found`, that the kernel says is its answer, each
    /// read at one head, the last to join first.
    async fn answer_among(
        &self,
        acting: &Principal,
        found: &Task,
        among: &[Id],
    ) -> Result<Id, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        self.answer_in(&mut asking, found, among).await
    }

    /// Returns the message of `among`, which joined `found`, that the kernel says is its answer, read
    /// in the conversation `asking` reads at, the last to join first.
    pub(super) async fn answer_in(
        &self,
        asking: &mut Asking<'_>,
        found: &Task,
        among: &[Id],
    ) -> Result<Id, Halt> {
        for id in among.iter().rev() {
            let message = self.fact(asking, id).await?.and_then(as_message);
            if message.is_some_and(|message| ending::answers(&message, found)) {
                return Ok(id.clone());
            }
        }
        Err(Halt::fault(format!(
            "the task `{}` was completed by an answer, and no message that joined it is one",
            task::id(found).0
        )))
    }
}

/// Returns a task's position as the wire names it.
pub(super) const fn position_seen(position: Stands) -> Position {
    match position {
        Stands::Gated => Position::Gated,
        Stands::Waiting => Position::Waiting,
        Stands::Taken => Position::Taken,
        Stands::Working => Position::Working,
        Stands::InputRequired => Position::InputRequired,
        Stands::SetAside => Position::SetAside,
        Stands::Closed => Position::Closed,
    }
}

/// Returns what is seen of `task` at `position`, with how it ended where it has, not unattended,
/// and with no answer: the messages that joined it say which is, and are read apart.
pub(super) fn task_seen(task: &Task, position: Stands) -> Result<TaskSeen, Failed> {
    let mut seen = TaskSeen::new(position_seen(position));
    let envelope = task::envelope(task);
    seen.message = Some(text(&task::message(task).0)?);
    seen.joined_messages = (task::history(task).joined.iter())
        .map(|id| text(&id.0))
        .collect::<Result<_, _>>()?;
    seen.from = seat_of(task::sender(envelope))?;
    seen.to = Some(text(&spelled(task::to(task)))?);
    seen.opened_at = Some(Natural::from(envelope.lifetime.started.0));
    seen.deadline = task::deadline(envelope).map(|at| Natural::from(at.0));
    // A task that ended with its question open keeps it, and waits for no reply.
    seen.reply_by = (task::history(task).pause.reply)
        .filter(|_| task::open(task))
        .map(|open| Natural::from(open.by.0));
    let taken_on = match task {
        Task::Waiting(waiting) => waiting.taken_on,
        Task::Taken(taken) => taken.taken_on,
        Task::Working(working) => Some(working.taken_on),
        Task::Gated(_) => None,
        Task::Closed(closed) => {
            let (ending, detail) = ended(closed.ending);
            seen.ending = Some(Open::Known(ending));
            seen.detail = detail.map(Open::Known);
            seen.ended_at = Some(Natural::from(closed.ended.0));
            None
        }
    };
    seen.taken_on_at = taken_on.map(|at| Natural::from(at.0));
    Ok(seen)
}

/// Returns how a task ended, and its detail where it has one, in the wire's words (§4.5).
pub(in crate::speak) const fn ended(ending: Ended) -> (Ending, Option<Detail>) {
    match ending {
        Ended::Completed(By::Answer) => (Ending::Completed, Some(Detail::Answer)),
        Ended::Completed(By::Report) => (Ending::Completed, Some(Detail::Report)),
        Ended::Completed(By::Attention) => (Ending::Completed, Some(Detail::Attention)),
        Ended::Refused(Reason::Declined) => (Ending::Refused, Some(Detail::Declined)),
        Ended::Refused(Reason::Failed) => (Ending::Refused, Some(Detail::Failed)),
        Ended::Refused(Reason::Gone) => (Ending::Refused, Some(Detail::Gone)),
        Ended::Canceled(Canceled::Party) => (Ending::Canceled, None),
        Ended::Canceled(Canceled::Close) => (Ending::Canceled, Some(Detail::AtTheClose)),
        Ended::Expired => (Ending::Expired, None),
    }
}
