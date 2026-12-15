// SPDX-License-Identifier: Apache-2.0
//! A task read with its messages (`TaskWithMessages`): what a read of the task shows, then the message that
//! opened it, its answer and its newest messages, each as a read of it shows it, with what it says,
//! all in one conversation at one head. The task is read first, since it says which messages there
//! are; the messages are then read side by side, their facts in one read of the store, the entries
//! that made them in one more and their contents in one more (`Machine::read_each`), so that a task
//! of a thousand messages costs the store the reads of one. Which message is its answer is the
//! kernel's, as a read of the task says it (`reads/task.rs`). A message its reader is shown nothing
//! of, or only that it exists, is left out, as a read of it answers none.

use kernel::project::{self, Read, Seen as Shown, Thing as Named};
use kernel::saying::{ending, task};
use kernel::shape::ledger::Id;
use kernel::shape::parties::Principal;
use kernel::shape::task::Task;
use store::{Anchor, Beside, Ledger};
use wire::{MessageSeen, Seen, TaskSeen, Text};

use super::{Reading, named, reading, seen};
use crate::converse::{AGAIN, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::speak::message::{message_seen, text};

/// A task read with its messages, at one head: the task as a read of it shows it, and the
/// messages of it that were asked for, each as a read of it shows it, with what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskWithMessages {
    /// The task.
    pub task: TaskSeen,
    /// The message that opened it, then the messages that joined it that were asked for, its answer
    /// among them where it has one, in the order they joined: each its reader is shown, as it is
    /// shown.
    pub messages: Vec<MessageSeen>,
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads the task that `read` names as the wire carries it, made by the principal named
    /// `principal` as a seat, with the message that opened it, its answer, and the newest `newest`
    /// of the messages that joined it, each as [`Machine::viewed`] reads a message; all at the
    /// space's head when it is read, in one conversation that writes nothing. None where the read
    /// shows no such task, for an id that names nothing and a task its reader may not see alike.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a read of anything but a task, made as the scope's owner, who
    /// is shown no message, or in a capacity, and a seat not written `<role>/<key>`; and whatever
    /// [`Machine::viewed`] fails with, for the task and for each message.
    pub async fn task_with_messages(
        &self,
        principal: &Text,
        read: &wire::Read,
        newest: usize,
    ) -> Result<Option<TaskWithMessages>, Failed> {
        let of = named(&self.setting.space, &read.of)?;
        if !matches!(of, Named::Task(_)) {
            return Err(Failed::NotBuilt(
                "a read with its messages is of a task, and no other thing".to_owned(),
            ));
        }
        let (acting, reading) = reading(&self.setting.space, principal, read, of)?;
        let Reading::Seat(read) = reading else {
            return Err(Failed::NotBuilt(
                "a task is read with its messages as a seat: the scope's owner is shown no message"
                    .to_owned(),
            ));
        };
        for _ in 0..AGAIN {
            match self.with_messages_at_one_head(&acting, &read, newest).await {
                Ok(told) => return Ok(told),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Reads what [`Machine::task_with_messages`] reads, `read` made as `acting`, at one head.
    async fn with_messages_at_one_head(
        &self,
        acting: &Principal,
        read: &Read,
        newest: usize,
    ) -> Result<Option<TaskWithMessages>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let found = self
            .read_each(std::slice::from_ref(read), &mut asking)
            .await?;
        let shown = match found.into_iter().next() {
            Some(Ok((shown, _))) => shown,
            Some(Err(stop)) if project::unseen(&stop) => return Ok(None),
            Some(Err(stop)) => return Err(Halt::Failed(Failed::NotBuilt(stop))),
            None => return Err(Halt::fault("a read of one task came to nothing".to_owned())),
        };
        let (Shown::Task { task: found, .. }, Some(Seen::Task(mut seen))) =
            (&shown, seen(&shown, None)?)
        else {
            return Ok(None);
        };
        let among = ending::answered_among(found);
        let answer = if among.is_empty() {
            None
        } else {
            Some(self.answer_in(&mut asking, found, among).await?)
        };
        seen.answer = answer.as_ref().map(|id| text(&id.0)).transpose()?;
        let reads: Vec<Read> = (picked(found, answer.as_ref(), newest).into_iter())
            .map(|id| Read {
                of: Named::Message(id),
                ..read.clone()
            })
            .collect();
        let mut messages = Vec::with_capacity(reads.len());
        for said in self.read_each(&reads, &mut asking).await? {
            match said {
                Ok((Shown::Message(message), content)) => {
                    messages.extend(message_seen(&message, content.as_deref())?);
                }
                Ok(_) => {}
                Err(stop) if project::unseen(&stop) => {}
                Err(stop) => return Err(Halt::Failed(Failed::NotBuilt(stop))),
            }
        }
        Ok(Some(TaskWithMessages {
            task: seen,
            messages,
        }))
    }
}

/// Returns the ids of the messages of `found` a read with its messages reads, in the order they
/// came: the one that opened it, then each of the newest `newest` that joined it, and `answer`,
/// where it ended it, wherever it joined.
fn picked(found: &Task, answer: Option<&Id>, newest: usize) -> Vec<Id> {
    let joined = &task::history(found).joined;
    let from = joined.len().saturating_sub(newest);
    std::iter::once(task::message(found).clone())
        .chain(
            (joined.iter().enumerate())
                .filter(|(n, id)| *n >= from || Some(*id) == answer)
                .map(|(_, id)| id.clone()),
        )
        .collect()
}
