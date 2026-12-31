// SPDX-License-Identifier: Apache-2.0
//! A wait (§1.3): a read held open through the kernel's `Project` (§8.3), or its `OwnerProject` for
//! a wait made as the scope's owner, until what it names has ended or its deadline passes. It
//! writes nothing, keeps nothing and takes no revision; whether the waiter may see the thing,
//! whether it has ended and how, are each the projection's. A task set aside has not ended (§4.5).
//!
//! A wait reads the thing at the head, is held by the space's follower, and reads it again, so
//! that no ending lands unseen between its first read and its hold; then it reads again only when
//! the follower wakes it: an entry named what it waits on, its deadline came, or the follower
//! started again. What it names:
//! - a task, which has ended once it reads `closed`;
//! - a set, once it has closed;
//! - a message, which has no ending of its own (§4.1): `wait` names it and acts on every copy
//!   (§4.7), so it has ended once each task it opened that the waiter sees has, and one that opened
//!   none has nothing to wait on. Under a line the root is its set, which the machine spells none
//!   of, so no such message lands.
//!
//! A waiter the projection shows nothing of the thing, a stranger or a reader whose sight of it is
//! not built, is answered at once as for an id that names nothing, so that neither the answer nor
//! its time says whether the thing exists.
//!
//! The store's time is in whole seconds, and a wait begins somewhere inside the second its first
//! look reads. So a wait of a length runs out only once the store's time is past that length after
//! the second it began in: on the system's clock it is answered at least its length after it began
//! and less than a second later than that, never early. A wait of no length is a read, answered at
//! its first look.

use kernel::project::owner::{OwnerProject, OwnerRead};
use kernel::project::{Project, Read, Seen, Thing};
use kernel::saying::task::Position;
use kernel::saying::{set, task};
use kernel::shape::{
    ask::kind,
    ledger::{Bookmark, Id, Time},
    parties::Principal,
};
use store::{Anchor, Beside, Ledger};

use crate::converse::{AGAIN, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::follower::On;
use crate::machine::{Failed, Machine};

/// A wait's length where its caller states none, in the store's seconds.
pub const DEFAULT: Time = Time(60);

/// The longest a wait is held, in the store's seconds: a longer one is held this long.
pub const CEILING: Time = Time(300);

/// What a wait waits for: what it names to end, or to end or ask (§1.3, §4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Until {
    /// Until it has ended.
    Ended,
    /// Until it has ended, or a task of it reads input-required: a question on it is open.
    Asked,
}

/// What a wait answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waited {
    /// What it names has ended: what the waiter sees of it, read at one head. A task or a set
    /// itself; for a message, each task it opened that the waiter sees, in the order its send
    /// opened them.
    Ended(Vec<Seen>),
    /// A wait until asked: what it names has not ended and asks, a task, or for a message
    /// every task it opened has ended or asks and one asks; what the waiter sees, as `Ended` says.
    Asked(Vec<Seen>),
    /// Its deadline passed first: what the waiter sees of it as it stands, as `Ended` says. Its
    /// caller waits again.
    NotEnded(Vec<Seen>),
    /// The waiter sees nothing of it: no fact has the id, or the projection shows the waiter none;
    /// one answer for both.
    Nothing,
}

/// Who a wait reads as, with what it names: a seat, through the kernel's `Project`, or the
/// scope's owner, through its `OwnerProject` (§8.3).
#[derive(Clone, Debug)]
pub(crate) enum Waiter {
    /// A read as a seat.
    Seat(Read),
    /// A read as the scope's owner.
    Owner(OwnerRead),
}

impl Waiter {
    /// What it names.
    const fn of(&self) -> &Thing {
        match self {
            Self::Seat(read) => &read.of,
            Self::Owner(read) => &read.of,
        }
    }

    /// The same reader's read of `of`.
    fn on(&self, of: Thing) -> Self {
        match self {
            Self::Seat(read) => Self::Seat(Read {
                reader: read.reader.clone(),
                of,
            }),
            Self::Owner(read) => Self::Owner(OwnerRead {
                credential: read.credential.clone(),
                space: read.space.clone(),
                of,
            }),
        }
    }
}

/// What one look at the thing saw, at one head.
enum Look {
    /// Nothing the waiter sees.
    Nothing,
    /// It has ended.
    Ended(Vec<Seen>),
    /// It asks, waited until it ends or asks.
    Asked(Vec<Seen>),
    /// It has not ended, and the facts whose entries may end it.
    Open(Vec<Seen>, Vec<Id>),
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Waits as `acting` until what `read` names has ended, or `length` has passed, at most
    /// [`CEILING`] and [`DEFAULT`] where none is given, by the store's time, counted from the end
    /// of the second it began in; it writes nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: not built, where `read` names no message, task or set, or the store reads at
    /// another era than the anchor's; a fault, where a read's answers do not fit together; and the
    /// store's error, where a call fails, a held wait among them when its follower fails and its
    /// store does not answer: "not ended" would tell a position it cannot read; its `unavailable`
    /// where the head moves under 64 looks in a row. A call that is dropped is let go by the
    /// follower.
    pub async fn wait(
        &self,
        acting: &Principal,
        read: &Read,
        length: Option<Time>,
    ) -> Result<Waited, Failed> {
        self.wait_by(acting, &Waiter::Seat(read.clone()), (length, Until::Ended))
            .await
    }

    /// Waits as `acting`, made as the scope's owner, until what `read` names has ended, or
    /// `length` has passed, as [`Machine::wait`] holds a wait (§1.3, §8.3); it writes nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::wait`].
    pub async fn wait_as_owner(
        &self,
        acting: &Principal,
        read: &OwnerRead,
        length: Option<Time>,
    ) -> Result<Waited, Failed> {
        self.wait_by(acting, &Waiter::Owner(read.clone()), (length, Until::Ended))
            .await
    }

    /// Holds the wait `read` makes, as `acting`, as [`Machine::wait`] says, until what it names
    /// has ended or, where `until` says, asks.
    pub(crate) async fn wait_by(
        &self,
        acting: &Principal,
        read: &Waiter,
        (length, until): (Option<Time>, Until),
    ) -> Result<Waited, Failed> {
        let length = length.unwrap_or(DEFAULT).min(CEILING);
        let (on, began) = match self.look(acting, read, until).await? {
            (Look::Open(seen, _), _) if length.0 == 0 => return Ok(Waited::NotEnded(seen)),
            (Look::Open(_, on), now) => (on, now),
            (Look::Ended(seen), _) => return Ok(Waited::Ended(seen)),
            (Look::Asked(seen), _) => return Ok(Waited::Asked(seen)),
            (Look::Nothing, _) => return Ok(Waited::Nothing),
        };
        let deadline = Time(began.0.saturating_add(length.0).saturating_add(1));
        let mut listening = self.follower.listen(On::Facts(on), deadline);
        loop {
            match self.look(acting, read, until).await? {
                (Look::Open(seen, _), now) if now >= deadline => {
                    return Ok(Waited::NotEnded(seen));
                }
                (Look::Open(..), _) => {}
                (Look::Ended(seen), _) => return Ok(Waited::Ended(seen)),
                (Look::Asked(seen), _) => return Ok(Waited::Asked(seen)),
                (Look::Nothing, _) => return Ok(Waited::Nothing),
            }
            (&mut listening).await;
        }
    }

    /// Looks at what `read` names once, at one head read at the store's time, and says that time.
    async fn look(
        &self,
        acting: &Principal,
        read: &Waiter,
        until: Until,
    ) -> Result<(Look, Time), Failed> {
        for _ in 0..AGAIN {
            let now = self.store.time().await.map_err(Failed::Store)?;
            match self.looked(acting, read, now, until).await {
                Ok(look) => return Ok((look, now)),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// What one look at `now` sees of what `read` names.
    async fn looked(
        &self,
        acting: &Principal,
        read: &Waiter,
        now: Time,
        until: Until,
    ) -> Result<Look, Halt> {
        if let Thing::Hold(_)
        | Thing::Seat(_)
        | Thing::Head(_)
        | Thing::News(_)
        | Thing::Budget(..)
        | Thing::Turn(..)
        | Thing::Gated(_)
        | Thing::Door(_) = read.of()
        {
            return Err(Halt::Failed(Failed::NotBuilt(
                "a wait names a message, a task or a set (§1.3)".to_owned(),
            )));
        }
        let Some((seen, at)) = self.seen(acting, read, now).await? else {
            return Ok(Look::Nothing);
        };
        Ok(match (read.of(), seen) {
            (Thing::Task(id), seen @ Seen::Task { .. }) | (Thing::Set(id), seen @ Seen::Set(_)) => {
                match stands(&seen, until) {
                    Stands::Ended => Look::Ended(vec![seen]),
                    Stands::Asked => Look::Asked(vec![seen]),
                    Stands::Open => Look::Open(vec![seen], vec![id.clone()]),
                }
            }
            (Thing::Message(id), Seen::Message(_)) => {
                self.copies_seen(acting, read, (id, at), (now, until))
                    .await?
            }
            (_, other) => return Err(unlike(read.of(), &other)),
        })
    }

    /// What the projection shows `acting` of what `read` names at `now`, with the head it read
    /// at; none where it shows nothing: no fact has the id, or it stopped at a check of who reads.
    async fn seen(
        &self,
        acting: &Principal,
        read: &Waiter,
        now: Time,
    ) -> Result<Option<(Seen, Bookmark)>, Halt> {
        let conversed = match read {
            Waiter::Seat(read) => {
                self.converse::<Project>(read, acting, &UNASSERTED, now)
                    .await?
            }
            Waiter::Owner(read) => {
                self.converse::<OwnerProject>(read, acting, &UNASSERTED, now)
                    .await?
            }
        };
        Ok(match conversed {
            Conversed::Gave {
                output: Seen::Nothing,
                ..
            }
            | Conversed::Stopped(_) => None,
            Conversed::Gave { output, asking, .. } => {
                let (_, head) = asking
                    .pinned
                    .ok_or_else(|| Halt::fault("a read pinned no head".to_owned()))?;
                Some((output, head))
            }
        })
    }

    /// What a look sees of the message `id`, which the projection showed at `at`: each task it
    /// opened, read through the projection as `read`'s reader at that same head.
    async fn copies_seen(
        &self,
        acting: &Principal,
        read: &Waiter,
        (id, at): (&Id, Bookmark),
        (now, until): (Time, Until),
    ) -> Result<Look, Halt> {
        let copies = self.opened(acting, id, at, now).await?;
        let mut seen = Vec::new();
        let (mut open, mut asked) = (Vec::new(), false);
        for copy in copies {
            let of = read.on(Thing::Task(copy.clone()));
            match self.seen(acting, &of, now).await? {
                Some((_, other)) if other != at => return Err(Halt::Moved),
                Some((found @ Seen::Task { .. }, _)) => {
                    match stands(&found, until) {
                        Stands::Ended => {}
                        Stands::Asked => asked = true,
                        Stands::Open => open.push(copy),
                    }
                    seen.push(found);
                }
                Some((other, _)) => return Err(unlike(of.of(), &other)),
                None => {}
            }
        }
        Ok(match (open.is_empty(), asked) {
            (true, false) => Look::Ended(seen),
            (true, true) => Look::Asked(seen),
            (false, _) => Look::Open(seen, open),
        })
    }

    /// The tasks the message `id` opened, in its send's order, as the machine answers the
    /// kernel's question of its copies, read at `at`.
    async fn opened(
        &self,
        acting: &Principal,
        id: &Id,
        at: Bookmark,
        now: Time,
    ) -> Result<Vec<Id>, Halt> {
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        let mut known = kernel::shape::ask::Answers::default();
        self.copies(&mut asking, id, &mut known).await?;
        if asking.pinned.is_some_and(|(_, head)| head != at) {
            return Err(Halt::Moved);
        }
        Ok((known.get::<kind::Copies>(id).into_iter().flatten())
            .map(|copy| task::id(copy).clone())
            .collect())
    }
}

/// Where what a wait names stands, for the wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stands {
    /// It has ended.
    Ended,
    /// It asks, and the wait is until it asks.
    Asked,
    /// Neither.
    Open,
}

/// Returns where what the projection showed stands for a wait `until`: ended, a task or a set
/// closed; asked, a task input-required where the wait is until it asks; and else open.
fn stands(seen: &Seen, until: Until) -> Stands {
    let asks = matches!(
        seen,
        Seen::Task {
            position: Position::InputRequired,
            ..
        }
    );
    match (ended(seen), asks, until) {
        (true, _, _) => Stands::Ended,
        (false, true, Until::Asked) => Stands::Asked,
        (false, false, Until::Asked | Until::Ended) | (false, true, Until::Ended) => Stands::Open,
    }
}

// jscpd:ignore-start: the closed sum of what a reader sees, matched in full as the workspace asks;
// the replayer's spelling of a set's head matches the same cases for its own sake
/// Returns whether what the projection showed has ended: a task closed, or a set closed.
fn ended(seen: &Seen) -> bool {
    match seen {
        Seen::Task { position, .. } => *position == Position::Closed,
        Seen::Set(found) => !set::open(found),
        Seen::Nothing
        | Seen::Hold { .. }
        | Seen::Seat { .. }
        | Seen::Head(_)
        | Seen::News(_)
        | Seen::Message(_)
        | Seen::Budget(_)
        | Seen::Turn { .. }
        | Seen::Gated(_)
        | Seen::Door { .. }
        | Seen::Wakes(_) => false,
    }
}
// jscpd:ignore-end

/// The fault of a read of `what` that showed `seen`, of another kind.
fn unlike(what: &Thing, seen: &Seen) -> Halt {
    Halt::fault(format!("a read of {what:?} showed {seen:?}"))
}
