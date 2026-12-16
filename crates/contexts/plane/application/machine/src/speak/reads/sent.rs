// SPDX-License-Identifier: Apache-2.0
//! The tasks a seat sent to another (`TasksSent`): each as a read of it shows its reader, with the
//! name of the conversation its opening message is in and, for a task that waits on a question,
//! when the question was asked; read in one conversation, at one head.
//!
//! Of the facts that name the reading seat, it reads the tasks alone, by the start of their ids
//! (`By::PartyBegins`), and none of its messages, holds or anything else a busy seat holds by the
//! thousand; a task names its sender among its parties, so every task the seat sent is among them.
//! It keeps those whose sender is the reading seat and whose receiver is the seat the read names.
//!
//! None is passed through the kernel's projection one by one: the projection decides whether a
//! reader reads as its seat once, for the reader (its principal, its chain to the seat, what it
//! attends), and decides a task by whether its envelope names that seat among its parties, which a
//! task always names its sender (`kernel::project`, `stakeholder`). So the reader's check is asked
//! once, of the first task, and where it fails nothing is read as sent; the rest are kept by the
//! check of their sender alone. A test holds the two to agree, task by task, so that a rule the
//! kernel gains that hides a sender's own task fails it. The projection of each task asks too which
//! turns fetched it, one read of the store each, which a list of ten thousand tasks cannot pay; a
//! read of the page's tasks with their messages asks it of those alone.
//!
//! Where it is asked to, it reads the opening messages of all of them in one read of the store and
//! the entries that made them in one more, for the names of their conversations; and the newest
//! messages of each that waits on a question, one of each in a read, for when it was asked. What
//! any message says is not read.
//!
//! So its cost grows with the tasks that name the reading seat, and never with the space; it is
//! made as a seat, since the scope's owner is shown no message.

use kernel::project::{self, Read, Seen as Shown, Thing as Named};
use kernel::saying::task::{self, Position as Stands};
use kernel::shape::ledger::Id;
use kernel::shape::machine::Grade;
use kernel::shape::parties::{Author, Party, Principal};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use kernel::shape::task::Task;
use store::{Anchor, Beside, By, Ledger};
use wire::{Natural, TaskSeen, Text, Thing};

use super::task::task_seen;
use super::{Reading, named, reading};
use crate::answer::as_message;
use crate::converse::{AGAIN, Asking, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::project::context;
use crate::speak::message::text;

/// The start the plane gives the id of every task it opens: the kernel's word for a task and a
/// dash, before its count (`kernel::admit::send`, `machine::answer`, `made`).
const TASKS: &str = "task-";

/// The tasks a seat sent to another, as a read of each at one head shows it to that seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TasksSent {
    /// The revision of the space's head they were read at.
    pub at: Natural,
    /// Each task, in the order of their ids, by the bytes of each.
    pub tasks: Vec<SentTask>,
}

/// Whether a read of the tasks sent names the conversation each is in, which costs a read of every
/// task's opening message and of the entry that made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    /// It names each task's conversation.
    Conversations,
    /// It names none.
    Nothing,
}

/// One task a seat sent to another, with what its reader is given of its opening message and of
/// the question it waits on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentTask {
    /// Its id.
    pub id: Text,
    /// The task, as a read of it shows it; with no answer named, which a read of the task with its
    /// messages names.
    pub task: TaskSeen,
    /// The name of the conversation its opening message is in, where the read asked for it: the
    /// one its sender gave, where its reader is shown that message at the grade of content and it
    /// gave one, else the message's thread; none where it was not asked for, and where its reader
    /// is shown that message at the grade of existence alone.
    pub context: Option<Text>,
    /// Where the task waits on a question, when the question was asked: the time of the last
    /// message that joined it that its sender did not say, as a read of it shows it; none for
    /// anything else, and where its reader is shown no such message.
    pub asked_at: Option<Natural>,
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads the tasks that the seat `read` is made as sent to the seat `read` names, made by the
    /// principal named `principal`, at the space's head when it is read: each as a read of it shows
    /// it, a task its reader is not shown left out, with the name of the conversation its opening
    /// message is in, where `naming` asks for it, and when the question it waits on was asked, as
    /// [`SentTask`] says. It writes nothing, and reads nothing any message says.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a read of anything but a seat, made as the scope's owner, who is
    /// shown no message, or in a capacity, and a seat not written `<role>/<key>`; what a read of a
    /// task and of a message fails with; and the store's `unavailable` where the head moves 64 times
    /// in a row under the read.
    pub async fn tasks_sent(
        &self,
        principal: &Text,
        read: &wire::Read,
        naming: Naming,
    ) -> Result<TasksSent, Failed> {
        let Thing::Seat(_) = &read.of else {
            return Err(Failed::NotBuilt(
                "the tasks sent are read of the seat they were sent to, and no other thing"
                    .to_owned(),
            ));
        };
        let of = named(&self.setting.space, &read.of)?;
        let Named::Seat(to) = of.clone() else {
            return Err(Failed::Fault("a seat read as another thing".to_owned()));
        };
        let (acting, reading) = reading(&self.setting.space, principal, read, of)?;
        let Reading::Seat(read) = reading else {
            return Err(Failed::NotBuilt(
                "the tasks sent are read as a seat: the scope's owner is shown no message"
                    .to_owned(),
            ));
        };
        for _ in 0..AGAIN {
            match self.sent_at_one_head(&acting, &read, (&to, naming)).await {
                Ok(sent) => return Ok(sent),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Reads the tasks the seat of `read` sent to `to` as [`Machine::tasks_sent`] does, at one head.
    async fn sent_at_one_head(
        &self,
        acting: &Principal,
        read: &Read,
        (to, naming): (&Seat, Naming),
    ) -> Result<TasksSent, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let mut sent = self.sent_by(&mut asking, read, to).await?;
        if !self
            .reads_as_its_seat(&mut asking, read, sent.first())
            .await?
        {
            sent.clear();
        }
        let contexts = if naming == Naming::Conversations {
            self.contexts(&mut asking, &sent).await?
        } else {
            vec![None; sent.len()]
        };
        let asked = self.asked(&mut asking, &sent).await?;
        let mut tasks = Vec::with_capacity(sent.len());
        for ((found, context), asked_at) in sent.iter().zip(contexts).zip(asked) {
            let mut seen = task_seen(found, task::position(found))?;
            seen.unattended = task::unattended(found);
            tasks.push(SentTask {
                id: text(&task::id(found).0)?,
                task: seen,
                context,
                asked_at,
            });
        }
        let (_, head) = asking
            .pinned
            .ok_or_else(|| Halt::fault("a read of the tasks sent pinned no head".to_owned()))?;
        Ok(TasksSent {
            at: Natural::from(head.revision.0),
            tasks,
        })
    }

    /// Returns whether `read`'s reader reads as its seat, as the kernel's projection decides it for
    /// the reader once: its principal, its chain to the seat and what it attends. It asks it of the
    /// first task the seat sent, of which the seat is a party, so that the kernel's check of the
    /// task is passed and only the reader's is asked; none sent, nothing is asked.
    async fn reads_as_its_seat(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        first: Option<&Task>,
    ) -> Result<bool, Halt> {
        let Some(first) = first else {
            return Ok(false);
        };
        let one = Read {
            of: Named::Task(task::id(first).clone()),
            ..read.clone()
        };
        let (found, _) = self.read_each(std::slice::from_ref(&one), asking).await?;
        match found.into_iter().next() {
            Some(Ok((Shown::Task { .. }, _))) => Ok(true),
            Some(Ok(_)) | None => Ok(false),
            Some(Err(stop)) if project::unseen(&stop) => Ok(false),
            Some(Err(stop)) => Err(Halt::Failed(Failed::NotBuilt(stop))),
        }
    }

    /// Each task the seat of `read` sent to `to`: of the facts that name the seat, the tasks by the
    /// start of their ids, each whose sender is the seat and whose receiver is `to`, in the order of
    /// their ids, kept in the conversation as read.
    async fn sent_by(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        to: &Seat,
    ) -> Result<Vec<Task>, Halt> {
        let sender = Party::Seat(read.reader.seat.clone());
        let by = By::PartyBegins {
            party: sender.clone(),
            start: TASKS.to_owned(),
        };
        let rows = self.rows(asking, by).await?;
        let mut sent = Vec::new();
        for row in rows {
            let fact = match crate::spell::door::read_row(&row.written) {
                Ok(crate::spell::door::Row::Fact(fact)) => *fact,
                Ok(_) => continue,
                Err(crate::spell::Unread(what)) => {
                    return Err(Halt::fault(format!("a task sent reads as {what}")));
                }
            };
            let Some(found) = task::of(&fact) else {
                continue;
            };
            if task::sender(task::envelope(found)) != Some(&sender) || task::to(found) != to {
                continue;
            }
            sent.push(found.clone());
            asking.rows.insert(row.id, Some(row.written));
        }
        Ok(sent)
    }

    /// The name of the conversation each of `sent`'s opening messages is in, as [`SentTask::context`]
    /// says, in that order: the messages in one read of the store and the entries that made them in
    /// one more, none projected, since a seat that sent a task is a party of its opening message,
    /// which a send shows its parties at the grade of content.
    async fn contexts(
        &self,
        asking: &mut Asking<'_>,
        sent: &[Task],
    ) -> Result<Vec<Option<Text>>, Halt> {
        let openings: Vec<Id> = sent
            .iter()
            .map(|found| task::message(found).clone())
            .collect();
        self.kept_rows(asking, &openings).await?;
        let mut messages = Vec::with_capacity(openings.len());
        for id in &openings {
            messages.push(self.fact(asking, id).await?.and_then(as_message));
        }
        let acts: Vec<Id> = (messages.iter().flatten())
            .map(|message| message.envelope.source.act.clone())
            .collect();
        self.recorded_under(asking, &acts).await?;
        let mut contexts = Vec::with_capacity(messages.len());
        for message in messages {
            let Some(message) = message else {
                contexts.push(None);
                continue;
            };
            let named = match project::grade(&message) {
                Grade::Content => {
                    (self.own_entry(asking, &message).await?).and_then(|entry| context(&entry))
                }
                Grade::Envelope => None,
                Grade::Existence => {
                    contexts.push(None);
                    continue;
                }
            };
            let name = named.map_or_else(|| message.thread.0.clone(), |name| name.0);
            contexts.push(Some(text(&name)?));
        }
        Ok(contexts)
    }

    /// When the question each task of `sent` that waits on one was asked, in that order: as
    /// [`SentTask::asked_at`] says. Its messages are read from the newest, one of each task in each
    /// read of the store, until each is found; a task that asks is a party of its question.
    async fn asked(
        &self,
        asking: &mut Asking<'_>,
        sent: &[Task],
    ) -> Result<Vec<Option<Natural>>, Halt> {
        let mut asked: Vec<Option<Natural>> = vec![None; sent.len()];
        let mut walking: Vec<(&mut Option<Natural>, &Task, &[Id])> = (asked.iter_mut())
            .zip(sent)
            .filter(|(_, found)| task::position(found) == Stands::InputRequired)
            .map(|(slot, found)| (slot, found, task::history(found).joined.as_slice()))
            .filter(|(_, _, left)| !left.is_empty())
            .collect();
        while !walking.is_empty() {
            let ids: Vec<Id> = (walking.iter())
                .filter_map(|(_, _, left)| left.last().cloned())
                .collect();
            self.kept_rows(asking, &ids).await?;
            let mut next = Vec::new();
            for ((slot, found, left), id) in walking.into_iter().zip(ids) {
                let Some(message) = self.fact(asking, &id).await?.and_then(as_message) else {
                    continue;
                };
                if said_by(&message, task::sender(task::envelope(found))) {
                    let rest = left.split_last().map_or(&[][..], |(_, rest)| rest);
                    if !rest.is_empty() {
                        next.push((slot, found, rest));
                    }
                    continue;
                }
                *slot = Some(Natural::from(message.envelope.lifetime.started.0));
            }
            walking = next;
        }
        Ok(asked)
    }
}

/// Returns whether `message` was said as the seat `sender` is.
fn said_by(message: &Message, sender: Option<&Party>) -> bool {
    match (&message.envelope.source.author, sender) {
        (Author::Principal { seat, .. }, Some(Party::Seat(sent))) => seat == sent,
        (Author::Principal { .. } | Author::Owner(_) | Author::Plane(_), _) => false,
    }
}
