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
//! (`kernel::project::unseen`). What is seen of a task, a seat, a seat's head or a hold its reader
//! holds travels, a hold with its incarnation, which a replica presents to join it (§3.3); a read
//! of a message or a set, which
//! the wire's `Seen` names no word for in this version, stops as not built before anything is
//! read, and so does a wait on a set. A wait on a message is answered each task it opened that
//! the waiter sees (§4.7).

use kernel::project::owner::OwnerRead;
use kernel::project::{self, Read, Reader, Seen as Shown, Thing as Named};
use kernel::saying::task::Position as Stands;
use kernel::shape::ledger::{Id, Name, Space, Time};
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::task::{By, Canceled, Ending as Ended, Reason, Task};
use kernel::shape::turn::{Item as Word, Served as Given};
use store::{Anchor, Beside, Ledger};
use wire::{
    Detail, Ending, HeadSeen, HoldSeen, Item, MadeAs, Natural, Open, Position, SeatSeen, Seen,
    Served, TaskSeen, Text, Thing, Waited,
};

use super::forms;
use crate::machine::{Failed, Machine};
use crate::wait;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Reads `read` as the wire carries it, made by the principal named `principal`, through the
    /// kernel's projection ([`Machine::read`]), and answers what is seen in the wire's words; none
    /// where the projection shows nothing, for an id that names nothing and for a thing its reader
    /// may not see alike. It writes nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a read in a capacity, of a message, a set or a thing this
    /// version does not know, and a seat not written `<role>/<key>`; and whatever
    /// [`Machine::read`] and [`Machine::read_as_owner`] fail with.
    pub async fn viewed(
        &self,
        principal: &Text,
        read: &wire::Read,
    ) -> Result<Option<Seen>, Failed> {
        let of = named(&self.setting.space, &read.of)?;
        if let Named::Message(_) | Named::Set(_) = &of {
            return Err(Failed::NotBuilt(
                "the wire's `Seen` names a task, a seat, a seat's head or a hold; a message and a \
                 set are a later version's"
                    .to_owned(),
            ));
        }
        let seat = if let Named::Seat(seat) = &of {
            Some(seat.clone())
        } else {
            None
        };
        let (acting, reading) = reading(&self.setting.space, principal, read, of)?;
        let shown = self.sight(&acting, &reading).await;
        let seen = match shown {
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(None),
            shown => seen(&shown?)?,
        };
        match (seen, seat) {
            (Some(Seen::Seat(counted)), Some(seat)) => {
                let waiting = self
                    .waiting(&acting, &reading.of(Named::Head(seat)))
                    .await?;
                Ok(Some(Seen::Seat(counted.waiting(waiting))))
            }
            (seen, _) => Ok(seen),
        }
    }

    /// Returns what `reading` shows, made by `acting`, as the seat it names or as the owner.
    async fn sight(&self, acting: &Principal, reading: &Reading) -> Result<Shown, Failed> {
        match reading {
            Reading::Seat(read) => self.read(acting, read).await,
            Reading::Owner(read) => self.read_as_owner(acting, read).await,
        }
    }

    /// Returns the ids of the open tasks that the plane has at the seat whose head `head` reads,
    /// waiting for a holder: each task served to the head, once, at its first place, whose
    /// position its reader reads as `waiting` (§4.5, §4.6). A task its reader may not see is left
    /// out, as a read of it answers nothing.
    async fn waiting(&self, acting: &Principal, head: &Reading) -> Result<Vec<Text>, Failed> {
        let served = match self.sight(acting, head).await {
            Ok(Shown::Head(served)) => served,
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => return Ok(Vec::new()),
            Ok(_) => return Ok(Vec::new()),
            Err(failed) => return Err(failed),
        };
        let mut waiting: Vec<Text> = Vec::new();
        for task in served.iter().filter(|served| served.word == Word::Task) {
            let id = Text::new(&task.fact.0).map_err(|error| {
                Failed::Fault(format!("a task's id `{}`: {error}", task.fact.0))
            })?;
            if waiting.contains(&id) {
                continue;
            }
            let position = match self
                .sight(acting, &head.of(Named::Task(task.fact.clone())))
                .await
            {
                Ok(Shown::Task { position, .. }) => Some(position),
                Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => None,
                Ok(_) => None,
                Err(failed) => return Err(failed),
            };
            if position == Some(Stands::Waiting) {
                waiting.push(id);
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
    /// A [`Failed`]: not built, for a wait in a capacity, on a set or a thing this version does not
    /// know, and a seat not written `<role>/<key>`; and whatever [`Machine::wait`] and
    /// [`Machine::wait_as_owner`] fail with.
    pub async fn waited(
        &self,
        principal: &Text,
        read: &wire::Read,
        seconds: Option<u64>,
    ) -> Result<Waited, Failed> {
        let of = named(&self.setting.space, &read.of)?;
        if let Named::Set(_) = &of {
            return Err(Failed::NotBuilt(
                "a wait on a set: the wire's `Seen` names no set in this version".to_owned(),
            ));
        }
        let (acting, reading) = reading(&self.setting.space, principal, read, of)?;
        let waited = match &reading {
            Reading::Seat(read) => self.wait(&acting, read, seconds.map(Time)).await?,
            Reading::Owner(read) => self.wait_as_owner(&acting, read, seconds.map(Time)).await?,
        };
        Ok(match waited {
            wait::Waited::Ended(seen) => Waited::Ended(each(&seen)?),
            wait::Waited::NotEnded(seen) => Waited::NotEnded(each(&seen)?),
            wait::Waited::Nothing => Waited::Nothing,
        })
    }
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
    if read.capacity.is_some() {
        return Err(Failed::NotBuilt(
            "the machine reads no read from the wire that names a capacity".to_owned(),
        ));
    }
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
/// Not built, for a thing this version does not know, and a seat not written `<role>/<key>`.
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
    Err(Failed::NotBuilt(format!(
        "the machine reads a task, a message, a set, a seat, a seat's head or a hold from the \
         wire, and no other thing: {thing:?}"
    )))
}

/// Returns what each of `seen` is in the wire's words, each a task.
///
/// # Errors
///
/// A fault, where one is nothing or no task, a seat or a head.
fn each(sights: &[Shown]) -> Result<Vec<Seen>, Failed> {
    (sights.iter())
        .map(|one| {
            seen(one)?
                .ok_or_else(|| Failed::Fault("a wait saw nothing among what it names".to_owned()))
        })
        .collect()
}

/// Returns what `seen` is in the wire's words; none, for nothing.
///
/// # Errors
///
/// A fault, where it is what no read the wire names shows, or a count is negative.
fn seen(seen: &Shown) -> Result<Option<Seen>, Failed> {
    Ok(Some(match seen {
        Shown::Nothing => return Ok(None),
        Shown::Task {
            task,
            position,
            unattended,
            showings: _,
        } => {
            let mut seen = task_seen(task, *position);
            seen.unattended = *unattended;
            Seen::Task(seen)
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
        other @ (Shown::Message(_)
        | Shown::Budget(_)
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

/// Returns what is seen of `task` at `position`, and how it ended where it has, not unattended.
fn task_seen(task: &Task, position: Stands) -> TaskSeen {
    let mut seen = TaskSeen::new(match position {
        Stands::Gated => Position::Gated,
        Stands::Waiting => Position::Waiting,
        Stands::Taken => Position::Taken,
        Stands::Working => Position::Working,
        Stands::InputRequired => Position::InputRequired,
        Stands::SetAside => Position::SetAside,
        Stands::Closed => Position::Closed,
    });
    if let Task::Closed(closed) = task {
        let (ending, detail) = ended(closed.ending);
        seen.ending = Some(Open::Known(ending));
        seen.detail = detail.map(Open::Known);
    }
    seen
}

/// Returns how a task ended, and its detail where it has one, in the wire's words (§4.5).
const fn ended(ending: Ended) -> (Ending, Option<Detail>) {
    match ending {
        Ended::Completed(By::Answer) => (Ending::Completed, Some(Detail::Answer)),
        Ended::Completed(By::Report) => (Ending::Completed, Some(Detail::Report)),
        Ended::Completed(By::Attention) => (Ending::Completed, Some(Detail::Attention)),
        Ended::Refused(Reason::Declined) => (Ending::Refused, Some(Detail::Declined)),
        Ended::Refused(Reason::Failed) => (Ending::Refused, Some(Detail::Failed)),
        Ended::Refused(Reason::Gone) => (Ending::Refused, Some(Detail::Gone)),
        Ended::Canceled(Canceled::Party) => (Ending::Canceled, None),
        Ended::Canceled(Canceled::Close) => (Ending::Canceled, Some(Detail::AtTheClose)),
        Ended::Expired => (Ending::Expired, None),
    }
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
