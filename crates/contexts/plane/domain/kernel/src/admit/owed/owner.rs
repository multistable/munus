// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat (§1.1, §2): only the owner acts so. An act made as no seat
//! that the seat path would refuse `not_holder` whoever made it, the act of the party a thing is
//! owed to, of a task's holder, or on an ask, comes here from `Admit` whatever it names
//! ([`Seatless`]), so that one place decides it: any other party is refused `not_holder` before
//! anything is read of what it names, and the owner's act is decided as the text's table of the
//! places that read two ways states and the reference model decides it, or stops as not built
//! where the kernel cannot decide it so.

use crate::acts::{Answering, Asking, Canceling, Made, Releasing, Stated, Taking};
use crate::admit::due;
use crate::admit::entry::refused;
use crate::admit::send::ask::addition;
use crate::admit::task::fallen;
use crate::saying::ask::{self, Addition};
use crate::saying::set as owing;
use crate::saying::task as read;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::Id;
use crate::shape::parties::Principal;
use crate::shape::rules::Scope;

/// An act made as no seat that the scope's owner's rule decides here, by what it names; closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seatless<'a> {
    /// A `cancel` or an `amend` of a task, an act of the party it is owed to.
    Owed(&'a Id),
    /// A `cancel` of a message, the root of its copies.
    Message(&'a Id),
    /// A `cancel` of a set.
    Set(&'a Id),
    /// An act of a task's holder on it: a `take`, a `report`, a `refuse`, a `release` or an
    /// `answer` of it.
    Held,
    /// A `take` of the amendment offered of a task, by the task's id.
    Amendment(&'a Id),
    /// An `answer` of an ask.
    Answer,
    /// An addition to an ask.
    Addition(&'a Addition),
}

impl<'a> Seatless<'a> {
    /// Returns what `made` states, where it is made as no seat and its act is decided here; none
    /// for an act made as a seat, and for one whose own checks decide it made as no seat: a take of
    /// a seat in its taker's own name, and each act the owner may make so by its own rule.
    #[must_use]
    pub fn of(made: &'a Made) -> Option<Self> {
        if made.seat.is_some() {
            return None;
        }
        match &made.stated {
            Stated::Cancel(Canceling::Task(id)) => Some(Self::Owed(id)),
            Stated::Amend(amend) => Some(Self::Owed(&amend.task)),
            Stated::Cancel(Canceling::Message(id)) => Some(Self::Message(id)),
            Stated::Cancel(Canceling::Set(id)) => Some(Self::Set(id)),
            Stated::Take(Taking::Task(_))
            | Stated::Report(_)
            | Stated::Refuse(_)
            | Stated::Release(Releasing::Task(_))
            | Stated::Answer(Answering::Task(_)) => Some(Self::Held),
            Stated::Take(Taking::Amendment(id)) => Some(Self::Amendment(id)),
            Stated::Answer(Answering::Set(_)) => Some(Self::Answer),
            Stated::Ask(Asking::Addition(stated)) => Some(Self::Addition(stated)),
            Stated::Rule(_)
            | Stated::Take(Taking::Seat(_))
            | Stated::Send(_)
            | Stated::Ask(Asking::Ask(_))
            | Stated::Attend(_)
            | Stated::Witness(_)
            | Stated::Assign(_)
            | Stated::Release(Releasing::Hold(_))
            | Stated::Revoke(_)
            | Stated::Apply(_) => None,
        }
    }
}

/// Names every read an act made as no seat needs once its id is looked up, all in one round: the
/// scope's owner, first; then what the owner's act is decided by, and nothing more: the task of a
/// cancel or an amend of one, and of a take of its amendment; the message of a cancel and the
/// copies it opened; the set of a cancel or of an addition, with the roles of the addition's
/// members; and nothing for an act of a task's holder or an answer of an ask, which the owner alone
/// decides.
pub fn reads(made: &Made, act: Seatless<'_>, round: &mut Round<'_>) {
    round.read::<kind::Owner>(Scope::Space(made.space.clone()));
    match act {
        Seatless::Owed(id) | Seatless::Amendment(id) => {
            round.read::<kind::Task>(id.clone());
        }
        Seatless::Message(id) => {
            round.read::<kind::Message>(id.clone());
            round.read::<kind::Copies>(id.clone());
        }
        Seatless::Set(id) => {
            round.read::<kind::Set>(id.clone());
        }
        Seatless::Addition(stated) => {
            round.read::<kind::Set>(stated.set.clone());
            addition::looked_up(stated, round);
        }
        Seatless::Held | Seatless::Answer => {}
    }
}

/// Returns the verdict of an act made as no seat (§1.1, §2, §4.5, §4.7): `not_holder` by any but
/// the scope's owner, whose it is deciding before what it names is read, so that a party that is
/// not the owner learns nothing of which ids exist (§8.1, "Whose before what"); by the owner, a
/// cancel or an amend `not_owed` on what another principal sent, and on a message that opened no
/// task, an ask's or one about a task (§4.3); an answer of an ask `not_custodian`, as one of a
/// task it may not read, since no seat sees a set (§8.3); and an addition to an ask as [`adding`]
/// decides it. It records nothing: no chain of the owner's acting as no seat brings anything due
/// (§8.1, step 4).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for a take of the
/// amendment of a task that does not exist, by anyone, which the reference model takes as a take
/// of a seat in its author's own name; by the owner, for an act in a capacity it names; for a
/// task, a message or a set it cancels that does not exist, and for the message of copies under a
/// line, whose root is their set (§4.7), as the cancel made as a seat stops on them
/// (`root::sender`, `set::sender`); for what it sent or asked itself as one of its seats, which the
/// reference model decides as that sender's act; and for an act of a task's holder, which the
/// reference model decides by whether the owner holds the task's seat.
pub fn checks(
    made: &Made,
    act: Seatless<'_>,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    if let Seatless::Amendment(id) = act
        && round.need::<kind::Task>(id.clone())?.is_none()
    {
        return Err(Stop::NotBuilt(NotBuilt(
            "a take of the amendment of a task that does not exist, made as no seat, which the \
             reference model takes as a take of a seat",
        )));
    }
    if let Some(refusal) = stranger(made, principal, round)? {
        return Ok(refusal);
    }
    match act {
        Seatless::Owed(id) => tasked(principal, id, round),
        Seatless::Message(id) => against(
            principal,
            super::root::sender(id, round)?,
            "a cancel of a message made as no seat by the scope's owner, who sent it as a seat",
        ),
        Seatless::Set(id) => against(
            principal,
            super::set::sender(id, round)?,
            "a cancel of a set made as no seat by the scope's owner, who sent it as a seat",
        ),
        Seatless::Held | Seatless::Amendment(_) => Err(Stop::NotBuilt(NotBuilt(
            "an act on a task as its holder made as no seat by the scope's owner, which the \
             reference model decides by whether the owner holds the task's seat",
        ))),
        Seatless::Answer => Ok(refused("not_custodian", None)),
        Seatless::Addition(stated) => adding(principal, stated, round),
    }
}

/// Returns whether `principal` is the scope's owner of the space `made` is in, who alone acts as
/// no seat (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the owner is not known.
pub(super) fn owns(
    made: &Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<bool, Stop> {
    let owner = round.need::<kind::Owner>(Scope::Space(made.space.clone()))?;
    Ok(owner.as_ref() == Some(principal))
}

/// Returns the refusal of the scope's owner's act made as no seat on the task `id`, as [`against`]
/// decides it by the task's sender.
///
/// # Errors
///
/// [`Stop::Ask`] where the task is not known; [`Stop::NotBuilt`] for a task that does not exist,
/// and as [`against`].
fn tasked(principal: &Principal, id: &Id, round: &mut Round<'_>) -> Result<Verdict, Stop> {
    let found = fallen::named(id, &due::Fallen::default(), round)?;
    let sender = crate::parties::principal(&read::envelope(&found).source.author);
    against(
        principal,
        sender,
        "an act on a task made as no seat by the scope's owner, who sent it as a seat",
    )
}

/// Returns the refusal of an act made as no seat where its author is not the scope's owner
/// (`not_holder`), or none, for the owner (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where the owner is not known; [`Stop::NotBuilt`] for an act in a capacity it
/// names.
fn stranger(
    made: &Made,
    principal: &Principal,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    if !owns(made, principal, round)? {
        return Ok(Some(refused("not_holder", None)));
    }
    if made.capacity.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an act in a capacity it names, on a task or a turn",
        )));
    }
    Ok(None)
}

/// Returns the refusal of the scope's owner's addition made as no seat to an ask (§4.7, §8.1), in
/// the reference model's order: a set that does not exist, a lookup that missed (`no_such_fact`);
/// a set of copies, which has no expected set (`not_an_ask`); the lookups of the members it adds
/// (`undeclared`, as `addition::lookups` makes them); and then as [`against`] decides it by who
/// asked, open or closed (§1.1).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an ask the owner
/// made itself as one of its seats, which the reference model decides as that asker's addition.
fn adding(
    principal: &Principal,
    stated: &Addition,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Some(found) = round.need::<kind::Set>(stated.set.clone())? else {
        return Ok(refused("no_such_fact", None));
    };
    if ask::asked(found).is_none() {
        return Ok(refused("not_an_ask", None));
    }
    if let Some(refusal) = addition::lookups(stated, round)? {
        return Ok(refusal);
    }
    against(
        principal,
        Some(owing::sender(found).1),
        "an addition to an ask made as no seat by the scope's owner, who asked it as a seat",
    )
}

/// Returns the refusal `not_owed` of the scope's owner's act made as no seat on a thing `sender`
/// sent, where another principal sent it or none did, as the text's table of the places that read
/// two ways states, which commits nothing of it (§1.1, §4.5).
///
/// # Errors
///
/// [`Stop::NotBuilt`] in `own` where the owner sent it itself, as one of its seats, which the
/// reference model decides as that sender's act.
fn against(
    principal: &Principal,
    sender: Option<&Principal>,
    own: &'static str,
) -> Result<Verdict, Stop> {
    if sender == Some(principal) {
        return Err(Stop::NotBuilt(NotBuilt(own)));
    }
    Ok(refused("not_owed", None))
}
