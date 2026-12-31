// SPDX-License-Identifier: Apache-2.0
//! The answers about turns (§4.5, §4.6, §10), each a read of the store's turns at the
//! conversation's head, read back from their spelling: a turn by its key; the turns that fetched a
//! task since it was last offered again, after the place of the entry the kernel names for it
//! (`admit::pull::offered_again`); and a turn a registration has open at a seat, one of them where
//! it has several, which the machine narrows from the registration's turns open as kept by the
//! kernel's own predicates (`seats::region::covers`, `saying::turn::open`). And what was reported
//! as shown (`signal`), in the generation of the head it is read at and in no other, since a
//! restore clears it: the position shown at a seat, and the custody a task was last shown under.

use kernel::admit::pull;
use kernel::saying::{task, turn};
use kernel::seats::region::covers;
use kernel::shape::act::Act;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Generation, Id, Name, Revision, Signal};
use kernel::shape::machine::Reaction;
use kernel::shape::parties::Author;
use kernel::shape::seats::{Hold, Seat};
use kernel::shape::turn::Turn;
use store::{Anchor, Beside, Ledger, TurnBy};

use crate::converse::{Asking, Halt};
use crate::machine::Machine;
use crate::spell;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers a turn by its key: the registration that pulled it, its incarnation and its name;
    /// its bytes kept as read (`Stood`).
    pub(super) async fn turn(
        &self,
        asking: &mut Asking<'_>,
        key: &(Id, Generation, Name),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (registration, incarnation, name) = key.clone();
        let by = TurnBy::Key(registration, incarnation, name);
        let found = self.kept(asking, by).await?.into_iter().next();
        let turn = found.as_ref().map(read).transpose()?;
        known.put::<kind::Turn>(key.clone(), turn);
        (asking.stood.turns).insert(key.clone(), found.map(|kept| kept.written));
        Ok(())
    }

    /// Answers the turns that fetched a task since it was last offered again, in the order of
    /// their first pull of it (§4.5): every one that fetched it after the place of the plane's `set
    /// aside` that its last redrive offered again, without what it fetched of it before, so that a
    /// redrive starts its showings again; every one that fetched it, for a task never redriven.
    pub(super) async fn shown(
        &self,
        asking: &mut Asking<'_>,
        task: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let fetched = self.turns(asking, TurnBy::Fetched(task.clone())).await?;
        let since = self.offered_again(asking, task).await?;
        let shown = (fetched.into_iter())
            .filter_map(|kept| turn::since(kept, task, since).map(|(_, kept)| kept))
            .collect();
        known.put::<kind::Shown>(task.clone(), shown);
        Ok(())
    }

    /// The place of the plane's `set aside` of `task` that its last redrive offered again, found
    /// under the id the kernel derives for it at the generation of the conversation's head; none
    /// for a task never redriven, or for an id that names no task.
    async fn offered_again(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
    ) -> Result<Option<Revision>, Halt> {
        let found = self.fact(asking, id).await?;
        let Some(found) = found.as_ref().and_then(task::of) else {
            return Ok(None);
        };
        let (_, head) = self.pinned(asking).await?;
        let Some(aside) = pull::offered_again(found, head.generation) else {
            return Ok(None);
        };
        let entries = self.entries(asking, &aside).await?;
        let set = entries.iter().find(|entry| {
            entry.act == Act::Reaction(Reaction::SetAside)
                && matches!(entry.author, Author::Plane(_))
        });
        match set {
            Some(entry) => Ok(Some(entry.revision)),
            None => Err(Halt::fault(format!(
                "the task `{}` was offered again, and the ledger holds no `set aside` `{}`",
                id.0, aside.0
            ))),
        }
    }

    /// Answers a turn a registration has open at a seat (§4.6, §10): of its turns open as kept,
    /// one at the incarnation its live hold holds, within its hour, where that hold covers the
    /// seat; none where there is none. Any of several answers: what is asked is whether one is
    /// open, and the turn an act names is read by its key (`turn`).
    pub(super) async fn open_turn(
        &self,
        asking: &mut Asking<'_>,
        key: &(Id, Seat),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (registration, seat) = key;
        let live = match self
            .fact(asking, registration)
            .await?
            .and_then(super::as_hold)
        {
            Some(Hold::Live(live)) if covers(&live.region, seat) => Some(live),
            Some(Hold::Live(_) | Hold::Ended(_)) | None => None,
        };
        let mut open = None;
        if let Some(live) = live {
            let turns = self
                .turns(asking, TurnBy::Open(registration.clone()))
                .await?;
            open = (turns.iter())
                .filter(|kept| turn::open(kept, asking.now))
                .map(turn::key)
                .find(|(_, incarnation, _)| *incarnation == live.generation)
                .map(|(_, _, name)| name);
        }
        known.put::<kind::OpenTurn>(key.clone(), open);
        Ok(())
    }

    /// Answers the position shown at a seat (§4.6): that of the last cursor for what came back kept
    /// there in the space's present generation, whichever registration at the seat reported it.
    pub(super) async fn place(
        &self,
        asking: &mut Asking<'_>,
        seat: &Seat,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let kept = self
            .kept_as_shown(asking, spell::shown::seat(seat), spell::shown::read_place)
            .await?;
        let (_, head) = self.pinned(asking).await?;
        let place = kept.filter(|(generation, _)| *generation == head.generation);
        known.put::<kind::Place>(seat.clone(), place.map(|(_, place)| place));
        Ok(())
    }

    /// Answers the custody a task was last reported as shown under, by its place among those the
    /// task has had (§4.6), as the last cursor that named the task kept it in the space's present
    /// generation.
    pub(super) async fn reported(
        &self,
        asking: &mut Asking<'_>,
        task: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let kept = self
            .kept_as_shown(asking, spell::shown::task(task), spell::shown::read_custody)
            .await?;
        let (_, head) = self.pinned(asking).await?;
        let custody = kept.filter(|(generation, _)| *generation == head.generation);
        known.put::<kind::Reported>(task.clone(), custody.map(|(_, custody)| custody));
        Ok(())
    }

    /// The value a cursor kept under `about`, read back by `read`, its bytes kept as read
    /// (`Stood`).
    async fn kept_as_shown<T>(
        &self,
        asking: &mut Asking<'_>,
        about: Id,
        read: fn(&[u8]) -> Result<T, spell::Unread>,
    ) -> Result<Option<T>, Halt> {
        let kept = (self.store)
            .signal(&self.setting.space, Signal::Cursor, &about)
            .await?
            .map(|kept| kept.value);
        let shown = (kept.as_deref()).map(read).transpose().map_err(unread)?;
        (asking.stood.values).insert((Signal::Cursor, about), kept);
        Ok(shown)
    }

    /// Returns every turn that ever fetched the task `id`, whichever custody it was in, for a read of
    /// the task to say when each was first shown (§4.5, §13; `speak/reads/custodies.rs`).
    pub(crate) async fn ever_fetched(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
    ) -> Result<Vec<Turn>, Halt> {
        self.turns(asking, TurnBy::Fetched(id.clone())).await
    }

    /// The turns a read by `by` finds, its head pinned, each read back from its bytes.
    async fn turns(&self, asking: &mut Asking<'_>, by: TurnBy) -> Result<Vec<Turn>, Halt> {
        self.kept(asking, by).await?.iter().map(read).collect()
    }

    /// The turns a read by `by` finds, its head pinned, as the store holds them.
    async fn kept(&self, asking: &mut Asking<'_>, by: TurnBy) -> Result<Vec<store::Turn>, Halt> {
        let read = self.store.turns(&self.setting.space, by).await?;
        asking.pin(read.era, read.head)?;
        Ok(read.turns)
    }
}

/// Reads a turn back from the bytes the store holds of it.
fn read(kept: &store::Turn) -> Result<Turn, Halt> {
    spell::read_turn(&kept.written).map_err(unread)
}

/// The halt of a value the store holds that does not read back.
fn unread(spell::Unread(what): spell::Unread) -> Halt {
    Halt::fault(format!(
        "a value the store holds does not read back: {what}"
    ))
}
