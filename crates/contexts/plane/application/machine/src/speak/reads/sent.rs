// SPDX-License-Identifier: Apache-2.0
//! The tasks a seat sent to another (`TasksSent`): each as a read of it shows its reader, with the
//! name of the conversation its opening message is in and, for a task that waits on a question,
//! when the question was asked; read in one conversation, at one head.
//!
//! Of the facts that name the reading seat, it reads the tasks alone, by the start of their ids
//! (`By::PartyBegins`), and none of its messages, holds or anything else a busy seat holds by the
//! thousand; a task names its sender among its parties, so every task the seat sent is among them.
//! It keeps those whose sender is the reading seat and whose receiver is the seat the read names,
//! and passes each through the kernel's projection as a read of it by id would, from the bytes
//! already read: a task its reader is not shown is left out, as a read of it answers none. Then
//! the opening messages of all of them, and the newest messages of each that waits on a question,
//! are read side by side through the projection, and the entries that made the openings in one more
//! read, for the names of their conversations, which a reader is given only where it is shown the
//! message at the grade of content. What any message says is not read.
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
use wire::{Natural, Seen, TaskSeen, Text, Thing};

use super::{Reading, named, reading, seen};
use crate::converse::{AGAIN, Asking, Ended, Halt, UNASSERTED, overtaken};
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

/// One task a seat sent to another, with what its reader is given of its opening message and of
/// the question it waits on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentTask {
    /// Its id.
    pub id: Text,
    /// The task, as a read of it shows it; with no answer named, which a read of the task with its
    /// messages names.
    pub task: TaskSeen,
    /// The name of the conversation its opening message is in: the one its sender gave, where its
    /// reader is shown that message at the grade of content and it gave one, else the message's
    /// thread; none where its reader is shown that message at the grade of existence alone.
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
    /// message is in and when the question it waits on was asked, as [`SentTask`] says. It writes
    /// nothing, and reads nothing any message says.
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
            match self.sent_at_one_head(&acting, &read, &to).await {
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
        to: &Seat,
    ) -> Result<TasksSent, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let reads = self.sent_by(&mut asking, read, to).await?;
        let (found, _) = self.read_each(&reads, &mut asking).await?;
        let mut views = Vec::with_capacity(found.len());
        let mut shown = Vec::with_capacity(found.len());
        for found in found {
            match found {
                Ok((view @ Shown::Task { .. }, _)) => {
                    if let Shown::Task { task: found, .. } = &view {
                        shown.push(found.clone());
                    }
                    views.push(view);
                }
                Ok(_) => {}
                Err(stop) if project::unseen(&stop) => {}
                Err(stop) => return Err(Halt::Failed(Failed::NotBuilt(stop))),
            }
        }
        let openings: Vec<Id> = shown
            .iter()
            .map(|found| task::message(found).clone())
            .collect();
        let contexts = self.contexts(&mut asking, read, &openings).await?;
        let asked = self.asked(&mut asking, read, &shown).await?;
        let mut tasks = Vec::with_capacity(shown.len());
        let each = views.iter().zip(&shown).zip(contexts).zip(asked);
        for (((view, found), context), asked_at) in each {
            let Some(Seen::Task(seen_task)) = seen(view, None)? else {
                continue;
            };
            tasks.push(SentTask {
                id: text(&task::id(found).0)?,
                task: seen_task,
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

    /// The reads, as `read`'s reader, of each task its seat sent to `to`: of the facts that name the
    /// seat, the tasks by the start of their ids, each whose sender is the seat and whose receiver
    /// is `to`, kept in the conversation so that its projection reads it from what was read.
    async fn sent_by(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        to: &Seat,
    ) -> Result<Vec<Read>, Halt> {
        let sender = Party::Seat(read.reader.seat.clone());
        let by = By::PartyBegins {
            party: sender.clone(),
            start: TASKS.to_owned(),
        };
        let rows = self.rows(asking, by).await?;
        let mut reads = Vec::new();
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
            reads.push(Read {
                of: Named::Task(task::id(found).clone()),
                ..read.clone()
            });
            asking.rows.insert(row.id, Some(row.written));
        }
        Ok(reads)
    }

    /// The name of the conversation each message of `openings` is in, as `read`'s reader is given
    /// it, in that order: as [`SentTask::context`] says.
    async fn contexts(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        openings: &[Id],
    ) -> Result<Vec<Option<Text>>, Halt> {
        let messages = self.messages(asking, read, openings).await?;
        let acts: Vec<Id> = (messages.iter().flatten())
            .filter(|message| project::grade(message) == Grade::Content)
            .map(|message| message.envelope.source.act.clone())
            .collect();
        self.recorded_under(asking, &acts).await?;
        let mut contexts = Vec::with_capacity(messages.len());
        for message in messages {
            let Some(message) = message else {
                contexts.push(None);
                continue;
            };
            let named = if project::grade(&message) == Grade::Content {
                (self.own_entry(asking, &message).await?).and_then(|entry| context(&entry))
            } else {
                None
            };
            let name = match named {
                Some(name) => name.0,
                None if project::grade(&message) == Grade::Existence => {
                    contexts.push(None);
                    continue;
                }
                None => message.thread.0.clone(),
            };
            contexts.push(Some(text(&name)?));
        }
        Ok(contexts)
    }

    /// When the question each task of `shown` that waits on one was asked, as `read`'s reader is
    /// shown it, in that order: as [`SentTask::asked_at`] says. Its messages are read from the
    /// newest, one of each task in each read, until each is found.
    async fn asked(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        shown: &[Task],
    ) -> Result<Vec<Option<Natural>>, Halt> {
        let mut asked: Vec<Option<Natural>> = vec![None; shown.len()];
        let mut walking: Vec<(&mut Option<Natural>, &Task, &[Id])> = (asked.iter_mut())
            .zip(shown)
            .filter(|(_, found)| task::position(found) == Stands::InputRequired)
            .map(|(slot, found)| (slot, found, task::history(found).joined.as_slice()))
            .collect();
        while !walking.is_empty() {
            let ids: Vec<Id> = (walking.iter())
                .filter_map(|(_, _, left)| left.last().cloned())
                .collect();
            let messages = self.messages(asking, read, &ids).await?;
            let mut next = Vec::new();
            let pending = walking.into_iter().filter(|(_, _, left)| !left.is_empty());
            for ((slot, found, left), message) in pending.zip(messages) {
                let Some(message) = message else {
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

    /// The messages of `ids`, each as a read of it by `read`'s reader shows it, side by side, in
    /// that order; none for one it is not shown, or shown only that it exists.
    async fn messages(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        ids: &[Id],
    ) -> Result<Vec<Option<Message>>, Halt> {
        let reads: Vec<Read> = (ids.iter())
            .map(|id| Read {
                of: Named::Message(id.clone()),
                ..read.clone()
            })
            .collect();
        let (ended, _) = self.rounds_each::<project::Project>(&reads, asking).await?;
        let mut messages = Vec::with_capacity(ended.len());
        for end in ended {
            match end {
                Ended::Gave(Shown::Message(message))
                    if project::grade(&message) != Grade::Existence =>
                {
                    messages.push(Some(message));
                }
                Ended::Gave(_) => messages.push(None),
                Ended::Stopped(stop, _) if project::unseen(&stop) => {
                    messages.push(None);
                }
                Ended::Stopped(stop, _) => {
                    return Err(Halt::Failed(Failed::NotBuilt(stop)));
                }
            }
        }
        Ok(messages)
    }
}

/// Returns whether `message` was said as the seat `sender` is.
fn said_by(message: &Message, sender: Option<&Party>) -> bool {
    match (&message.envelope.source.author, sender) {
        (Author::Principal { seat, .. }, Some(Party::Seat(sent))) => seat == sent,
        (Author::Principal { .. } | Author::Owner(_) | Author::Plane(_), _) => false,
    }
}
