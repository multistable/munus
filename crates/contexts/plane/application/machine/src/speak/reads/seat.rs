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
//! hold. The follower wakes it at every entry, since no fact an entry names is the seat that the
//! step served, whose head the store keeps beside the step; so each entry, while the wait is held,
//! costs a read of the seat, of its head, of the tasks within its region, and of each of those
//! that waits there. A task set aside is not within it, and so never answers the wait: no runtime
//! can take it until a person offers it again.

use kernel::project::{self, Thing as Named};
use kernel::shape::ledger::Time;
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, Ledger};
use wire::{Refusal, SeatSeen, Seen, Waited};

use super::{Awaited, Reading, seen};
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
        let Some(found) = self.seat_now(acting, reading, seat).await? else {
            return Ok(unheld());
        };
        if !found.waiting.is_empty() || length == 0 {
            return Ok(answered(found));
        }
        let began = self.store.time().await.map_err(Failed::Store)?;
        let deadline = Time(began.0.saturating_add(length).saturating_add(1));
        let mut listening = self.follower.listen(On::Every, deadline);
        loop {
            let Some(found) = self.seat_now(acting, reading, seat).await? else {
                return Ok(unheld());
            };
            let now = self.store.time().await.map_err(Failed::Store)?;
            if !found.waiting.is_empty() || now >= deadline {
                return Ok(answered(found));
            }
            (&mut listening).await;
        }
    }

    /// Returns what `acting` sees of `seat`, which `reading` reads, with its `waiting`; none where
    /// it may not see the seat: it does not attend it.
    ///
    /// # Errors
    ///
    /// As a read of the seat and of its head.
    pub(super) async fn seat_now(
        &self,
        acting: &Principal,
        reading: &Reading,
        seat: &Seat,
    ) -> Result<Option<SeatSeen>, Failed> {
        let (shown, told) = match self.sight(acting, reading).await {
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(None),
            shown => shown?,
        };
        let Some(Seen::Seat(counted)) = seen(&shown, told.as_ref())? else {
            return Err(Failed::Fault("a read of a seat showed no seat".to_owned()));
        };
        let head = reading.of(Named::Head(seat.clone()));
        let waiting = self.waiting(acting, (&head, seat)).await?;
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
