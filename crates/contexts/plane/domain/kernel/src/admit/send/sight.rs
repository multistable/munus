// SPDX-License-Identifier: Apache-2.0
//! Who sees a thread (§4.3, §4.7, §8.3), one rule derived from what the plane already lets a seat
//! do: as the seat an act is made as, a party sees a thread exactly when the plane would let it, as
//! that seat, act on the thread or read it. A task, as its sender's seat; as a seat that may take
//! it, its own or one that holds a hold that covers it; as the seat a custody of it was held as; as
//! a seat whose role carries the power to witness; and as any seat of the scope's owner or of the
//! principal that declared the role of its seat, which may assign it again once it is set aside
//! (§4.5, §12). A meter's recorder, which may record a cost on every task, is not built here, as
//! meters are not. A set, as the seat it was sent as; for an ask, as the seat it is served at or a
//! member seat, or one that holds either; for copies, as any seat that sees one of them. A message,
//! as the seat it was said as, a seat it is to or one that holds it, a seat of its audience, and
//! any seat that sees a task it opened or joined.
//!
//! A hold that sight rests on is brought up to date first (§8.1, step 4): one past its lease or
//! term lets nothing be seen, and its end, its author's own fact, is what a refusal carries. Every
//! hold that sight of a thread may rest on, each live hold the seat holds that covers one of the
//! thread's seats, is brought up to date with its author's registration before any is judged or
//! anything looked up, all in the order of the takes that began them (§8.2), and again while a
//! pass records an end, until none is left to end, whatever the others give: so what is recorded
//! depends neither on the order of the clauses, nor on the order of the seats, nor on which hold
//! is the registration, and a seat holds another while any of its holds of it survives.

use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due::{self, Fallen};
use crate::admit::task::covered;
use crate::saying::{ask, on, set as owing, task as read};
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Bookmark, Name, Space, Time};
use crate::shape::parties::{Party, Principal};
use crate::shape::rules::Scope;
use crate::shape::saying::{Message, Set};
use crate::shape::seats::{Live, Seat};
use crate::shape::task::Task;

/// The power whose holders may act on every task, and so see it (§6.3, §12).
const WITNESS: &str = "witness";

/// Whether the seat that looks is a task's seat or holds a live hold of it, brought up to date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seated {
    /// It is the task's seat, or holds it.
    At,
    /// It is neither.
    Away,
}

/// A thread whose sight a seat may be asked: a task, a set or a message (§8.3).
#[derive(Clone, Copy, Debug)]
pub enum Thread<'t> {
    /// A task.
    Task(&'t Task),
    /// A set.
    Set(&'t Set),
    /// A message.
    Message(&'t Message),
}

/// Who looks, and when: the principal, the seat it acts as, the space it acts in, the revision its
/// answers are read at and the time of the act.
pub struct Seer<'a> {
    /// The principal.
    pub principal: &'a Principal,
    /// The space it acts in, whose owner sees every task.
    pub space: &'a Space,
    /// The seat it acts as.
    pub seat: &'a Seat,
    /// The revision its answers are read at.
    pub at: Bookmark,
    /// The time of the act.
    pub now: Time,
}

impl Seer<'_> {
    /// Returns every live hold the seat holds that covers one of `seats` other than itself, in the
    /// order of the takes that began them.
    ///
    /// # Errors
    ///
    /// As [`covered::covering`].
    fn covering<'r>(&self, seats: &[&Seat], round: &mut Round<'r>) -> Result<Vec<&'r Live>, Stop> {
        let others: Vec<&Seat> = seats
            .iter()
            .copied()
            .filter(|of| *of != self.seat)
            .collect();
        if others.is_empty() {
            return Ok(Vec::new());
        }
        covered::covering(self.seat, &others, round)
    }

    /// Brings up to date every live hold the seat holds that covers one of `seats`, in the order of
    /// the takes that began them, adding what falls due on them to `fallen`.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a hold of a role
    /// that is not declared.
    fn bring(
        &self,
        seats: &[&Seat],
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<(), Stop> {
        let lives = self.covering(seats, round)?;
        *fallen = covered::brought(&lives, core::mem::take(fallen), self.at, self.now, round)?;
        Ok(())
    }

    /// Returns what falls due by the act's time on `chains`, every registration by which its
    /// author attends the seat, and on every live hold the seat holds that covers a seat that sight
    /// of `thread` rests on: step 4's holds of an act that asks sight, all brought up to date
    /// together in the order of the takes that began them, each registration by its own, until
    /// none is left to end (`covered::brought`; §8.1, step 4; §8.2; §8.3): a hold taken before
    /// the registration, and brought while it stood, lapses once it ends, where presence breaks
    /// its lease (§3.2). They are recorded before the seat it is made as is judged again and
    /// before anything it names is looked up or judged, so that an author whose registration ended
    /// on its way is refused with their ends too, its own facts, and a lookup that misses keeps
    /// them as well.
    ///
    /// # Errors
    ///
    /// As [`Seer::bring`], and [`Stop::Ask`] where the seats of `thread` are not known.
    pub fn rests(
        &self,
        chains: &[&Live],
        thread: Thread<'_>,
        round: &mut Round<'_>,
    ) -> Result<Fallen, Stop> {
        let seats = rested_on(thread, round)?;
        let mut lives: Vec<&Live> = self.covering(&seats.iter().collect::<Vec<_>>(), round)?;
        lives.extend(chains);
        lives.sort_by_key(|live| due::taken(live));
        covered::brought(&lives, Fallen::default(), self.at, self.now, round)
    }

    /// Returns whether the seat is `of`, or holds a live hold that covers it once every such hold
    /// is brought up to date, adding what falls due on them to `fallen`.
    ///
    /// # Errors
    ///
    /// As [`Seer::bring`].
    fn at(&self, of: &Seat, fallen: &mut Fallen, round: &mut Round<'_>) -> Result<bool, Stop> {
        if self.seat == of {
            return Ok(true);
        }
        self.bring(&[of], fallen, round)?;
        let lives = covered::covering(self.seat, &[of], round)?;
        Ok(covered::chosen(&lives, of, fallen).is_some())
    }

    /// Returns whether the seat's role carries the power to witness.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where its role is not known.
    fn witnesses(&self, round: &mut Round<'_>) -> Result<bool, Stop> {
        Ok(round
            .need::<kind::Role>(self.seat.role.clone())?
            .as_ref()
            .is_some_and(|role| role.carries.contains(&Name(WITNESS.into()))))
    }

    /// Returns whether the principal held a custody of `found` as the seat, now or before.
    fn held(&self, found: &Task) -> bool {
        read::custody(found)
            .into_iter()
            .chain(
                read::history(found)
                    .formers
                    .iter()
                    .map(|former| &former.custody),
            )
            .any(|custody| on::is(&custody.custodian, self.principal, self.seat))
    }

    /// Returns whether the principal may assign `found` again once it is set aside, and so sees it
    /// as any seat it acts as: the scope's owner, or the principal that declared the role of the
    /// task's seat (§4.5, §12).
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where the owner or the role is not known.
    fn assigns(&self, found: &Task, round: &mut Round<'_>) -> Result<bool, Stop> {
        let owner = round.need::<kind::Owner>(Scope::Space(self.space.clone()))?;
        if owner.as_ref() == Some(self.principal) {
            return Ok(true);
        }
        Ok(round
            .need::<kind::Role>(read::to(found).role.clone())?
            .as_ref()
            .is_some_and(|role| &role.declarer == self.principal))
    }

    /// Returns whether the seat sees the task `found`, where `seated` says whether it is the task's
    /// seat or holds it, brought up to date: as its sender's seat, its own seat or a holder of it, a
    /// former or present custodian, or a witness; or as a seat of the scope's owner or of the
    /// declarer of its seat's role.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known.
    pub fn task_by(
        &self,
        found: &Task,
        seated: Seated,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let sender = matches!(read::sender(read::envelope(found)), Some(Party::Seat(seat)) if seat == self.seat);
        if sender || seated == Seated::At || self.held(found) || self.witnesses(round)? {
            return Ok(true);
        }
        self.assigns(found, round)
    }

    /// Returns whether the seat sees the task `found`, the hold of its seat brought up to date.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    pub fn task(
        &self,
        found: &Task,
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let seated = if self.at(read::to(found), fallen, round)? {
            Seated::At
        } else {
            Seated::Away
        };
        self.task_by(found, seated, round)
    }

    /// Returns whether the seat sees any of `found`, every hold of their seats brought up to date
    /// first.
    fn tasks(
        &self,
        found: &[Task],
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let seats: Vec<&Seat> = found.iter().map(read::to).collect();
        self.bring(&seats, fallen, round)?;
        let mut sees = false;
        for each in found {
            sees |= self.task(each, fallen, round)?;
        }
        Ok(sees)
    }

    /// Returns whether the seat is one of `seats` or holds one, every hold brought up to date first.
    fn among(
        &self,
        seats: &[Seat],
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        self.bring(&seats.iter().collect::<Vec<_>>(), fallen, round)?;
        let mut sees = false;
        for seat in seats {
            sees |= self.at(seat, fallen, round)?;
        }
        Ok(sees)
    }

    /// Returns whether the seat sees the set `found`.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    pub fn set(
        &self,
        found: &Set,
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let sender = owing::sender(found).0 == self.seat;
        let sees = if ask::asked(found).is_some() {
            let seats = rested_on(Thread::Set(found), round)?;
            self.among(&seats, fallen, round)?
        } else {
            let copies = round
                .need::<kind::Copies>(owing::root(found).clone())?
                .clone();
            self.tasks(&copies, fallen, round)?
        };
        Ok(sender || sees)
    }

    /// Returns whether the seat sees the message `found`, `fallen` holding what [`Seer::rests`]
    /// brought for it, every hold its sight rests on.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] for a seat whose
    /// role is not declared.
    pub fn message(
        &self,
        found: &Message,
        fallen: &mut Fallen,
        round: &mut Round<'_>,
    ) -> Result<bool, Stop> {
        let named = said_or_read(&found.envelope, self.seat);
        let addresses = addressed(found);
        let copies = round.need::<kind::Copies>(found.id.clone())?.clone();
        let joined = joined_to(found, round)?;
        let to = self.among(&addresses, fallen, round)?;
        let opened = self.tasks(&copies, fallen, round)?;
        let joined = match joined {
            Some(task) => self.task(&task, fallen, round)?,
            None => false,
        };
        Ok(named || to || opened || joined)
    }
}

/// Names the reads that sight of the ask `found` needs, as the seat `made` is made as: its message,
/// the holds of that seat, and the role of each of the ask's seats, the seat asked once its message
/// is known.
pub fn reads(made: &Made, found: &Set, round: &mut Round<'_>) {
    let (Some(seat), Some(asked)) = (&made.seat, ask::asked(found)) else {
        return;
    };
    let mut seats = asked.expected.clone();
    if let Some(Some(message)) = round.read::<kind::Message>(owing::root(found).clone()) {
        seats.extend(addressed(message));
    }
    round.read::<kind::Held>(seat.clone());
    for of in seats.into_iter().filter(|of| of != seat) {
        round.read::<kind::Role>(of.role.clone());
    }
}

/// Returns the seats whose holds sight of `thread` may rest on: a task's seat; an ask's seats and
/// those its message is to; the seats of a set of copies; and the seats a message is to, and those
/// of the tasks it opened or joined.
///
/// # Errors
///
/// [`Stop::Ask`] where a message, copies or a task it rests on is not known.
fn rested_on(thread: Thread<'_>, round: &mut Round<'_>) -> Result<Vec<Seat>, Stop> {
    Ok(match thread {
        Thread::Task(found) => alloc::vec![read::to(found).clone()],
        Thread::Set(found) => {
            let root = owing::root(found).clone();
            if let Some(asked) = ask::asked(found) {
                let mut seats = asked.expected.clone();
                if let Some(message) = round.need::<kind::Message>(root)? {
                    seats.extend(addressed(message));
                }
                seats
            } else {
                let copies = round.need::<kind::Copies>(root)?;
                copies.iter().map(read::to).cloned().collect()
            }
        }
        Thread::Message(found) => {
            let copies = round.need::<kind::Copies>(found.id.clone())?.clone();
            let joined = joined_to(found, round)?;
            (addressed(found).into_iter())
                .chain(copies.iter().map(read::to).cloned())
                .chain(joined.iter().map(read::to).cloned())
                .collect()
        }
    })
}

/// Returns the seats `message` is to: one seat, or each seat of a selection ([`Party::seats`]).
fn addressed(message: &Message) -> Vec<Seat> {
    message.to.seats().to_vec()
}

/// Returns whether `seat` is a seat `envelope` names as its author's, or one of its audience.
fn said_or_read(envelope: &Envelope, seat: &Seat) -> bool {
    let is = |party: &Party| matches!(party, Party::Seat(named) if named == seat);
    let from = read::sender(envelope).is_some_and(is);
    from || envelope.audience.parties.iter().any(is)
}

/// Returns the task `message` joined, where it joined one: the task it is about, holding it among
/// the messages that joined it (§4.3).
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known.
fn joined_to(message: &Message, round: &mut Round<'_>) -> Result<Option<Task>, Stop> {
    let Some(about) = &message.envelope.about else {
        return Ok(None);
    };
    Ok(round
        .need::<kind::Task>(about.fact.clone())?
        .as_ref()
        .filter(|found| read::history(found).joined.contains(&message.id))
        .cloned())
}
