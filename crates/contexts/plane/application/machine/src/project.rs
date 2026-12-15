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
//! read at the conversation's head, after the projection, at the place of
//! that entry; a head that moved between them makes the read again. A pull's shown tasks are read
//! the same way, each as the puller, with its message and what the message says (§4.6; §8.4,
//! rule 1).

use kernel::project::owner::{OwnerProject, OwnerRead};
use kernel::project::{self, Project, Read, Reader, Seen, Thing};
use kernel::saying::task;
use kernel::shape::envelope::Said;
use kernel::shape::ledger::{Bookmark, Entry, Id, Name};
use kernel::shape::machine::Grade;
use kernel::shape::parties::Principal;
use kernel::shape::saying::Message;
use kernel::shape::task::Task;
use store::{Anchor, Beside, Ledger};

use crate::converse::{AGAIN, Asking, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};

/// The name of the field in which a send's entry keeps the name its author gave the conversation.
const CONTEXT: &str = "context";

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
    /// the task, then its message, then what the message says where the projection shows the
    /// message at the grade of content (§4.6). It commits nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::content`], for the task and for its message; and a fault, where a task of
    /// `tasks` reads as no task, or its message as no message.
    pub async fn read_shown(
        &self,
        acting: &Principal,
        reader: &Reader,
        tasks: &[Id],
    ) -> Result<Vec<Shown>, Failed> {
        let as_reader = |of| Read {
            reader: reader.clone(),
            of,
        };
        let mut shown = Vec::new();
        for id in tasks {
            let found = self
                .read(acting, &as_reader(Thing::Task(id.clone())))
                .await?;
            let read = as_reader(Thing::Message(message_id(id, &found)?));
            let (seen, told) = self.told(acting, &read).await?;
            shown.push(Shown {
                task: id.clone(),
                message: message(id, &seen)?,
                told,
            });
        }
        Ok(shown)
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
        let Some(message) = at_content(seen) else {
            return Ok(None);
        };
        let Some(entry) = self.own_entry(asking, message).await? else {
            return Err(Halt::fault(format!(
                "the message `{}` names no entry of an act under its source",
                message.id.0
            )));
        };
        let at = Bookmark {
            generation: entry.generation,
            revision: entry.revision,
        };
        let kept = self.store.content(&self.setting.space, at).await?;
        asking.pin(kept.era, kept.head)?;
        match kept.content {
            Some(content) => Ok(Some(Told {
                content,
                context: context(&entry),
            })),
            None => Err(Halt::fault(format!(
                "the store keeps no content with the entry of the act that made the message `{}`",
                message.id.0
            ))),
        }
    }
}

/// Returns the name the author of `entry`'s act gave its conversation, where it gave one.
fn context(entry: &Entry) -> Option<Name> {
    (entry.declared.fields.iter()).find_map(|(field, said)| match said {
        Said::Name(name) if field.0 == CONTEXT => Some(name.clone()),
        Said::Name(_)
        | Said::Seat(_)
        | Said::Seats(_)
        | Said::Digest(_)
        | Said::Number(_)
        | Said::Waits(_)
        | Said::Lines(_) => None,
    })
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

/// The message `seen` shows at the grade of content, where it shows one so (§8.3): a message the
/// projection shows, at the grade the kernel says its reader reads it.
const fn at_content(seen: &Seen) -> Option<&Message> {
    match shows(seen) {
        Shows::Message(message) => match project::grade(message) {
            Grade::Content => Some(message),
            Grade::Existence | Grade::Envelope => None,
        },
        Shows::Task(_) | Shows::Else => None,
    }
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
