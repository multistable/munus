// SPDX-License-Identifier: Apache-2.0
//! A read made through the store (§8.3): a conversation with the kernel's `Project`, at one head,
//! as `acting`, which commits nothing; a read made as the scope's owner, with its `OwnerProject`.
//!
//! What a message says is content, which the kernel never holds: the store keeps it apart, with
//! the own entry of the act that made the message (`kernel::acts::keyed`). A reader is given it only where the projection
//! shows the reader the message and says it reads it at the grade of content
//! (`kernel::project::grade`; §8.1, step 3), so a reader the projection shows nothing learns
//! nothing of it. The name the message's author gave its conversation is kept in the same entry
//! (`kernel::acts`) and read with the content, so whoever is given one is given the other. It is
//! read at the conversation's head, after the projection, at the place of that entry; a head that
//! moved between them makes the read again. Several reads may be made side by side in one
//! conversation, at one head ([`Machine::read_each`]): their projections together, then what the
//! messages they show say, in one read of the store's contents. A pull's shown tasks are read so,
//! each as the puller, then their messages with what each says (§4.6; §8.4, rule 1). A gated act,
//! which the projection shows its author alone, is given what its act carried in the same way (§5).

use std::collections::BTreeMap;

use kernel::project::owner::{OwnerProject, OwnerRead};
use kernel::project::{self, Project, Read, Reader, Seen, Thing};
use kernel::saying::task;
use kernel::shape::act::Gated;
use kernel::shape::ledger::{Bookmark, Entry, Id, Name};
use kernel::shape::machine::Grade;
use kernel::shape::parties::{Attributes, Author, Capacity, Chain, Credential, Principal};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use kernel::shape::task::Task;
use store::{Anchor, Beside, Ledger};

use crate::converse::{AGAIN, Asking, Conversed, Ended, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};

/// The most messages, or tasks a pull shows, read in one conversation: a read of more is made in
/// pieces of this many, each at one head, so that a head moved by a write anywhere in the space
/// makes one piece again and not the whole. Read in one conversation on the embedded store, a task
/// of 1,000 messages read while the space was written to thirty times a second ran out of its tries
/// nine times in ten; in pieces of this many, never, on Postgres or the embedded store, for about
/// 15 ms more of a quiet read on Postgres, the pieces' own reads.
pub(crate) const PIECE: usize = 100;

/// Who a conversation found its readers to be, at its head: the principal each credential names,
/// and each chain from a principal to the seat it reads as. A projection decides whom it shows a
/// fact by these and by the fact alone (§8.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Readers {
    /// The principal each credential named, with its attributes.
    pub(crate) principals: BTreeMap<Credential, (Principal, Attributes)>,
    /// Each chain from a principal to a seat, in a capacity or none.
    pub(crate) chains: BTreeMap<(Principal, Seat, Option<Capacity>), Option<Chain>>,
}

impl Readers {
    /// Returns the holds each chain it found reads by: its registration and its binding, where
    /// it has one, whose end ends its reader's sight (§8.3).
    pub(crate) fn holds(&self) -> impl Iterator<Item = Id> + '_ {
        (self.chains.values().flatten()).flat_map(|chain| {
            std::iter::once(chain.registration.id.clone())
                .chain(chain.binding.as_ref().map(|binding| binding.id.clone()))
        })
    }

    /// Returns whether every reader `self` found is as `before` found it, so that a projection
    /// decided at either head shows an unchanged fact alike.
    pub(crate) fn as_before(&self, before: &Self) -> bool {
        (self.principals.iter()).all(|(key, value)| before.principals.get(key) == Some(value))
            && (self.chains.iter()).all(|(key, value)| before.chains.get(key) == Some(value))
    }
}

/// What a message says to a reader at the grade of content (§8.3), and the name its author gave the
/// conversation it is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    /// What it says: the content its act carried, as the store keeps it.
    pub content: Vec<u8>,
    /// The name its author gave its conversation, where it gave one.
    pub context: Option<Name>,
}

/// A task a pull shows, with its message as the puller reads it, and what the message says where
/// the puller reads it at the grade of content (§4.6, §8.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The task.
    pub task: Id,
    /// The message it is the copy of, as the projection shows it to the puller.
    pub message: Message,
    /// What the message says; none where the puller reads the message below the grade of content.
    pub told: Option<Told>,
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads `read` as `acting`, at the space's head when it is read, and commits nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where the kernel stops at a check it has not built, asks only
    /// what the machine has not built, or the store reads at another era than the anchor's; a
    /// fault, where its answers do not fit together; and the store's error, where a call fails,
    /// and its `unavailable` where the head moves under 64 reads in a row. A read the head moved
    /// under is made again from the time.
    pub async fn read(&self, acting: &Principal, read: &Read) -> Result<Seen, Failed> {
        Ok(self.projected(acting, read, Fill::Nothing).await?.0)
    }

    /// Reads `read`, made as the scope's owner, as `acting`, at the space's head when it is read,
    /// through the kernel's `OwnerProject`, and commits nothing (§4.6, §8.3).
    ///
    /// # Errors
    ///
    /// As [`Machine::read`].
    pub async fn read_as_owner(
        &self,
        acting: &Principal,
        read: &OwnerRead,
    ) -> Result<Seen, Failed> {
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            match self
                .converse::<OwnerProject>(read, acting, &UNASSERTED, now)
                .await
            {
                Ok(Conversed::Gave { output, .. }) => return Ok(output),
                Ok(Conversed::Stopped(what)) => return Err(Failed::NotBuilt(what)),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Reads, as `acting`, what the message `read` names says: the content its act carried, where
    /// the projection shows `read`'s reader the message at the grade of content; none where it
    /// shows it the message at a lower grade, no message has the id, or `read` names no message.
    /// It commits nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::read`], a reader the projection shows nothing among them; and a fault, where
    /// no entry made the message or the store keeps no content at that entry's place.
    pub async fn content(
        &self,
        acting: &Principal,
        read: &Read,
    ) -> Result<Option<Vec<u8>>, Failed> {
        Ok((self.told(acting, read).await?.1).map(|told| told.content))
    }

    /// Reads `read` as `acting`, with what a message it names says as [`Machine::content`] gives
    /// it, and the name of its conversation, all at one head.
    ///
    /// # Errors
    ///
    /// As [`Machine::content`].
    pub(crate) async fn told(
        &self,
        acting: &Principal,
        read: &Read,
    ) -> Result<(Seen, Option<Told>), Failed> {
        self.projected(acting, read, Fill::Content).await
    }

    /// Reads, as `acting` reading as `reader`, each task of `tasks` a pull shows, in their order:
    /// in pieces of at most a hundred tasks, each piece at one head, the tasks side by side, then
    /// their messages, with what each says where the projection shows it at the grade of content
    /// (§4.6). A head that moves under a piece makes that piece again, and no other. It commits
    /// nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::content`], for the tasks and for their messages, its `unavailable` where the
    /// head moves under one piece 64 times in a row; and a fault, where a task of `tasks` reads as
    /// no task, or its message as no message.
    pub async fn read_shown(
        &self,
        acting: &Principal,
        reader: &Reader,
        tasks: &[Id],
    ) -> Result<Vec<Shown>, Failed> {
        let mut shown = Vec::with_capacity(tasks.len());
        for piece in tasks.chunks(PIECE) {
            shown.extend(self.shown_in_a_piece(acting, reader, piece).await?);
        }
        Ok(shown)
    }

    /// Reads what [`Machine::read_shown`] reads of the tasks of one piece, at one head, made again
    /// from the time where the head moves under it.
    async fn shown_in_a_piece(
        &self,
        acting: &Principal,
        reader: &Reader,
        tasks: &[Id],
    ) -> Result<Vec<Shown>, Failed> {
        for _ in 0..AGAIN {
            match self.shown_at_one_head(acting, reader, tasks).await {
                Ok(shown) => return Ok(shown),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Reads what [`Machine::read_shown`] reads, at one head.
    async fn shown_at_one_head(
        &self,
        acting: &Principal,
        reader: &Reader,
        tasks: &[Id],
    ) -> Result<Vec<Shown>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let as_reader = |of| Read {
            reader: reader.clone(),
            of,
        };
        let reads: Vec<Read> = (tasks.iter())
            .map(|id| as_reader(Thing::Task(id.clone())))
            .collect();
        let mut messages = Vec::with_capacity(tasks.len());
        let (found, _) = self.read_each(&reads, &mut asking).await?;
        for (id, found) in tasks.iter().zip(found) {
            let (found, _) = found.map_err(|what| Halt::Failed(Failed::NotBuilt(what)))?;
            messages.push(as_reader(Thing::Message(message_id(id, &found)?)));
        }
        let mut shown = Vec::with_capacity(tasks.len());
        let (said, _) = self.read_each(&messages, &mut asking).await?;
        for (id, said) in tasks.iter().zip(said) {
            let (seen, told) = said.map_err(|what| Halt::Failed(Failed::NotBuilt(what)))?;
            shown.push(Shown {
                task: id.clone(),
                message: message(id, &seen)?,
                told,
            });
        }
        Ok(shown)
    }

    /// Reads each of `reads` side by side in the conversation `asking` reads at, as its acting
    /// principal, through the kernel's `Project`, with what a message each shows says where it
    /// shows one at the grade of content, the contents in one read: for each, what the projection
    /// shows, or the words of the check it stopped at; and who the conversation found its readers
    /// to be. It commits nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::content`], but for a projection that stops, which is its read's own.
    pub(crate) async fn read_each(
        &self,
        reads: &[Read],
        asking: &mut Asking<'_>,
    ) -> Result<(Vec<Result<(Seen, Option<Told>), String>>, Readers), Halt> {
        let (ended, known) = self.rounds_each::<Project>(reads, asking).await?;
        let readers = Readers {
            principals: known.principal,
            chains: known.chain,
        };
        let shown: Vec<&Seen> = (ended.iter())
            .filter_map(|end| match end {
                Ended::Gave(seen) => Some(seen),
                Ended::Stopped(_) => None,
            })
            .collect();
        let mut said = self.said_each(&shown, asking).await?.into_iter();
        let each = (ended.into_iter())
            .map(|end| match end {
                Ended::Gave(seen) => Ok((seen, said.next().flatten())),
                Ended::Stopped(what) => Err(what),
            })
            .collect();
        Ok((each, readers))
    }

    /// Reads `read` as `acting`, and fills what `fill` names at the same head.
    async fn projected(
        &self,
        acting: &Principal,
        read: &Read,
        fill: Fill,
    ) -> Result<(Seen, Option<Told>), Failed> {
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            let filled = match self
                .converse::<Project>(read, acting, &UNASSERTED, now)
                .await
            {
                Ok(Conversed::Gave {
                    output, mut asking, ..
                }) => match fill {
                    Fill::Nothing => Ok((output, None)),
                    Fill::Content => {
                        (self.said(&output, &mut asking).await).map(|told| (output, told))
                    }
                },
                Ok(Conversed::Stopped(what)) => return Err(Failed::NotBuilt(what)),
                Err(halt) => Err(halt),
            };
            match filled {
                Ok(filled) => return Ok(filled),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// What the message `seen` shows says, read at the conversation's head, where the projection
    /// shows it at the grade of content: the content kept with the entry that made it, and the name
    /// of its conversation, which that entry keeps. None for anything else.
    async fn said(&self, seen: &Seen, asking: &mut Asking<'_>) -> Result<Option<Told>, Halt> {
        Ok(self.said_each(&[seen], asking).await?.pop().flatten())
    }

    /// What each message of `seen` shows says, as [`Machine::said`] reads one, in that order: the
    /// entries that made them read in one read, and their contents in one more, where any is read
    /// at the grade of content; none for anything else.
    async fn said_each(
        &self,
        seen: &[&Seen],
        asking: &mut Asking<'_>,
    ) -> Result<Vec<Option<Told>>, Halt> {
        let messages: Vec<Option<Saying<'_>>> = seen.iter().map(|one| saying(one)).collect();
        let acts: Vec<Id> = (messages.iter().flatten())
            .map(|said| said.act.clone())
            .collect();
        self.recorded_under(asking, &acts).await?;
        let mut at = Vec::with_capacity(acts.len());
        let mut names = Vec::with_capacity(acts.len());
        for said in messages.iter().flatten() {
            let Some(entry) = self.own_entry_of(asking, said.author, said.act).await? else {
                return Err(Halt::fault(format!(
                    "the {} `{}` names no entry of an act under its source",
                    said.what, said.id.0
                )));
            };
            at.push(Bookmark {
                generation: entry.generation,
                revision: entry.revision,
            });
            names.push(context(&entry));
        }
        if at.is_empty() {
            return Ok(vec![None; seen.len()]);
        }
        let kept = self.store.contents(&self.setting.space, &at).await?;
        asking.pin(kept.era, kept.head)?;
        let mut kept = kept.contents.into_iter().zip(names);
        let mut said = Vec::with_capacity(seen.len());
        for message in messages {
            let Some(message) = message else {
                said.push(None);
                continue;
            };
            match kept.next() {
                Some((Some(content), name)) => said.push(Some(Told {
                    content,
                    context: name,
                })),
                Some((None, _)) | None => {
                    return Err(Halt::fault(format!(
                        "the store keeps no content with the entry of the act that made the {} \
                         `{}`",
                        message.what, message.id.0
                    )));
                }
            }
        }
        Ok(said)
    }
}

/// Returns the name the author of `entry`'s act gave its conversation, where it gave one.
pub(crate) fn context(entry: &Entry) -> Option<Name> {
    crate::spell::of_entry(entry).context
}

#[cfg(test)]
pub(crate) mod tests;

/// What a read fills beside what the projection shows.
#[derive(Clone, Copy, Debug)]
enum Fill {
    /// Nothing.
    Nothing,
    /// What a message says, where it is read at the grade of content.
    Content,
}

/// What a read showed, of the two things a pull's showing reads.
enum Shows<'a> {
    /// A task.
    Task(&'a Task),
    /// A message.
    Message(&'a Message),
    /// Anything else.
    Else,
}

/// Returns what `seen` shows, of a task and a message.
const fn shows(seen: &Seen) -> Shows<'_> {
    match seen {
        Seen::Task { task, .. } => Shows::Task(task),
        Seen::Message(message) => Shows::Message(message),
        Seen::Set(_)
        | Seen::Gated(_)
        | Seen::Turn { .. }
        | Seen::Budget(_)
        | Seen::Head(_)
        | Seen::Seat { .. }
        | Seen::Hold { .. }
        | Seen::Door { .. }
        | Seen::Wakes(_)
        | Seen::Nothing => Shows::Else,
    }
}

/// What `seen` shows that its reader is given what its act said, where it shows one: a message the
/// projection shows at the grade of content, as the kernel says its reader reads it (§8.3), and a
/// gated act, which the projection shows its author alone (§5); with the author and the id of the
/// act that made it, and its id.
fn saying(seen: &Seen) -> Option<Saying<'_>> {
    if let Seen::Gated(gated) = seen {
        let act = match gated {
            Gated::Waiting(at) => &at.act,
            Gated::Passed(at) => &at.act,
            Gated::Ended(at) => &at.act,
        };
        let (author, id) = (
            kernel::time::gated::author(gated),
            kernel::time::gated::id(gated),
        );
        return Some(Saying {
            what: "gated act",
            id,
            author,
            act,
        });
    }
    match shows(seen) {
        Shows::Message(message) => match project::grade(message) {
            Grade::Content => Some(Saying {
                what: "message",
                id: &message.id,
                author: &message.envelope.source.author,
                act: &message.envelope.source.act,
            }),
            Grade::Existence | Grade::Envelope => None,
        },
        Shows::Task(_) | Shows::Else => None,
    }
}

/// A fact a read shows that its reader is given what its act said, and that act.
struct Saying<'a> {
    /// Its kind, in a fault's words.
    what: &'static str,
    /// Its id.
    id: &'a Id,
    /// Its act's author.
    author: &'a Author,
    /// Its act's id.
    act: &'a Id,
}

/// The id of the message of the task `id`, as `found` shows the task.
fn message_id(id: &Id, found: &Seen) -> Result<Id, Failed> {
    match shows(found) {
        Shows::Task(found) => Ok(task::message(found).clone()),
        Shows::Message(_) | Shows::Else => Err(Failed::Fault(format!(
            "the task `{}` a pull shows reads as no task",
            id.0
        ))),
    }
}

/// The message of the task `id`, as `seen` shows it.
fn message(id: &Id, seen: &Seen) -> Result<Message, Failed> {
    match shows(seen) {
        Shows::Message(message) => Ok(message.clone()),
        Shows::Task(_) | Shows::Else => Err(Failed::Fault(format!(
            "the message of the task `{}` a pull shows reads as no message",
            id.0
        ))),
    }
}
