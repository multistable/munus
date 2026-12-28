// SPDX-License-Identifier: Apache-2.0
//! A seat read, and a seat waited on.
//!
//! A read of a seat says, beside its counts, which of its open tasks wait there for a holder to take
//! them (`waiting`), and which are in the custody of the registration the read is made as (`held`):
//! what a runtime that starts again at the seat holds still (§3.3, the same principal supersedes
//! itself), whichever of its incarnations took each, or its door. Both are in the order of the seat's
//! head. It says too which open tasks the seat sent (`sent`), whoever attended it then, in the order
//! they were opened, which its head does not hold: what a runtime that starts again asked and is
//! owed still. A task is found within its seat's region only while it waits there, so one held or
//! sent is sought among the tasks that name the seat, ended ones among them, in one read: the store
//! gives back each, and only an open one is read. So the two cost by every task the seat was ever
//! sent or sent itself, as the head does.
//!
//! A wait on a seat holds its waiter's own seat, read as a read of the seat reads it, its `waiting`
//! the open tasks that the plane has there for a holder (§4.5, §4.6); answered `waiting` at once
//! where it has one, and else once one comes, or `not_ended` once the wait's length passes, with the
//! seat as it then stands. A waiter that does not attend the seat is refused `not_holder`, as an act
//! made as that seat is: the projection's stop says it reads a seat that is not its own (§8.3), and
//! the refusal is the act's.
//!
//! It waits as a wait does (`wait.rs`): it reads the seat, is held by the space's follower, and
//! reads it again before it sleeps, so that no task lands unseen between its first read and its
//! hold. The follower wakes it only at an entry after which a task that entry names waits within
//! the seat's region to be handed, or one that names a hold its waiter reads the seat by, whose
//! end ends its sight of the seat (§8.3); an act at another seat wakes it not at all. Each read of
//! the seat reads its counts and the tasks within its region, and each of those that waits there,
//! never the seat's head: the wait names what waits in the order of the tasks' ids, so that a read
//! costs by what is open at the seat, not by what it was ever served, and it names no task held or
//! sent. A task set aside is not within it, and so never answers the wait: no runtime can take it
//! until a person offers it again.
//!
//! A read cuts each list to the page it asks for (`speak/reads/page.rs`). A wait that gives `first`
//! is held as one that gives none, and gives that many of what waits, those opened first: its
//! waiter takes what it is given, so that no task waits behind later ones.

use kernel::admit::pull;
use kernel::project::seat as at;
use kernel::project::{self, Read, Seen as Shown, Thing as Named};
use kernel::saying::task::{self, Position as Stands};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use kernel::shape::task::Task;
use kernel::shape::turn::Served;
use store::{Anchor, Beside, Followers, Ledger};
use wire::{Natural, Open, Refusal, SeatSeen, Seen, SentSeen, Text, Waited};

use super::page::{self, List, Page};
use super::task::position_seen;
use super::{Awaited, Reading, seen};
use crate::converse::{AGAIN, Halt, UNASSERTED, overtaken};
use crate::machine::follower::On;
use crate::machine::{Failed, Machine};
use crate::speak::message::{spelled, text};
use crate::wait::{CEILING, DEFAULT};

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Waits on `seat`, which `reading` reads as `acting`, for `seconds`, or the default where none
    /// are given, at most the ceiling of a wait: answered `waiting` once a task waits there for a
    /// holder, and `not_ended` once the length passes; refused `not_holder` where `acting` does
    /// not attend it. Its answer names at most `first` of what waits, where one is given, those
    /// opened first.
    ///
    /// # Errors
    ///
    /// As a read of the seat; and the store's, where its time is not read.
    pub(super) async fn seat_waited(
        &self,
        acting: &Principal,
        (reading, seat): (&Reading, &Seat),
        (seconds, first): (Option<u64>, Option<usize>),
    ) -> Result<Awaited, Failed> {
        let length = seconds.map_or(DEFAULT, Time).0.min(CEILING.0);
        let Some(found) = (self.seat_now(acting, reading, seat, Order::Ids(first))).await? else {
            return Ok(not_attended());
        };
        if !found.waiting.is_empty() || length == 0 {
            return Ok(answered(found));
        }
        let began = self.store.time().await.map_err(Failed::Store)?;
        let deadline = Time(began.0.saturating_add(length).saturating_add(1));
        let by = self.read_by(acting, reading).await?;
        let mut listening = self.follower.listen(On::Seat(seat.clone(), by), deadline);
        loop {
            let Some(found) = (self.seat_now(acting, reading, seat, Order::Ids(first))).await?
            else {
                return Ok(not_attended());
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

    /// Returns what `acting` sees of `seat`, which `reading` reads, with its `waiting` in `order`,
    /// and, in the head's, its `held` and its `sent`; none where it may not see the seat: it does
    /// not attend it.
    ///
    /// # Errors
    ///
    /// As a read of the seat, and of its head where `order` is the head's.
    pub(super) async fn seat_now(
        &self,
        acting: &Principal,
        reading: &Reading,
        seat: &Seat,
        order: Order<'_>,
    ) -> Result<Option<SeatSeen>, Failed> {
        let (shown, told) = match self.sight(acting, reading).await {
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(None),
            shown => shown?,
        };
        let Some(Seen::Seat(counted)) = seen(&shown, told.as_ref())? else {
            return Err(Failed::Fault("a read of a seat showed no seat".to_owned()));
        };
        let mut under = self.waiting_under(seat).await?;
        let page = match order {
            Order::Head(page) => page,
            Order::Ids(first) => {
                under.sort();
                under.dedup();
                let mut waiting = self.still_waiting(acting, reading, under).await?;
                if let Some(first) = first.filter(|first| waiting.len() > *first) {
                    waiting.sort_by_key(|(_, opened)| *opened);
                    waiting.truncate(first);
                    waiting.sort();
                }
                let waiting = waiting.iter().map(|(task, _)| named(task));
                return Ok(Some(counted.waiting(waiting.collect::<Result<_, _>>()?)));
            }
        };
        // What waits is read before what is held, so that a task its runtime takes while the seat is
        // read is never missed: it is in one of them, or, taken between the two, in both, which the
        // field's reader names once. The head is read after both, so that it has served each.
        let waiting = self.still_waiting(acting, reading, under).await?;
        let Some(own) = self.own_at(acting, reading, seat).await? else {
            return Ok(None);
        };
        let served = self.served_to(acting, reading, seat).await?;
        let waiting: Vec<Id> = waiting.into_iter().map(|(task, _)| task).collect();
        let waiting = page.cut(List::Waiting, in_order(&waiting, &served)?);
        let held = page.cut(List::Held, in_order(&own.held, &served)?);
        let mut seen = (counted.waiting(waiting).held(held)).sent(page.cut(List::Sent, own.sent));
        seen.more = page.more()?;
        Ok(Some(seen))
    }

    /// Returns what the head of `seat` was served, in order, as `reading` reads it; nothing where
    /// its reader may not see it.
    async fn served_to(
        &self,
        acting: &Principal,
        reading: &Reading,
        seat: &Seat,
    ) -> Result<Vec<Served>, Failed> {
        match (self.sight(acting, &reading.of(Named::Head(seat.clone())))).await {
            Ok((Shown::Head(served), _)) => Ok(served),
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => Ok(Vec::new()),
            Ok(_) => Ok(Vec::new()),
            Err(failed) => Err(failed),
        }
    }

    /// Returns the ids of those of `tasks` whose position `reading` reads as `waiting` (§4.5, §4.6,
    /// §8.4), each with when it opened, in their order, one not shown left out: so it costs by what
    /// waits at the seat, not by what was ever served.
    async fn still_waiting(
        &self,
        acting: &Principal,
        reading: &Reading,
        tasks: Vec<Id>,
    ) -> Result<Vec<(Id, at::Opened)>, Failed> {
        let mut waiting = Vec::with_capacity(tasks.len());
        for task in tasks {
            let opened = match self
                .sight(acting, &reading.of(Named::Task(task.clone())))
                .await
            {
                Ok((
                    Shown::Task {
                        task,
                        position: Stands::Waiting,
                        ..
                    },
                    _,
                )) => Some(at::opened(&task)),
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => None,
                Ok(_) => None,
                Err(failed) => return Err(failed),
            };
            waiting.extend(opened.map(|opened| (task, opened)));
        }
        Ok(waiting)
    }

    /// Returns, among the open tasks that name `seat`, those in the custody of the registration
    /// `reading` is made as, each that a pull of its runtime may fetch there, as the kernel's pull
    /// says (`kernel::admit::pull::held`; §3.3, §4.6); and those `seat` sent. Nothing for a reader that
    /// does not attend its seat now, the scope's owner among them: one whose registration ended since
    /// the read began sees nothing, and is told nothing the seat's next holder did (§8.3).
    ///
    /// # Errors
    ///
    /// As a read of the seat; `unavailable` where the head moves under it every time.
    async fn own_at(
        &self,
        acting: &Principal,
        reading: &Reading,
        seat: &Seat,
    ) -> Result<Option<Own>, Failed> {
        let Reading::Seat(read) = reading else {
            return Ok(None);
        };
        for _ in 0..AGAIN {
            match self.own_at_one_head(acting, read, seat).await {
                Ok(own) => return Ok(own),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns what [`Machine::own_at`] returns, its reader's registration and the tasks read at one
    /// head.
    async fn own_at_one_head(
        &self,
        acting: &Principal,
        read: &Read,
        seat: &Seat,
    ) -> Result<Option<Own>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let key = (
            acting.clone(),
            read.reader.seat.clone(),
            read.reader.capacity.clone(),
        );
        let mut known = Answers::default();
        self.answer(&mut asking, &Question::Chain(key.clone()), &mut known)
            .await?;
        let Some(chain) = known.get::<kind::Chain>(&key).and_then(Option::as_ref) else {
            return Ok(None);
        };
        let open = (self.tasks_naming(&mut asking, seat, |case| case != "Closed")).await?;
        let held =
            (open.iter()).filter(|found| pull::held(found, seat, acting, &chain.registration));
        Ok(Some(Own {
            held: held.map(|found| task::id(found).clone()).collect(),
            sent: (at::sent(&open, seat).into_iter())
                .map(sent_seen)
                .collect::<Result<_, _>>()
                .map_err(Halt::Failed)?,
        }))
    }
}

/// What a read of a seat names of its reader's own (§13, the read `{seat}`).
#[derive(Debug)]
struct Own {
    /// The tasks in the custody of the registration the read is made as, in no order.
    held: Vec<Id>,
    /// The tasks the seat sent, in the order they were opened, each with its place in that order.
    sent: Vec<([u64; 3], SentSeen)>,
}

/// Returns what is seen of `found` in the list of what its sender sent, with its place there: when
/// it was opened, an entry it does not name standing before every other.
fn sent_seen(found: &Task) -> Result<([u64; 3], SentSeen), Failed> {
    let (started, entry, _) = at::opened(found);
    let place = [
        started.0,
        entry.map_or(0, |entry| entry.0),
        page::count(task::id(found))?,
    ];
    let seen = SentSeen::new(
        named(task::id(found))?,
        text(&spelled(task::to(found)))?,
        Open::Known(position_seen(task::position(found))),
        Natural::from(started.0),
    );
    Ok((place, seen))
}

/// The order a seat's tasks are named in.
#[derive(Debug)]
pub(super) enum Order<'page> {
    /// The order the seat's head was served them in, as a read of the seat names them, each list
    /// cut to the page.
    Head(&'page mut Page),
    /// The order of their ids, as a wait on the seat names them, which reads no head: at most as
    /// many as it holds, where it holds a number, those opened first.
    Ids(Option<usize>),
}

/// Returns the id of each of `tasks` that the head `served` was served, once, in the order served,
/// each with its place in the head.
fn in_order(tasks: &[Id], served: &[Served]) -> Result<Vec<([u64; 1], Text)>, Failed> {
    (at::in_order(tasks, served).into_iter())
        .map(|(place, task)| Ok(([place], named(task)?)))
        .collect()
}

/// Returns the id of a task as the wire writes it.
fn named(task: &Id) -> Result<Text, Failed> {
    Text::new(&task.0).map_err(|error| Failed::Fault(format!("a task's id `{}`: {error}", task.0)))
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
fn not_attended() -> Awaited {
    Awaited::Refused(Box::new(Refusal::not_holder()))
}

/// Returns a count of a seat's tasks as the wire writes it.
pub(super) fn count(count: i64) -> Result<Natural, Failed> {
    u64::try_from(count)
        .map(Natural::from)
        .map_err(|_| Failed::Fault(format!("a seat counts {count} tasks")))
}
