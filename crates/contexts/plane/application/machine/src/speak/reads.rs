// SPDX-License-Identifier: Apache-2.0
//! A read as the wire carries it (`wire::Read`), read as the kernel's through `Project` (§8.3) and
//! answered in the wire's words: what is seen (`wire::Seen`), or nothing, as for an id that names
//! nothing; and a wait, the same read held open (§1.3), answered `wire::Waited`
//! (`speak/reads/waits.rs`).
//!
//! A read is made as the seat its `as` names, through the kernel's `Project`; or as `"owner"`, the
//! scope's owner, which holds no seat, through its `OwnerProject`, which reads every task of its
//! scope at the grade of the envelope and the `owner` seat's head; a wait is made either way. A
//! read that names a capacity stops as not built.
//! A read of what its reader may not see answers nothing, as an id that names nothing does, so
//! that no answer says the thing exists; the kernel says which stops those are
//! (`kernel::project::unseen`). What is seen of a task, a message, a seat, a seat's head or its
//! news, or a hold its reader holds travels, the news with what each item is
//! (`speak/reads/news.rs`), a task with its messages by their ids (`speak/reads/task.rs`) and each
//! custody it has had (`speak/reads/custodies.rs`), a message with what it says where its reader
//! reads it at the grade of content (`speak/message.rs`), and a hold with its incarnation, which a
//! replica presents to join it (§3.3); an address's card is the machine's own read, which the
//! projection has no part in (`speak/cards.rs`), so it is shown whatever its read is made as; a
//! gated act is shown to its author alone, with its plan and what its act said
//! (`speak/planned.rs`), as the kernel decides, and another seat reads a plan as no such act, as
//! the kernel answers it (§5, §8.1); a registration's door is shown to its registrant alone, as the
//! kernel decides, with what waits behind it (`speak/doors.rs`); a read of a set, which the wire's
//! `Seen` names no word for in this version, stops as not built before anything is read, and so
//! does a wait on one. A wait on a message is answered each task it opened that the waiter sees
//! (§4.7), and a wait says which message is a task's answer as a read of the task does. A wait on
//! its waiter's own seat is answered `waiting` once a task waits there for a holder, and refused
//! `not_holder` to a principal that does not attend the seat (`speak/reads/seat.rs`). The
//! operator's read of a space's health is in `speak/reads/health.rs`, and what a collector of its
//! metrics is given, the same read with the refusals the store counted, in
//! `speak/reads/metrics.rs`; and what a send's receipt says of its addresses nobody holds, in
//! `speak/reads/unheld.rs`.

mod changes;
mod custodies;
mod health;
pub(super) mod mark;
mod metrics;
mod news;
mod page;
mod seat;
mod sent;
mod task;
mod unheld;
mod waits;
mod with_messages;

pub use health::Health;
pub use metrics::Metrics;
pub use sent::{Naming, SentTask, TasksSent};
pub(super) use task::ended;
pub use waits::Awaited;
pub use with_messages::TaskWithMessages;

use kernel::project::owner::OwnerRead;
use kernel::project::{self, Read, Reader, Seen as Shown, Thing as Named};
use kernel::shape::ledger::{Id, Name, Space};
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::seats::Seat;
use kernel::shape::turn::{Item as Word, Served as Given};
use store::{Anchor, Beside, Followers, Ledger};
use wire::{
    Content, HeadSeen, HoldSeen, Item, MadeAs, Natural, SeatSeen, Seen, Served, Text, Thing,
};

use super::forms;
use super::message::{Viewed, message_seen};
use super::planned;
use crate::machine::{Failed, Machine};
use crate::project::Told;
use page::{Call, List, Page};
use seat::Order;

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Reads `read` as the wire carries it, made by the principal named `principal`, through the
    /// kernel's projection ([`Machine::read`]), and answers what is seen in the wire's words; none
    /// where the projection shows nothing, for an id that names nothing and for a thing its reader
    /// may not see alike. It writes nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, for a read in a capacity, of a set or a thing this version does not
    /// know; a refusal worded `malformed`, for a seat not written `<role>/<key>` and an `after` that
    /// is no `more` of the same read; and whatever [`Machine::read`] and [`Machine::read_as_owner`] fail with.
    pub async fn viewed(
        &self,
        principal: &Text,
        read: &wire::Read,
    ) -> Result<Option<Seen>, Failed> {
        let mut page = Page::of(Call::Read, read)?;
        if let Thing::Card(seat) = &read.of {
            uncapacitated(read)?;
            return Ok(self.carded(seat).await?.map(Seen::Card));
        }
        let of = named(&self.setting.space, &read.of)?;
        if let Named::Set(_) = &of {
            return Err(Failed::NotBuilt(
                "the wire's `Seen` names a task, a message, a seat, a seat's head, a seat's \
                 news, a hold, a gated act, a registration's door or an address's card; a set is a later \
                 version's"
                    .to_owned(),
            ));
        }
        let (acting, reading, seat) = seated(&self.setting.space, principal, read, of)?;
        if let Some(seat) = seat {
            let order = Order::Head(&mut page);
            let now = self.seat_now(&acting, &reading, &seat, order).await?;
            return Ok(now.map(Seen::Seat));
        }
        if let (Thing::Door(_), Reading::Seat(read)) = (&read.of, &reading) {
            return Ok(self.door_seen(&acting, read).await?.map(Seen::Door));
        }
        match self.sight(&acting, &reading).await {
            Err(Failed::NotBuilt(stop)) if project::unseen(&stop) => Ok(None),
            shown => {
                let (shown, told) = shown?;
                if let (Named::News(seat), Shown::News(news)) = (reading.named(), &shown) {
                    let news = news.clone();
                    let seen = self.news_seen(&acting, seat, news, &mut page).await?;
                    return Ok(Some(Seen::News(seen)));
                }
                let mut seen = self.worded(&acting, &shown, told.as_ref()).await?;
                if let Some(Seen::Head(head)) = &mut seen {
                    let items = std::mem::take(&mut head.items);
                    let placed = (0..).map(|place| [place]).zip(items);
                    head.items = page.cut(List::Items, placed.collect());
                    head.more = page.more()?;
                }
                Ok(seen)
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
    /// `told` its reader, and a task with its answer where one ended it and each custody it has had; none, for nothing, and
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
            seen.custodies = self.custodies_of(acting, task).await?;
        }
        Ok(seen)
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
    /// Returns what it reads.
    const fn named(&self) -> &Named {
        match self {
            Self::Seat(read) => &read.of,
            Self::Owner(read) => &read.of,
        }
    }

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
/// Not built, for a read in a capacity or made as another form than these; a refusal worded `malformed`,
/// for a seat not written `<role>/<key>`.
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
            seat: forms::seat(space, "`as`", seat)?,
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
/// Not built, for a thing this version does not know and an address's card, which the kernel reads
/// none of: a read of one is answered before this, so what is left is a wait on one; a refusal worded
/// `malformed`, for a seat not written `<role>/<key>`.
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
        return forms::seat(space, "`of`", seat).map(Named::Seat);
    }
    if let Thing::Head(seat) = thing {
        return forms::seat(space, "`of`", seat).map(Named::Head);
    }
    if let Thing::News(seat) = thing {
        return forms::seat(space, "`of`", seat).map(Named::News);
    }
    if let Thing::Hold(hold) = thing {
        return Ok(Named::Hold(id(hold)));
    }
    if let Thing::Gated(gated) = thing {
        return Ok(Named::Gated(id(gated)));
    }
    if let Thing::Door(registration) = thing {
        return Ok(Named::Door(id(registration)));
    }
    if let Thing::Card(_) = thing {
        return Err(Failed::NotBuilt(
            "a wait names a message, a task or a set (§1.3), and never an address's card"
                .to_owned(),
        ));
    }
    Err(Failed::NotBuilt(format!(
        "the machine reads a task, a message, a set, a seat, a seat's head, a seat's news, a hold, \
         a gated act, a registration's door or an address's card from the wire, and no other thing: {thing:?}"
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
            return Ok(message_seen(message, told, Viewed::Read)?.map(Seen::Message));
        }
        Shown::Seat {
            unattended,
            gated,
            vacant: _,
        } => Seen::Seat(SeatSeen::new(
            seat::count(*unattended)?,
            seat::count(*gated)?,
        )),
        Shown::Head(served) => Seen::Head(HeadSeen::new(
            served.iter().map(given).collect::<Result<_, _>>()?,
        )),
        Shown::Hold { hold, tokens: _ } => Seen::Hold(held(hold)?),
        Shown::Gated(gated) => Seen::Gated(planned::seen(gated, said(gated, told)?)?),
        other @ (Shown::News(_)
        | Shown::Budget(_)
        | Shown::Turn { .. }
        | Shown::Set(_)
        | Shown::Door { .. }
        | Shown::Wakes(_)) => {
            return Err(Failed::Fault(format!(
                "a read the wire names showed {other:?}"
            )));
        }
    }))
}

/// Returns what the gated act `gated` says, as the wire's `text`, from what its act `told` its
/// author; none where nothing is told.
///
/// # Errors
///
/// Not built, where the content kept with its act's entry is no JSON text the wire carries.
fn said(gated: &kernel::shape::act::Gated, told: Option<&Told>) -> Result<Option<Content>, Failed> {
    let Some(told) = told else {
        return Ok(None);
    };
    serde_json::from_slice(&told.content).map(Some).map_err(|error| {
        Failed::NotBuilt(format!(
            "the content kept with the gated act `{}` is no JSON text the wire carries: {error}",
            kernel::time::gated::id(gated).0
        ))
    })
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
