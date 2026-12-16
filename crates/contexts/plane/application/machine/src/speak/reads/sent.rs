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

use kernel::acts;
use kernel::project::{self, Read, Seen as Shown, Thing as Named};
use kernel::saying::task::Position as Stands;
use kernel::shape::ledger::{Id, Name};
use kernel::shape::machine::Grade;
use kernel::shape::parties::{Author, Party, Principal};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, By, Ledger};
use wire::{Natural, Open, TaskSeen, Text, Thing};

use super::task::{ended, position_seen};
use super::{Reading, named, reading};
use crate::answer::as_message;
use crate::converse::{AGAIN, Asking, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::speak::message::{seat_of, spelled, text};
use crate::spell::{self, Scanned, ScannedMessage};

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
            tasks.push(SentTask {
                id: text(&found.id.0)?,
                task: seen_of(found)?,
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
        first: Option<&Scanned>,
    ) -> Result<bool, Halt> {
        let Some(first) = first else {
            return Ok(false);
        };
        let one = Read {
            of: Named::Task(first.id.clone()),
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
    /// their ids, each as a scan reads it (`spell::scanned`), the first kept in the conversation as
    /// read, for the reader's check.
    async fn sent_by(
        &self,
        asking: &mut Asking<'_>,
        read: &Read,
        to: &Seat,
    ) -> Result<Vec<Scanned>, Halt> {
        let sender = Party::Seat(read.reader.seat.clone());
        let by = By::PartyBegins {
            party: sender.clone(),
            start: TASKS.to_owned(),
        };
        let rows = self.rows(asking, by).await?;
        let mut sent = Vec::new();
        for row in rows {
            let found = match crate::spell::scanned(&row.written) {
                Ok(Some(found)) => found,
                Ok(None) => continue,
                Err(crate::spell::Unread(what)) => {
                    return Err(Halt::fault(format!("a task sent reads as {what}")));
                }
            };
            if found.sender.as_ref() != Some(&sender) || found.to != *to {
                continue;
            }
            if sent.is_empty() {
                asking.rows.insert(row.id, Some(row.written));
            }
            sent.push(found);
        }
        Ok(sent)
    }

    /// The name of the conversation each of `sent`'s opening messages is in, as [`SentTask::context`]
    /// says, in that order: the messages in one read of the store and the entries that made them in
    /// one more, none projected, since a seat that sent a task is a party of its opening message,
    /// which a send shows its parties at the grade of content; each read as a scan reads it.
    async fn contexts(
        &self,
        asking: &mut Asking<'_>,
        sent: &[Scanned],
    ) -> Result<Vec<Option<Text>>, Halt> {
        let openings: Vec<Id> = sent.iter().map(|found| found.message.clone()).collect();
        let rows = self.kept_rows(asking, &openings).await?;
        let mut messages = Vec::with_capacity(rows.len());
        for row in rows {
            let message = row.as_deref().map(spell::scanned_message).transpose();
            messages.push(message.map_err(unread)?.flatten());
        }
        let acts: Vec<Id> = (messages.iter().flatten())
            .filter(|message| message.grade == Grade::Content)
            .map(|message| message.act.clone())
            .collect();
        self.recorded_under(asking, &acts).await?;
        let mut contexts = Vec::with_capacity(messages.len());
        for message in messages {
            let named = match message.as_ref().map(|message| message.grade) {
                Some(Grade::Content) => {
                    message.as_ref().map(|message| own_context(asking, message))
                }
                Some(Grade::Envelope) => Some(Ok(None)),
                Some(Grade::Existence) | None => None,
            };
            let name = match (named.transpose()?, message) {
                (Some(named), Some(message)) => Some(named.map_or(message.thread.0, |name| name.0)),
                (None, _) | (_, None) => None,
            };
            contexts.push(name.map(|name| text(&name)).transpose()?);
        }
        Ok(contexts)
    }

    /// When the question each task of `sent` that waits on one was asked, in that order: as
    /// [`SentTask::asked_at`] says. Its messages are read from the newest, one of each task in each
    /// read of the store, until each is found; a task that asks is a party of its question.
    async fn asked(
        &self,
        asking: &mut Asking<'_>,
        sent: &[Scanned],
    ) -> Result<Vec<Option<Natural>>, Halt> {
        let mut asked: Vec<Option<Natural>> = vec![None; sent.len()];
        let mut walking: Vec<(&mut Option<Natural>, &Scanned, &[Id])> = (asked.iter_mut())
            .zip(sent)
            .filter(|(_, found)| found.position == Stands::InputRequired)
            .map(|(slot, found)| (slot, found, found.joined.as_slice()))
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
                if said_by(&message, found.sender.as_ref()) {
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

/// Returns what a read of the task `found` shows of it, as a scan read it: with no answer named,
/// which a read of the task with its messages names.
fn seen_of(found: &Scanned) -> Result<TaskSeen, Failed> {
    let mut seen = TaskSeen::new(position_seen(found.position));
    seen.message = Some(text(&found.message.0)?);
    seen.joined_messages = (found.joined.iter())
        .map(|id| text(&id.0))
        .collect::<Result<_, _>>()?;
    seen.from = seat_of(found.sender.as_ref())?;
    seen.to = Some(text(&spelled(&found.to))?);
    seen.opened_at = Some(Natural::from(found.opened.0));
    seen.deadline = found.deadline.map(|at| Natural::from(at.0));
    seen.reply_by = found.reply_by.map(|at| Natural::from(at.0));
    seen.taken_on_at = found.taken_on.map(|at| Natural::from(at.0));
    seen.ended_at = found.ended.map(|at| Natural::from(at.0));
    if let Some(ending) = found.ending {
        let (ending, detail) = ended(ending);
        seen.ending = Some(Open::Known(ending));
        seen.detail = detail.map(Open::Known);
    }
    seen.unattended = found.unattended;
    Ok(seen)
}

/// Returns the name `message`'s author gave its conversation, from the entries recorded under its
/// act that `asking` read: that of the act's own entry, the last recorded under its key.
fn own_context(asking: &Asking<'_>, message: &ScannedMessage) -> Result<Option<Name>, Halt> {
    let Some(key) = acts::keyed(&message.author, &message.act) else {
        return Ok(None);
    };
    let mut own = None;
    for bytes in asking.recorded.get(&message.act).into_iter().flatten() {
        let entry = spell::scanned_entry(bytes).map_err(unread)?;
        if acts::keyed(&entry.author, &entry.id).as_ref() == Some(&key) {
            own = Some(entry.context);
        }
    }
    Ok(own.flatten())
}

/// The fault of a value the store holds that does not read back.
fn unread(spell::Unread(what): spell::Unread) -> Halt {
    Halt::fault(format!(
        "a value the store holds does not read back: {what}"
    ))
}
