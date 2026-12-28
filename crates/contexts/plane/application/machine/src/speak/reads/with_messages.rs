// SPDX-License-Identifier: Apache-2.0
//! A task read with its messages (`TaskWithMessages`): what a read of the task shows, then the
//! message that opened it, its answer and its newest messages, each as a read of it shows it, with
//! what it says.
//!
//! The task, where it stands, which message answered it and which messages it has are read in
//! one conversation, at one head. The messages are read after it, in pieces of at most
//! [`PIECE`], each a conversation of its own at a head of its own, so that a write anywhere in the
//! space while a long task is read costs one piece again, never the whole: in one conversation, a
//! task of a thousand messages read while the space was written to ten times a second ran out of
//! its tries. The answer is still the one a read at the task's head gives. A message is a fact
//! written once and never again, and what a reader is given of it besides, what it says and the
//! name of its conversation, is kept with the entry that made it, which never changes; so a
//! projection decides a message alike at every head after its own, but for who its reader is. A
//! piece that finds its reader's principal or chain other than the task's conversation found them
//! reads the whole again. Within a piece the messages are read side by side, their facts in one read
//! of the store, the entries that made them in one more and their contents in one more
//! (`Machine::read_each`). Which message is its answer is the kernel's, as a read of the task says
//! it (`reads/task.rs`). A message its reader is shown nothing of, or only that it exists, is left
//! out, as a read of it answers none.

use std::collections::BTreeMap;

use kernel::project::{self, Read, Seen as Shown, Thing as Named};
use kernel::saying::{ending, task};
use kernel::shape::ledger::Id;
use kernel::shape::parties::Principal;
use kernel::shape::task::Task;
use store::{Anchor, Beside, Followers, Ledger};
use wire::{MessageSeen, Natural, Position, Seen, TaskSeen, Text};

use super::task::position_seen;
use super::{Reading, named, reading, seen};
use crate::converse::{AGAIN, Asking, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::project::{PIECE, Readers};
use crate::speak::message::{Viewed, message_seen, text};

/// A task read with its messages: the task as a read of it shows it, and the messages of it that
/// were asked for, each as a read of it at the task's head shows it, with what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskWithMessages {
    /// The task.
    pub task: TaskSeen,
    /// The message that opened it, then the messages that joined it that were asked for, its answer
    /// among them where it has one, in the order they joined: each its reader is shown, as it is
    /// shown.
    pub messages: Vec<MessageSeen>,
    /// The revision of the space's head the task was read at, so that what is read of it after
    /// starts from there: what changed it later is in the entries past this revision.
    pub at: Natural,
    /// What the task read as after each step that changed that, oldest first: the revision of the
    /// step and its position then, the last its position now (§4.5). A task kept before tasks
    /// noted them has none until its next step.
    pub positions: Vec<(Natural, Position)>,
    /// The revision each of `messages` was said at, by its id: that of the entry that made it.
    pub said_at: BTreeMap<Text, Natural>,
    /// When its seat first took it on, where it has, open or ended: what it read as at work says
    /// since then, where a read of it once ended shows no such time (§4.4, §4.5).
    pub taken_on: Option<Natural>,
}

/// Which of the messages that joined a task a read with its messages reads, beside the one that
/// opened it and its answer.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Pick {
    /// The newest so many.
    Newest(usize),
    /// Each after the first so many.
    After(usize),
}

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Reads the task that `read` names as the wire carries it, made by the principal named
    /// `principal` as a seat, with the message that opened it, its answer, and the newest `newest`
    /// of the messages that joined it, each as [`Machine::viewed`] reads a message; the task at
    /// the space's head when it is read, and its messages in pieces after it, each as a read at
    /// that head shows it. It writes nothing. None where the read shows no such task, for an id
    /// that names nothing and a task its reader may not see alike.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a read of anything but a task, made as the scope's owner, who
    /// is shown no message, or in a capacity; a refusal worded `malformed`, for a seat not written
    /// `<role>/<key>`; whatever [`Machine::viewed`] fails with, for the task and for each message;
    /// and the store's `unavailable` where the head moves 64 times in a row under the task's read or
    /// one piece's.
    pub async fn task_with_messages(
        &self,
        principal: &Text,
        read: &wire::Read,
        newest: usize,
    ) -> Result<Option<TaskWithMessages>, Failed> {
        Ok(self
            .task_with(principal, read, Pick::Newest(newest))
            .await?
            .map(|(found, _)| found))
    }

    /// Reads the task that `read` names as [`Machine::task_with_messages`] does, with the messages
    /// `pick` says, and the facts an entry names where it changes the task or its reader's sight of
    /// it: the task; the hold it is taken under, whose end gives it back (§3.3, rule 5); and the
    /// holds its reader reads as its seat by, whose end ends its sight of it (§8.3).
    ///
    /// # Errors
    ///
    /// As [`Machine::task_with_messages`].
    pub(crate) async fn task_with(
        &self,
        principal: &Text,
        read: &wire::Read,
        pick: Pick,
    ) -> Result<Option<(TaskWithMessages, Vec<Id>)>, Failed> {
        let of = named(&self.setting.space, &read.of)?;
        if !matches!(of, Named::Task(_)) {
            return Err(Failed::NotBuilt(
                "a read with its messages is of a task, and no other thing".to_owned(),
            ));
        }
        let (acting, reading) = reading(&self.setting.space, principal, read, of)?;
        let read = as_a_seat(reading)?;
        for _ in 0..AGAIN {
            let Some(found) = self.task_in_one_conversation(&acting, &read, pick).await? else {
                return Ok(None);
            };
            if let Some(said) =
                (self.messages_in_pieces(&acting, &found.reads, &found.readers)).await?
            {
                let mut said_at = BTreeMap::new();
                let mut messages = Vec::with_capacity(said.len());
                for (message, at) in said {
                    said_at.extend(message.id.clone().map(|id| (id, at)));
                    messages.push(message);
                }
                let with = TaskWithMessages {
                    task: found.task,
                    messages,
                    at: found.at,
                    positions: found.positions,
                    said_at,
                    taken_on: found.taken_on,
                };
                return Ok(Some((with, found.listen)));
            }
        }
        Err(overtaken())
    }

    /// Reads each task of `ids` as [`Machine::task_with_messages`] reads one, made by the principal
    /// named `principal` as the seat `read` is made as, whatever `read` names: the tasks side by
    /// side at one head, in one read of the store, and their messages after them in pieces of at
    /// most a hundred, as many tasks' as fill each, so that a page of tasks costs the store a few
    /// reads, never a few for each task. It writes nothing. Each in the order of `ids`, none in the
    /// place of one the read shows no such task of.
    ///
    /// # Errors
    ///
    /// As [`Machine::task_with_messages`].
    pub async fn tasks_with_messages(
        &self,
        principal: &Text,
        read: &wire::Read,
        ids: &[Text],
        newest: usize,
    ) -> Result<Vec<Option<TaskWithMessages>>, Failed> {
        let Some(first) = ids.first() else {
            return Ok(Vec::new());
        };
        let of = Named::Task(Id(first.as_str().to_owned()));
        let (acting, reading) = reading(&self.setting.space, principal, read, of)?;
        let read = as_a_seat(reading)?;
        let reads: Vec<Read> = (ids.iter())
            .map(|id| Read {
                of: Named::Task(Id(id.as_str().to_owned())),
                ..read.clone()
            })
            .collect();
        for _ in 0..AGAIN {
            let found = self.tasks_in_one_conversation(&acting, &reads, Pick::Newest(newest));
            let found = found.await?;
            let all: Vec<Read> = (found.iter().flatten())
                .flat_map(|found| found.reads.iter().cloned())
                .collect();
            let Some(readers) = found.iter().flatten().next().map(|found| &found.readers) else {
                return Ok(found.iter().map(|_| None).collect());
            };
            let Some(said) = self.messages_in_pieces(&acting, &all, readers).await? else {
                continue;
            };
            let mut said: BTreeMap<Text, (MessageSeen, Natural)> = (said.into_iter())
                .filter_map(|(message, at)| Some((message.id.clone()?, (message, at))))
                .collect();
            return Ok((found.into_iter())
                .map(|found| found.map(|found| with_messages(found, &mut said)))
                .collect());
        }
        Err(overtaken())
    }

    /// Reads each task of `reads` as the one-task read reads one, side by side
    /// in one conversation, made again from the time where the head moves under it.
    async fn tasks_in_one_conversation(
        &self,
        acting: &Principal,
        reads: &[Read],
        pick: Pick,
    ) -> Result<Vec<Option<Found>>, Failed> {
        for _ in 0..AGAIN {
            match self.tasks_at_one_head(acting, reads, pick).await {
                Ok(found) => return Ok(found),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Reads the task of `read` as [`Machine::task_with_messages`] does, with the ids of the
    /// messages it reads of it, made again from the time where the head moves under it.
    async fn task_in_one_conversation(
        &self,
        acting: &Principal,
        read: &Read,
        pick: Pick,
    ) -> Result<Option<Found>, Failed> {
        let found = self.tasks_in_one_conversation(acting, std::slice::from_ref(read), pick);
        Ok(found.await?.into_iter().next().flatten())
    }

    /// Reads each task of `reads`, made as `acting`, side by side at one head, as
    /// a read of one task with its messages reads it, in that order: the tasks in one read of the store,
    /// and the last message that joined each that an answer ended in one more.
    async fn tasks_at_one_head(
        &self,
        acting: &Principal,
        reads: &[Read],
        pick: Pick,
    ) -> Result<Vec<Option<Found>>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let (found, readers) = self.read_each(reads, &mut asking).await?;
        let last: Vec<Id> = (found.iter())
            .filter_map(|found| match found {
                Ok((Shown::Task { task, .. }, _)) => ending::answered_among(task).last().cloned(),
                Ok(_) | Err(_) => None,
            })
            .collect();
        self.kept_rows(&mut asking, &last).await?;
        let mut each = Vec::with_capacity(found.len());
        for (found, read) in found.into_iter().zip(reads) {
            let shown = match found {
                Ok((shown, _)) => shown,
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => {
                    each.push(None);
                    continue;
                }
                Err(stopped) => return Err(Halt::Failed(stopped)),
            };
            each.push(
                self.found(&mut asking, &shown, read, pick, &readers)
                    .await?,
            );
        }
        Ok(each)
    }

    /// The task `shown` shows, read by `read` in the conversation `asking` reads at, its answer
    /// named, with the ids of the messages to read; none where it shows no task.
    async fn found(
        &self,
        asking: &mut Asking<'_>,
        shown: &Shown,
        read: &Read,
        pick: Pick,
        readers: &Readers,
    ) -> Result<Option<Found>, Halt> {
        let (Shown::Task { task: found, .. }, Some(Seen::Task(mut seen))) =
            (shown, seen(shown, None)?)
        else {
            return Ok(None);
        };
        let among = ending::answered_among(found);
        let answer = if among.is_empty() {
            None
        } else {
            Some(self.answer_in(asking, found, among).await?)
        };
        seen.answer = answer.as_ref().map(|id| text(&id.0)).transpose()?;
        seen.custodies = self.custodies_in(asking, found).await?;
        let reads = (picked(found, answer.as_ref(), pick).into_iter())
            .map(|id| Read {
                of: Named::Message(id),
                ..read.clone()
            })
            .collect();
        let (_, head) = asking
            .pinned
            .ok_or_else(|| Halt::fault("a read of a task pinned no head".to_owned()))?;
        let positions = (task::history(found).positions.iter())
            .map(|noted| (Natural::from(noted.at.0), position_seen(noted.position)))
            .collect();
        let reading = readers.holds();
        let listen = std::iter::once(task::id(found).clone())
            .chain(task::custody(found).map(|custody| custody.source.clone()))
            .chain(reading)
            .collect();
        let taken_on = match found {
            Task::Waiting(waiting) => waiting.taken_on,
            Task::Taken(taken) => taken.taken_on,
            Task::Working(working) => Some(working.taken_on),
            Task::Closed(closed) => closed.taken_on,
            Task::Gated(_) => None,
        };
        Ok(Some(Found {
            task: seen,
            at: Natural::from(head.revision.0),
            positions,
            taken_on: taken_on.map(|at| Natural::from(at.0)),
            listen,
            reads,
            readers: readers.clone(),
        }))
    }

    /// Reads the messages of `reads`, in pieces of at most [`PIECE`], each made again from the
    /// time where the head moves under it: each as a read of it shows it, in their order. None
    /// where a piece finds its reader other than the task's read found it, for the whole to be read
    /// again.
    async fn messages_in_pieces(
        &self,
        acting: &Principal,
        reads: &[Read],
        readers: &Readers,
    ) -> Result<Option<Vec<(MessageSeen, Natural)>>, Failed> {
        let mut messages = Vec::with_capacity(reads.len());
        for piece in reads.chunks(PIECE) {
            let mut read = None;
            for _ in 0..AGAIN {
                match self.piece_at_one_head(acting, piece, readers).await {
                    Ok(told) => {
                        read = Some(told);
                        break;
                    }
                    Err(Halt::Moved) => {}
                    Err(Halt::Failed(failed)) => return Err(failed),
                }
            }
            match read.ok_or_else(overtaken)? {
                Some(told) => messages.extend(told),
                None => return Ok(None),
            }
        }
        Ok(Some(messages))
    }

    /// Reads the messages of `piece` side by side at one head, each as a read of it shows it, with
    /// what it says; none where the conversation finds its reader other than `readers`.
    async fn piece_at_one_head(
        &self,
        acting: &Principal,
        piece: &[Read],
        readers: &Readers,
    ) -> Result<Option<Vec<(MessageSeen, Natural)>>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let (said, found) = self.read_each(piece, &mut asking).await?;
        if !found.as_before(readers) {
            return Ok(None);
        }
        let mut shown = Vec::with_capacity(piece.len());
        for said in said {
            match said {
                Ok((Shown::Message(message), told)) => {
                    if let Some(seen) = message_seen(&message, told.as_ref(), Viewed::Read)? {
                        shown.push((message, seen));
                    }
                }
                Ok(_) => {}
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => {}
                Err(stopped) => return Err(Halt::Failed(stopped)),
            }
        }
        let acts: Vec<Id> = (shown.iter())
            .map(|(message, _)| message.envelope.source.act.clone())
            .collect();
        self.recorded_under(&mut asking, &acts).await?;
        let mut messages = Vec::with_capacity(shown.len());
        for (message, seen) in shown {
            let Some(entry) = self.own_entry(&mut asking, &message).await? else {
                return Err(Halt::fault(format!(
                    "the message `{}` names no entry of an act under its source",
                    message.id.0
                )));
            };
            messages.push((seen, Natural::from(entry.revision.0)));
        }
        Ok(Some(messages))
    }
}

/// A task read at one head, as a read with its messages reads it first.
struct Found {
    /// The task, as a read of it shows it, its answer named.
    task: TaskSeen,
    /// The revision of the head it was read at.
    at: Natural,
    /// What it read as after each step that changed that.
    positions: Vec<(Natural, Position)>,
    /// When its seat first took it on, where it has, open or ended.
    taken_on: Option<Natural>,
    /// The facts an entry names where it changes the task or its reader's sight of it: the task, its
    /// custody's hold, and the holds its reader reads as its seat by.
    listen: Vec<Id>,
    /// The reads of the messages to read of it, in their order.
    reads: Vec<Read>,
    /// Who its reader was found to be.
    readers: Readers,
}

/// Returns the ids of the messages of `found` a read with its messages reads, in the order they
/// came: the one that opened it, then each that joined it that `pick` says, and `answer`, where it
/// ended it, wherever it joined.
fn picked(found: &Task, answer: Option<&Id>, pick: Pick) -> Vec<Id> {
    let joined = &task::history(found).joined;
    let from = match pick {
        Pick::Newest(newest) => joined.len().saturating_sub(newest),
        Pick::After(placed) => placed,
    };
    std::iter::once(task::message(found).clone())
        .chain(
            (joined.iter().enumerate())
                .filter(|(n, id)| *n >= from || Some(*id) == answer)
                .map(|(_, id)| id.clone()),
        )
        .collect()
}

/// Returns the task `found` with each of its messages that `said` holds, taken out of it, in the
/// order `found` reads them.
fn with_messages(
    found: Found,
    said: &mut BTreeMap<Text, (MessageSeen, Natural)>,
) -> TaskWithMessages {
    let mut said_at = BTreeMap::new();
    let mut messages = Vec::with_capacity(found.reads.len());
    for read in &found.reads {
        let Named::Message(id) = &read.of else {
            continue;
        };
        let Some((message, at)) = Text::new(&id.0).ok().and_then(|id| said.remove(&id)) else {
            continue;
        };
        said_at.extend(message.id.clone().map(|id| (id, at)));
        messages.push(message);
    }
    TaskWithMessages {
        task: found.task,
        messages,
        at: found.at,
        positions: found.positions,
        said_at,
        taken_on: found.taken_on,
    }
}

/// Returns the read `reading` is, where it is made as a seat.
///
/// # Errors
///
/// Not built, for one made as the scope's owner, who is shown no message.
fn as_a_seat(reading: Reading) -> Result<Read, Failed> {
    match reading {
        Reading::Seat(read) => Ok(read),
        Reading::Owner(_) => Err(Failed::NotBuilt(
            "a task is read with its messages as a seat: the scope's owner is shown no message"
                .to_owned(),
        )),
    }
}
