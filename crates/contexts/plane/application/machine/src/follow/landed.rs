// SPDX-License-Identifier: Apache-2.0
//! Telling what lands in a space, one entry at a time in the ledger's order, for a host's log:
//! what the store has committed, read from the feed the waits' follower reads, and never from the
//! path of the call that made it, so that an act is told only once it is kept, however slow
//! whoever is told is.
//!
//! [`tell`] keeps a place of its own, [`Through`], apart from the waits' follower, whose place a
//! failure forgets: a wait then reads again, but an entry between would never be told. Its place
//! moves past an entry in the same poll that tells it, so a failure, or a host that drops the loop
//! and reads on once more, leaves no entry out and tells none twice. It is kept in memory alone and
//! begins at the space's head ([`Machine::present`]), so a machine made anew tells nothing that
//! landed before it; a feed whose place is too old, as after a restore, begins at the head again.
//!
//! The feed doesn't say which machine landed an entry, so where several serve one space each tells
//! every entry that lands while it runs.

use std::future::Future;
use std::sync::{Mutex, PoisonError};

use kernel::saying::task;
use kernel::shape::act::Act;
use kernel::shape::ledger::{Bookmark, Entry, Fact, Id, Time};
use kernel::shape::machine::Reaction;
use kernel::shape::saying::Message;
use kernel::shape::task::{Closed, Task};
use store::{Anchor, Beside, By, Followers, Ledger};

use super::{EVERY, after};
use crate::machine::{Failed, Machine};
use crate::speak::{self, Landed};
use crate::spell;

/// The place of the last entry told, from which [`tell`] reads on.
#[derive(Debug)]
pub struct Through(Mutex<Bookmark>);

impl Through {
    /// Returns the place.
    fn at(&self) -> Bookmark {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Moves the place to `at`.
    fn moved(&self, at: Bookmark) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = at;
    }
}

/// Tells `said` each entry that lands in the space `machine` serves after `through`, in the
/// ledger's order, for as long as its caller polls it: it reads the feed on, then waits for what
/// `landed` gives, which returns once a step may have landed or the store's time has reached the
/// time it is given, at most [`EVERY`] away. It writes nothing.
///
/// # Errors
///
/// As [`Machine::tell_on`], with that failure; `through` then stands at the last entry told, so that
/// a call again tells the next.
pub async fn tell<S, A, W>(
    machine: &Machine<S, A>,
    landed: impl Fn(Time) -> W,
    through: &Through,
    mut said: impl FnMut(Landed),
) -> Failed
where
    S: Ledger + Beside + Followers,
    A: Anchor,
    W: Future<Output = ()>,
{
    loop {
        if let Err(failed) = machine.tell_on(through, &mut said).await {
            return failed;
        }
        match machine.store.time().await {
            Ok(now) => landed(Time(now.0.saturating_add(EVERY.0))).await,
            Err(error) => return Failed::Store(error),
        }
    }
}

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Returns the place of the space's head, after which [`tell`] tells what lands.
    ///
    /// # Errors
    ///
    /// The failure of the store's read.
    pub async fn present(&self) -> Result<Through, Failed> {
        Ok(Through(Mutex::new(self.newest().await?)))
    }

    /// Tells `said` each entry the feed gives after `through`, in the ledger's order, until it gives
    /// no more, `through` moved past each as it is told. A place too old for the feed is moved to
    /// the head, and what landed between is not told.
    ///
    /// # Errors
    ///
    /// Where a call of the store fails, or an entry of the feed or a fact it names does not read
    /// back, or the feed gives an entry that is not after the one before it.
    pub async fn tell_on(
        &self,
        through: &Through,
        said: &mut impl FnMut(Landed),
    ) -> Result<(), Failed> {
        loop {
            let Some(fed) = self.fed(through.at()).await? else {
                through.moved(self.newest().await?);
                return Ok(());
            };
            if fed.is_empty() {
                return Ok(());
            }
            for one in &fed {
                let entry = after(through.at(), one)?;
                let named = self.named_by(&entry).await?;
                let joined = self.joined_by(&entry, &named).await?;
                let landed = speak::landed::landed(
                    &entry,
                    on(&named),
                    joined.as_ref(),
                    &ended_by(&entry, &named),
                );
                said(landed?);
                through.moved(one.at);
            }
        }
    }

    /// Returns each fact `entry`'s effects name that the store holds, with its id, in their order,
    /// read in one call; none, with no read, where they name none.
    async fn named_by(&self, entry: &Entry) -> Result<Vec<(Id, Fact)>, Failed> {
        if entry.effects.is_empty() {
            return Ok(Vec::new());
        }
        self.facts_by(
            entry
                .effects
                .iter()
                .map(|effect| effect.fact.clone())
                .collect(),
        )
        .await
    }

    /// Returns the message by which `entry`, which names `named`, joined a task, where it is a send
    /// whose entry names the task alone (§4.3), found by its act and its author, since an act's id
    /// is its author's: the last message to join, which is the entry's where it is told at once,
    /// then the others, read in one call, as the kernel reads them again for a send made again;
    /// none for any other entry.
    async fn joined_by(
        &self,
        entry: &Entry,
        named: &[(Id, Fact)],
    ) -> Result<Option<Message>, Failed> {
        let (Act::Send, [(_, Fact::Task(task))]) = (entry.act, named) else {
            return Ok(None);
        };
        let Some((last, before)) = task::history(task).joined.split_last() else {
            return Ok(None);
        };
        for ids in [std::slice::from_ref(last), before] {
            if ids.is_empty() {
                continue;
            }
            for (_, fact) in self.facts_by(ids.to_vec()).await? {
                if let Fact::Message(message) = fact
                    && message.envelope.source.act == entry.id
                    && message.envelope.source.author == entry.author
                {
                    return Ok(Some(message));
                }
            }
        }
        Ok(None)
    }

    /// Returns each fact of `ids` the store holds, with its id, in the order of `ids`.
    async fn facts_by(&self, ids: Vec<Id>) -> Result<Vec<(Id, Fact)>, Failed> {
        let read = (self.store)
            .read(&self.setting.space, By::Facts(ids.clone()))
            .await
            .map_err(Failed::Store)?;
        (ids.iter())
            .filter_map(|id| read.rows.iter().find(|row| row.id == *id))
            .map(|row| {
                let fact = spell::read_fact(&row.written).map_err(|unread| Failed::Fault(unread.0));
                fact.map(|fact| (row.id.clone(), fact))
            })
            .collect()
    }
}

/// Returns the task an entry whose effects name `named` is on: the one task among them, where they
/// name one; none where they name none or several.
fn on(named: &[(Id, Fact)]) -> Option<&Id> {
    let tasks: Vec<&Id> = (named.iter())
        .filter_map(|(id, fact)| matches!(fact, Fact::Task(_)).then_some(id))
        .collect();
    match tasks.as_slice() {
        [task] => Some(task),
        [] | [_, _, ..] => None,
    }
}

/// Returns each task an entry whose effects name `named` ended, in the order it names them, as it
/// was closed (§4.5): where the entry is the plane's `end`, or a refusal or a cancel, which ends a
/// task by itself, with no `end` after it. An act on a task that had ended, as an answer that came
/// late, ends none.
fn ended_by(entry: &Entry, named: &[(Id, Fact)]) -> Vec<Closed> {
    if !matches!(
        entry.act,
        Act::Refuse | Act::Cancel | Act::Reaction(Reaction::End)
    ) {
        return Vec::new();
    }
    let closed = named.iter().filter_map(|(_, fact)| {
        if let Fact::Task(Task::Closed(closed)) = fact {
            Some(closed.clone())
        } else {
            None
        }
    });
    closed.collect()
}
