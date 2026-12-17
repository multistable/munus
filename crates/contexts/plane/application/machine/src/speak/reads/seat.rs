// SPDX-License-Identifier: Apache-2.0
//! A seat waited on: its waiter's own seat, read as a read of the seat reads it, its `waiting` the
//! open tasks that the plane has there for a holder (§4.5, §4.6); answered `waiting` at once where
//! it has one, and else once one comes, or `not_ended` once the wait's length passes, with the seat
//! as it then stands. A waiter that does not attend the seat is refused `not_holder`, as an act made
//! as that seat is: the projection's stop says it reads a seat that is not its own (§8.3), and the
//! refusal is the act's.
//!
//! It waits as a wait does (`wait.rs`): it reads the seat, is held by the space's follower, and
//! reads it again before it sleeps, so that no task lands unseen between its first read and its
//! hold. The follower wakes it only at an entry after which a task that entry names waits within
//! the seat's region to be handed, or one that names a hold its waiter reads the seat by, whose
//! end ends its sight of the seat (§8.3); an act at another seat wakes it not at all. Each read of
//! the seat reads its counts and the tasks within its region, and each of those that waits there,
//! never the seat's head: the wait names what waits in the order of the tasks' ids, so that a read
//! costs by what is open at the seat, not by what it was ever served. A task set aside is not
//! within it, and so never answers the wait: no runtime can take it until a person offers it
//! again.

use kernel::project;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, Ledger};
use wire::{Natural, Refusal, SeatSeen, Seen, Waited};

use super::{Awaited, Order, Reading, seen};
use crate::converse::{AGAIN, Halt, UNASSERTED, overtaken};
use crate::machine::follower::On;
use crate::machine::{Failed, Machine};
use crate::wait::{CEILING, DEFAULT};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Waits on `seat`, which `reading` reads as `acting`, for `seconds`, or the default where none
    /// are given, at most the ceiling of a wait: answered `waiting` once a task waits there for a
    /// holder, and `not_ended` once the length passes; refused `not_holder` where `acting` does
    /// not attend it.
    ///
    /// # Errors
    ///
    /// As a read of the seat; and the store's, where its time is not read.
    pub(super) async fn seat_waited(
        &self,
        acting: &Principal,
        (reading, seat): (&Reading, &Seat),
        seconds: Option<u64>,
    ) -> Result<Awaited, Failed> {
        let length = seconds.map_or(DEFAULT, Time).0.min(CEILING.0);
        let Some(found) = self.seat_now(acting, reading, seat, Order::Ids).await? else {
            return Ok(unheld());
        };
        if !found.waiting.is_empty() || length == 0 {
            return Ok(answered(found));
        }
        let began = self.store.time().await.map_err(Failed::Store)?;
        let deadline = Time(began.0.saturating_add(length).saturating_add(1));
        let by = self.read_by(acting, reading).await?;
        let mut listening = self.follower.listen(On::Seat(seat.clone(), by), deadline);
        loop {
            let Some(found) = self.seat_now(acting, reading, seat, Order::Ids).await? else {
                return Ok(unheld());
            };
            let now = self.store.time().await.map_err(Failed::Store)?;
            if !found.waiting.is_empty() || now >= deadline {
                return Ok(answered(found));
            }
            (&mut listening).await;
        }
    }

    /// Returns the holds `acting` reads the seat `reading` reads by: each registration and binding
    /// of its chains to the seat, whose end ends its sight of it (§8.3); none for the scope's owner.
    ///
    /// # Errors
    ///
    /// As a read of the seat; `unavailable` where the head moves under it every time.
    async fn read_by(&self, acting: &Principal, reading: &Reading) -> Result<Vec<Id>, Failed> {
        let Reading::Seat(read) = reading else {
            return Ok(Vec::new());
        };
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            let found = match self.asking(acting, &UNASSERTED, now).await {
                Ok(mut asking) => (self.read_each(std::slice::from_ref(read), &mut asking)).await,
                Err(halt) => Err(halt),
            };
            match found {
                Ok((_, readers)) => return Ok(readers.holds().collect()),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns what `acting` sees of `seat`, which `reading` reads, with its `waiting` in `order`;
    /// none where it may not see the seat: it does not attend it.
    ///
    /// # Errors
    ///
    /// As a read of the seat, and of its head where `order` is the head's.
    pub(super) async fn seat_now(
        &self,
        acting: &Principal,
        reading: &Reading,
        seat: &Seat,
        order: Order,
    ) -> Result<Option<SeatSeen>, Failed> {
        let (shown, told) = match self.sight(acting, reading).await {
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(None),
            shown => shown?,
        };
        let Some(Seen::Seat(counted)) = seen(&shown, told.as_ref())? else {
            return Err(Failed::Fault("a read of a seat showed no seat".to_owned()));
        };
        let waiting = self.waiting(acting, (reading, seat), order).await?;
        Ok(Some(counted.waiting(waiting)))
    }
}

/// The answer to a wait on a seat that `found` stands as: `waiting` where a task waits there,
/// `not_ended` where none does.
fn answered(found: SeatSeen) -> Awaited {
    let waiting = !found.waiting.is_empty();
    let seen = vec![Seen::Seat(found)];
    Awaited::Answered(if waiting {
        Waited::Waiting(seen)
    } else {
        Waited::NotEnded(seen)
    })
}

/// The refusal of a wait on a seat its waiter does not attend: `not_holder`, as an act made as
/// that seat is refused.
fn unheld() -> Awaited {
    Awaited::Refused(Box::new(Refusal::not_holder()))
}

/// Returns a count of a seat's tasks as the wire writes it.
pub(super) fn count(count: i64) -> Result<Natural, Failed> {
    u64::try_from(count)
        .map(Natural::from)
        .map_err(|_| Failed::Fault(format!("a seat counts {count} tasks")))
}
