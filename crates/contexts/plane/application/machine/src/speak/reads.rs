// SPDX-License-Identifier: Apache-2.0
//! A read as the wire carries it (`wire::Read`), read as the kernel's through `Project` (§8.3) and
//! answered in the wire's words: what is seen (`wire::Seen`), or nothing, as for an id that names
//! nothing; and a wait, the same read held open (§1.3), answered `wire::Waited`.
//!
//! A read is made as the seat its `as` names, through the kernel's `Project`; or as `"owner"`, the
//! scope's owner, which holds no seat, through its `OwnerProject`, which reads every task of its
//! scope at the grade of the envelope and the `owner` seat's head; a wait is made either way. A
//! read that names a capacity stops as not built.
//! A read of what its reader may not see answers nothing, as an id that names nothing does, so
//! that no answer says the thing exists; the kernel says which stops those are
//! (`kernel::project::unseen`). What is seen of a task, a message, a seat, a seat's head or a hold
//! its reader holds travels, a task with its messages by their ids (`speak/reads/task.rs`), a
//! message with what it says where its reader reads it at the grade of content
//! (`speak/message.rs`), and a hold with its incarnation, which a replica presents to join it
//! (§3.3); an address's card is the machine's own read, which the projection has no part in
//! (`speak/cards.rs`), so it is shown whatever its read is made as; a read of a set, which the wire's `Seen` names no word for in this version, stops as not
//! built before anything is read, and so does a wait on one. A wait on a message is answered each
//! task it opened that the waiter sees (§4.7), and a wait says which message is a task's answer as
//! a read of the task does. A wait on its waiter's own seat is answered `waiting` once a task waits
//! there for a holder, and refused `not_holder` to a principal that does not attend the seat
//! (`speak/reads/seat.rs`).

mod changes;
mod seat;
mod sent;
mod task;
mod with_messages;

pub use sent::{Naming, SentTask, TasksSent};
pub use with_messages::TaskWithMessages;

use kernel::project::owner::OwnerRead;
use kernel::project::{self, Read, Reader, Seen as Shown, Thing as Named};
use kernel::saying::task::Position as Stands;
use kernel::shape::ledger::{Id, Name, Space, Time};
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::seats::Seat;
use kernel::shape::turn::{Item as Word, Served as Given};
use store::{Anchor, Beside, Ledger};
use wire::{
    HeadSeen, HoldSeen, Item, MadeAs, Natural, Refusal, SeatSeen, Seen, Served, Text, Thing, Waited,
};

use super::forms;
use super::message::message_seen;
use crate::machine::{Failed, Machine};
use crate::project::Told;
use crate::wait;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads `read` as the wire carries it, made by the principal named `principal`, through the
    /// kernel's projection ([`Machine::read`]), and answers what is seen in the wire's words; none
    /// where the projection shows nothing, for an id that names nothing and for a thing its reader
    /// may not see alike. It writes nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a read in a capacity, of a set or a thing this version does not
    /// know, and a seat not written `<role>/<key>`; and whatever
    /// [`Machine::read`] and [`Machine::read_as_owner`] fail with.
    pub async fn viewed(
        &self,
        principal: &Text,
        read: &wire::Read,
    ) -> Result<Option<Seen>, Failed> {
        if let Thing::Card(seat) = &read.of {
            uncapacitated(read)?;
            return Ok(self.carded(seat).await?.map(Seen::Card));
        }
        let of = named(&self.setting.space, &read.of)?;
        if let Named::Set(_) = &of {
            return Err(Failed::NotBuilt(
                "the wire's `Seen` names a task, a message, a seat, a seat's head or a hold; a \
                 set is a later version's"
                    .to_owned(),
            ));
        }
        let (acting, reading, seat) = seated(&self.setting.space, principal, read, of)?;
        if let Some(seat) = seat {
            let now = self.seat_now(&acting, &reading, &seat, Order::Head).await?;
            return Ok(now.map(Seen::Seat));
        }
        match self.sight(&acting, &reading).await {
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => Ok(None),
            shown => {
                let (shown, told) = shown?;
                self.worded(&acting, &shown, told.as_ref()).await
            }
        }
    }

    /// Returns what `reading` shows, made by `acting`, as the seat it names or as the owner, with
    /// what a message it shows says where it is read at the grade of content. The owner is shown no
    /// message (`kernel::project::owner`).
    async fn sight(
        &self,
        acting: &Principal,
        reading: &Reading,
    ) -> Result<(Shown, Option<Told>), Failed> {
        match reading {
            Reading::Seat(read) => self.told(acting, read).await,
            Reading::Owner(read) => Ok((self.read_as_owner(acting, read).await?, None)),
        }
    }

    /// Returns what `shown`, which `acting` reads, is in the wire's words, a message with what it
    /// `told` its reader, and a task with its answer where one ended it; none, for nothing, and
    /// for a message read at the grade of existence.
    async fn worded(
        &self,
        acting: &Principal,
        shown: &Shown,
        told: Option<&Told>,
    ) -> Result<Option<Seen>, Failed> {
        let mut seen = seen(shown, told)?;
        if let (Some(Seen::Task(seen)), Shown::Task { task, .. }) = (&mut seen, shown) {
            seen.answer = self.answer_of(acting, task).await?;
        }
        Ok(seen)
    }

    /// Returns what each of `sights`, which `acting` reads, is in the wire's words, each a task.
    ///
    /// # Errors
    ///
    /// A fault, where one is nothing or no task, a seat or a head.
    async fn each(&self, acting: &Principal, sights: &[Shown]) -> Result<Vec<Seen>, Failed> {
        let mut each = Vec::with_capacity(sights.len());
        for one in sights {
            let seen = self.worded(acting, one, None).await?;
            each.push(seen.ok_or_else(|| {
                Failed::Fault("a wait saw nothing among what it names".to_owned())
            })?);
        }
        Ok(each)
    }

    /// Returns the ids of the open tasks waiting for a holder at `seat`, which `reading` reads:
    /// each waiting under the seat's region to be handed, not set aside, whose position its reader
    /// reads as `waiting` (§4.5, §4.6, §8.4), one not shown left out; so it costs by what waits
    /// there, not by what was ever served. Named in `order`: the head's costs a read of the head.
    async fn waiting(
        &self,
        acting: &Principal,
        (reading, seat): (&Reading, &Seat),
        order: Order,
    ) -> Result<Vec<Text>, Failed> {
        let mut under = self.waiting_under(seat).await?;
        if order == Order::Head {
            let head = reading.of(Named::Head(seat.clone()));
            let served = match self.sight(acting, &head).await {
                Ok((Shown::Head(served), _)) => served,
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(Vec::new()),
                Ok(_) => return Ok(Vec::new()),
                Err(failed) => return Err(failed),
            };
            let mut first = Vec::with_capacity(under.len());
            for given in served.iter().filter(|given| given.word == Word::Task) {
                if under.contains(&given.fact) && !first.contains(&given.fact) {
                    first.push(given.fact.clone());
                }
            }
            under = first;
        } else {
            under.sort();
            under.dedup();
        }
        let mut waiting: Vec<Text> = Vec::with_capacity(under.len());
        for task in under {
            let position = match self
                .sight(acting, &reading.of(Named::Task(task.clone())))
                .await
            {
                Ok((Shown::Task { position, .. }, _)) => Some(position),
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => None,
                Ok(_) => None,
                Err(failed) => return Err(failed),
            };
            if position == Some(Stands::Waiting) {
                waiting.push(Text::new(&task.0).map_err(|error| {
                    Failed::Fault(format!("a task's id `{}`: {error}", task.0))
                })?);
            }
        }
        Ok(waiting)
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
    /// the wire's `asked`, asks its waiter a question: a task input-required, or for a message,
    /// each task it opened ended or asking and one asking, answered `asked`.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a wait in a capacity, on a set or a thing this version does not
    /// know, and a seat not written `<role>/<key>`; and whatever [`Machine::wait`] and
    /// [`Machine::wait_as_owner`] fail with.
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
            wait::Waited::Ended(seen) => Waited::Ended(self.each(&acting, &seen).await?),
            wait::Waited::Asked(seen) => Waited::Asked(self.each(&acting, &seen).await?),
            wait::Waited::NotEnded(seen) => Waited::NotEnded(self.each(&acting, &seen).await?),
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

/// The order a seat's `waiting` names its tasks in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    /// The order the seat's head was served them in, as a read of the seat names them.
    Head,
    /// The order of their ids, as a wait on the seat names them, which reads no head.
    Ids,
}

/// How a read the wire carries is made: as a seat its reader attends, or as the scope's owner.
enum Reading {
    /// As a seat, through the kernel's `Project`.
    Seat(Read),
    /// As the scope's owner, through the kernel's `OwnerProject`.
    Owner(OwnerRead),
}

impl Reading {
    /// Returns the same reader's read of `of`.
    fn of(&self, of: Named) -> Self {
        match self {
            Self::Seat(read) => Self::Seat(Read { of, ..read.clone() }),
            Self::Owner(read) => Self::Owner(OwnerRead { of, ..read.clone() }),
        }
    }
}

/// Returns what [`reading`] returns, and the seat that `of` names, where it names one.
///
/// # Errors
///
/// As [`reading`].
fn seated(
    space: &Space,
    principal: &Text,
    read: &wire::Read,
    of: Named,
) -> Result<(Principal, Reading, Option<Seat>), Failed> {
    let seat = if let Named::Seat(seat) = &of {
        Some(seat.clone())
    } else {
        None
    };
    let (acting, reading) = reading(space, principal, read, of)?;
    Ok((acting, reading, seat))
}

/// Says that `read` names no capacity.
///
/// # Errors
///
/// Not built, for a read in a capacity.
fn uncapacitated(read: &wire::Read) -> Result<(), Failed> {
    if read.capacity.is_none() {
        return Ok(());
    }
    Err(Failed::NotBuilt(
        "the machine reads no read from the wire that names a capacity".to_owned(),
    ))
}

/// Returns the principal named `principal` and the kernel's read of `of` in `space` it makes as
/// `read` says: as the seat it names, or as the scope's owner.
///
/// # Errors
///
/// Not built, for a read in a capacity or made as another form than these, and a seat not written
/// `<role>/<key>`.
fn reading(
    space: &Space,
    principal: &Text,
    read: &wire::Read,
    of: Named,
) -> Result<(Principal, Reading), Failed> {
    uncapacitated(read)?;
    let credential = Credential(principal.as_str().to_owned());
    let acting = Principal(Name(principal.as_str().to_owned()));
    if let MadeAs::Seat(seat) = &read.made_as {
        let reader = Reader {
            credential,
            seat: forms::seat(space, seat)?,
            capacity: None,
        };
        return Ok((acting, Reading::Seat(Read { reader, of })));
    }
    if read.made_as == MadeAs::Owner {
        let space = space.clone();
        return Ok((
            acting,
            Reading::Owner(OwnerRead {
                credential,
                space,
                of,
            }),
        ));
    }
    Err(Failed::NotBuilt(format!(
        "the machine reads a read made as a seat or as `owner`, and no other: {:?}",
        read.made_as
    )))
}

/// Returns the kernel's thing that the wire's `thing` names in `space`.
///
/// # Errors
///
/// Not built, for a thing this version does not know, a seat not written `<role>/<key>`, and an
/// address's card, which the kernel reads none of: a read of one is answered before this, so what
/// is left is a wait on one.
fn named(space: &Space, thing: &Thing) -> Result<Named, Failed> {
    let id = |id: &Text| Id(id.as_str().to_owned());
    if let Thing::Task(task) = thing {
        return Ok(Named::Task(id(task)));
    }
    if let Thing::Message(message) = thing {
        return Ok(Named::Message(id(message)));
    }
    if let Thing::Set(set) = thing {
        return Ok(Named::Set(id(set)));
    }
    if let Thing::Seat(seat) = thing {
        return forms::seat(space, seat).map(Named::Seat);
    }
    if let Thing::Head(seat) = thing {
        return forms::seat(space, seat).map(Named::Head);
    }
    if let Thing::Hold(hold) = thing {
        return Ok(Named::Hold(id(hold)));
    }
    if let Thing::Card(_) = thing {
        return Err(Failed::NotBuilt(
            "a wait names a message, a task or a set (§1.3), and never an address's card"
                .to_owned(),
        ));
    }
    Err(Failed::NotBuilt(format!(
        "the machine reads a task, a message, a set, a seat, a seat's head, a hold or an address's \
         card from the wire, and no other thing: {thing:?}"
    )))
}

/// Returns what `seen` is in the wire's words, a message with what it `told` its reader; none, for
/// nothing, and for a message read at the grade of existence.
///
/// # Errors
///
/// A fault, where it is what no read the wire names shows, or a count is negative.
fn seen(seen: &Shown, told: Option<&Told>) -> Result<Option<Seen>, Failed> {
    Ok(Some(match seen {
        Shown::Nothing => return Ok(None),
        Shown::Task {
            task,
            position,
            unattended,
            showings: _,
        } => {
            let mut seen = task::task_seen(task, *position)?;
            seen.unattended = *unattended;
            Seen::Task(seen)
        }
        Shown::Message(message) => {
            return Ok(message_seen(message, told)?.map(Seen::Message));
        }
        Shown::Seat {
            unattended,
            gated,
            vacant: _,
        } => Seen::Seat(SeatSeen::new(count(*unattended)?, count(*gated)?)),
        Shown::Head(served) => Seen::Head(HeadSeen::new(
            served.iter().map(given).collect::<Result<_, _>>()?,
        )),
        Shown::Hold { hold, tokens: _ } => Seen::Hold(held(hold)?),
        other @ (Shown::Budget(_)
        | Shown::Turn { .. }
        | Shown::Gated(_)
        | Shown::Set(_)
        | Shown::Door { .. }
        | Shown::Wakes(_)) => {
            return Err(Failed::Fault(format!(
                "a read the wire names showed {other:?}"
            )));
        }
    }))
}

/// Returns what is seen of `hold` in the wire's words: the seat its take named, whether it
/// covers every seat under that seat's point, whether it is live, and its incarnation.
///
/// # Errors
///
/// Not built, for a hold of an interval or of every seat of its role, which no take over the
/// wire makes and the wire names no seat for.
fn held(hold: &kernel::shape::seats::Hold) -> Result<HoldSeen, Failed> {
    use kernel::shape::seats::{Hold, Region};
    let (region, live, generation) = match hold {
        Hold::Live(live) => (&live.region, true, live.generation),
        Hold::Ended(ended) => (&ended.region, false, ended.generation),
    };
    let (seat, prefix) = match region {
        Region::Seat(seat) => (format!("{}/{}", seat.role.0, seat.point.0), false),
        Region::Prefix {
            space: _,
            role,
            prefix,
        } => (format!("{}/{}", role.0, prefix.0), true),
        Region::Interval { .. } | Region::All { .. } => {
            return Err(Failed::NotBuilt(
                "the wire names a hold of one seat or of a prefix, and no other region".to_owned(),
            ));
        }
    };
    let seat = Text::new(&seat).map_err(|_| Failed::Fault(format!("a hold's seat `{seat}`")))?;
    let seen = HoldSeen::new(seat, Natural::from(generation.0));
    let seen = if prefix { seen.under() } else { seen };
    Ok(if live { seen } else { seen.ended() })
}

/// Returns one thing served to a head in the wire's words.
fn given(served: &Given) -> Result<Served, Failed> {
    let word = match served.word {
        Word::Task => Item::Task,
        Word::Joined => Item::Joined,
        Word::Ending => Item::Ending,
        Word::Crossing => Item::Crossing,
        Word::Aside => Item::Aside,
        Word::Unreached => Item::Unreached,
        Word::Ask => Item::Ask,
        Word::JudgedGate => Item::JudgedGate,
        Word::Unanswered => Item::Unanswered,
        Word::RecordBelowFloor => Item::RecordBelowFloor,
        Word::Notice => Item::Notice,
    };
    let fact = Text::new(&served.fact.0)
        .map_err(|error| Failed::Fault(format!("a fact's id `{}`: {error}", served.fact.0)))?;
    Ok(Served::new(word, fact))
}

/// Returns a count of a seat's tasks as the wire writes it.
fn count(count: i64) -> Result<Natural, Failed> {
    u64::try_from(count)
        .map(Natural::from)
        .map_err(|_| Failed::Fault(format!("a seat counts {count} tasks")))
}
