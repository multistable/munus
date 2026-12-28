// SPDX-License-Identifier: Apache-2.0
//! What a driving adapter asks of a machine, in the wire's words alone: [`Speak`], which every
//! machine speaks, so that an adapter is generic over it and names no kernel type and no port.

use std::collections::BTreeMap;
use std::future::Future;

use store::{Anchor, Beside, Followers, Ledger};
use wire::{Act, CardSeen, Natural, NothingSeen, Position, Read, Seen, Signal, Text, Until};

use super::{Acted, Awaited, Health, Heard, Metrics, Naming, TaskWithMessages, TasksSent};
use crate::machine::{Failed, Machine};

/// What a driving adapter asks of a machine, in the wire's words alone: whether it serves a space
/// a route names, each call of the API, an act, a signal, a read and a wait, answered as the
/// machine answers it, and the card of an address, which no seat reads.
///
/// Every machine speaks it, over any store and anchor, so that an adapter is generic over it and
/// names neither the kernel's types nor the store's port; a test of an adapter speaks it with
/// answers of its own.
pub trait Speak: Send + Sync {
    /// Returns whether it serves the space named `space`, as a route names it.
    fn serves_named(&self, space: &Text) -> bool;

    /// Admits `act`, made by the principal named `principal`, for which the identity seam asserts
    /// `asserted`, by name, as [`Machine::act`] does.
    fn act(
        &self,
        principal: &Text,
        asserted: &BTreeMap<String, String>,
        act: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send;

    /// Hears `signal`, made by the principal named `principal`, as [`Machine::heard`] does.
    fn heard(
        &self,
        principal: &Text,
        signal: &Signal,
    ) -> impl Future<Output = Result<Heard, Failed>> + Send;

    /// Reads `read`, made by the principal named `principal`, as [`Machine::viewed`] does, and
    /// answers nothing there as [`Seen::Nothing`], for an id that names nothing and for a thing
    /// its reader may not see alike.
    fn viewed(
        &self,
        principal: &Text,
        read: &Read,
    ) -> impl Future<Output = Result<Seen, Failed>> + Send;

    /// Reads the task `read` names, made by the principal named `principal`, with the message that
    /// opened it, its answer and the newest `newest` of the messages that joined it, each as a read
    /// of it at the task's head shows it, as [`Machine::task_with_messages`] does; none where it shows no such task, for an id that names
    /// nothing and a task its reader may not see alike.
    fn task_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        newest: usize,
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send;

    /// Reads each task of `page`'s ids, with its newest so many messages, made by the principal named `principal` as the seat `read` is made
    /// as, as [`Speak::task_with_messages`] reads one, side by side, as
    /// [`Machine::tasks_with_messages`] does; none in the place of one it shows no such task of.
    fn tasks_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        page: (&[Text], usize),
    ) -> impl Future<Output = Result<Vec<Option<TaskWithMessages>>, Failed>> + Send;

    /// Reads the task `read` names, made by the principal named `principal`, with the messages that
    /// joined it after the first `placed`, once it has changed past the revision `after`, or when
    /// `seconds` have passed, as [`Machine::task_changes`] does; none where it shows no such task.
    fn task_changes(
        &self,
        principal: &Text,
        read: &Read,
        changes: (usize, Natural, u64),
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send;

    /// Reads the tasks the seat `read` is made as sent to the seat `read` names, made by the
    /// principal named `principal`, each as a read of it at one head shows it, with the name of the
    /// conversation its opening is in, where `naming` asks for it, and when the question it waits
    /// on was asked, as [`Machine::tasks_sent`] does.
    fn tasks_sent(
        &self,
        principal: &Text,
        read: &Read,
        naming: Naming,
    ) -> impl Future<Output = Result<TasksSent, Failed>> + Send;

    /// Waits as `read` says, made by the principal named `principal`, for `waiting`'s seconds or
    /// the default where none is given, until what it names ends or, as its [`Until`] says, asks,
    /// as [`Machine::waited_until`] does.
    fn waited_until(
        &self,
        principal: &Text,
        read: &Read,
        waiting: (Option<u64>, Until),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send;

    /// Waits on the task `read` names, which its waiter sees, until it changes past `past`: the
    /// messages that had joined it and the position its waiter saw, with the wait's seconds, as
    /// [`Machine::changed_since`] does. An adapter's test that answers no such wait leaves it not
    /// built.
    fn changed_since(
        &self,
        principal: &Text,
        read: &Read,
        past: (usize, Position, Option<u64>),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        let _ = (principal, read, past);
        std::future::ready(Err(Failed::NotBuilt(
            "a wait for a task's change".to_owned(),
        )))
    }

    /// Reads the card of the address `seat`, as [`Machine::carded`] does: for whoever the adapter
    /// lets in, since a caller that only asks what an address is for may act as no seat.
    fn carded(&self, seat: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send;

    /// Reads its anchor and the head of the space it serves from its store, as
    /// [`Machine::ready`] does, so that its caller knows that both answer.
    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send;

    /// Reads the health of the space it serves, made by the principal named `principal`, as
    /// [`Machine::health`] does: none where the principal is not the space's owner. An adapter's
    /// test that answers no such read leaves it not built.
    fn health(
        &self,
        principal: &Text,
    ) -> impl Future<Output = Result<Option<Health>, Failed>> + Send {
        let _ = principal;
        std::future::ready(Err(Failed::NotBuilt(
            "a read of a space's health".to_owned(),
        )))
    }

    /// Reads what a collector of the operator's metrics is given of the space it serves, made by
    /// the principal named `principal`, as [`Machine::metrics`] does: none where the principal is
    /// not the space's owner. An adapter's test that answers no such read leaves it not built.
    fn metrics(
        &self,
        principal: &Text,
    ) -> impl Future<Output = Result<Option<Metrics>, Failed>> + Send {
        let _ = principal;
        std::future::ready(Err(Failed::NotBuilt(
            "a read of a space's metrics".to_owned(),
        )))
    }
}

impl<S, A> Speak for Machine<S, A>
where
    S: Ledger + Beside + Followers + Send + Sync,
    A: Anchor + Send + Sync,
{
    fn serves_named(&self, space: &Text) -> bool {
        self.setting.space.0.0 == space.as_str()
    }

    fn act(
        &self,
        principal: &Text,
        asserted: &BTreeMap<String, String>,
        act: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        Self::act(self, principal, asserted, act)
    }

    fn heard(
        &self,
        principal: &Text,
        signal: &Signal,
    ) -> impl Future<Output = Result<Heard, Failed>> + Send {
        Self::heard(self, principal, signal)
    }

    async fn viewed(&self, principal: &Text, read: &Read) -> Result<Seen, Failed> {
        let seen = Self::viewed(self, principal, read).await?;
        Ok(seen.unwrap_or_else(|| Seen::Nothing(NothingSeen::new())))
    }

    fn task_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        newest: usize,
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        Self::task_with_messages(self, principal, read, newest)
    }

    fn tasks_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        (ids, newest): (&[Text], usize),
    ) -> impl Future<Output = Result<Vec<Option<TaskWithMessages>>, Failed>> + Send {
        Self::tasks_with_messages(self, principal, read, ids, newest)
    }

    fn task_changes(
        &self,
        principal: &Text,
        read: &Read,
        changes: (usize, Natural, u64),
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        Self::task_changes(self, principal, read, changes)
    }

    fn tasks_sent(
        &self,
        principal: &Text,
        read: &Read,
        naming: Naming,
    ) -> impl Future<Output = Result<TasksSent, Failed>> + Send {
        Self::tasks_sent(self, principal, read, naming)
    }

    fn waited_until(
        &self,
        principal: &Text,
        read: &Read,
        waiting: (Option<u64>, Until),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        Self::waited_until(self, principal, read, waiting)
    }

    fn changed_since(
        &self,
        principal: &Text,
        read: &Read,
        past: (usize, Position, Option<u64>),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        Self::changed_since(self, principal, read, past)
    }

    fn carded(&self, seat: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send {
        Self::carded(self, seat)
    }

    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send {
        Self::ready(self)
    }

    fn health(
        &self,
        principal: &Text,
    ) -> impl Future<Output = Result<Option<Health>, Failed>> + Send {
        Self::health(self, principal)
    }

    fn metrics(
        &self,
        principal: &Text,
    ) -> impl Future<Output = Result<Option<Metrics>, Failed>> + Send {
        Self::metrics(self, principal)
    }
}
