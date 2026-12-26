// SPDX-License-Identifier: Apache-2.0
//! A wait as the wire carries it: a read of a task, a message or a seat held open (`wait.rs`, and
//! `speak/reads/seat.rs` for a seat), answered `wire::Waited`.

use kernel::project::{Seen as Shown, Thing as Named};
use kernel::shape::ledger::Time;
use kernel::shape::parties::Principal;
use store::{Anchor, Beside, Ledger};
use wire::{Refusal, Seen, Text, Thing, Waited};

use super::{Reading, named, seated};
use crate::machine::{Failed, Machine};
use crate::speak::message::text;
use crate::wait;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns what each of `sights`, which `acting` reads by a wait on `of`, is in the wire's
    /// words, each a task: by its id too where `of` is a message, whose tasks its reader did not
    /// name (§1.3).
    ///
    /// # Errors
    ///
    /// A fault, where one is nothing or no task, a seat or a head.
    async fn each(
        &self,
        acting: &Principal,
        sights: &[Shown],
        of: &Thing,
    ) -> Result<Vec<Seen>, Failed> {
        let mut each = Vec::with_capacity(sights.len());
        for one in sights {
            let mut seen = (self.worded(acting, one, None).await?).ok_or_else(|| {
                Failed::Fault("a wait saw nothing among what it names".to_owned())
            })?;
            if let (Thing::Message(_), Seen::Task(task), Shown::Task { task: found, .. }) =
                (of, &mut seen, one)
            {
                task.id = Some(text(&kernel::saying::task::id(found).0)?);
            }
            each.push(seen);
        }
        Ok(each)
    }

    /// Waits as the wire carries `read`, made by the principal named `principal`, until what it
    /// names has ended, or `seconds` have passed, as [`Machine::wait`] holds it, and answers in the
    /// wire's words. It writes nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::waited_until`].
    pub async fn waited(
        &self,
        principal: &Text,
        read: &wire::Read,
        seconds: Option<u64>,
    ) -> Result<Awaited, Failed> {
        (self.waited_until(principal, read, (seconds, wire::Until::Ended))).await
    }

    /// Waits as [`Machine::waited`] does, until what `read` names has ended or, where `until` is
    /// the wire's `asked`, has a question open, whoever asked it: a task input-required, or for a
    /// message, each task it opened ended or asking and one asking, answered `asked`.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a wait in a capacity, on a set or a thing this version does not
    /// know; a refusal worded `malformed`, for a seat not written `<role>/<key>`; and whatever
    /// [`Machine::wait`] and [`Machine::wait_as_owner`] fail with.
    pub async fn waited_until(
        &self,
        principal: &Text,
        read: &wire::Read,
        (seconds, until): (Option<u64>, wire::Until),
    ) -> Result<Awaited, Failed> {
        let until = if until == wire::Until::Asked {
            wait::Until::Asked
        } else {
            wait::Until::Ended
        };
        let of = named(&self.setting.space, &read.of)?;
        if let Named::Set(_) = &of {
            return Err(Failed::NotBuilt(
                "a wait on a set: the wire's `Seen` names no set in this version".to_owned(),
            ));
        }
        let (acting, reading, seat) = seated(&self.setting.space, principal, read, of)?;
        if let Some(seat) = seat {
            return self.seat_waited(&acting, (&reading, &seat), seconds).await;
        }
        let made = match reading {
            Reading::Seat(read) => wait::Waiter::Seat(read),
            Reading::Owner(read) => wait::Waiter::Owner(read),
        };
        let waited = (self.wait_by(&acting, &made, (seconds.map(Time), until))).await?;
        Ok(Awaited::Answered(match waited {
            wait::Waited::Ended(seen) => Waited::Ended(self.each(&acting, &seen, &read.of).await?),
            wait::Waited::Asked(seen) => Waited::Asked(self.each(&acting, &seen, &read.of).await?),
            wait::Waited::NotEnded(seen) => {
                Waited::NotEnded(self.each(&acting, &seen, &read.of).await?)
            }
            wait::Waited::Nothing => Waited::Nothing,
        }))
    }
}

/// What the machine answers a wait the wire carried, in the wire's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Awaited {
    /// Its answer.
    Answered(Waited),
    /// The plane refused it: a wait on a seat its waiter does not attend, refused `not_holder` as
    /// an act made as that seat is.
    Refused(Box<Refusal>),
}
