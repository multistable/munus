// SPDX-License-Identifier: Apache-2.0
//! A send's wake (§6.7; §8.4, rule 7): what it owes its address, and what the plane decides of it.
//!
//! A send owes a wake where it asks for one, or where the receiver's card says arrivals wake it.
//! The receiver's card is the one the registration that serves its address gave
//! (`acting::serving`): the registration its principal's acts there are made under, a prefix that
//! covers the seat included. The reference model's `card_of` reads only a registration of exactly
//! the seat, which no vector tells apart; this follows the text. Where the registrations of several
//! principals serve it, a pool's, a wake owed there is not built where a card among theirs says it
//! may be woken, since which of them receives decides it; where none does, it is deferred by the
//! card, as each of theirs would defer it. A wake owed is decided as the send is admitted, after
//! every check that may refuse it: deferred by the card, and nothing owed, where the card says what
//! runs there may not be woken, or where there is no card; else kept by its address as a request, which
//! is looked at next as soon as a call may be made for this one (`react::wakes`). The receipt, which
//! the task the send opens keeps, says folded where a fold runs there, or a call there is outstanding
//! or already due; else deferred where the guard on wakes does not allow its principal's yet
//! (`rules::wakes`), by the line or by its share; else granted, whether a door serves the address yet
//! or not. The wake of a send that a rule gates is decided at its pass, as at a send's admission, for
//! the task the pass opens. A send about a fact that opens a task of its
//! own owes a wake as any send does, and so does a message that joins a task ([`joined`]): its
//! wake is decided as it is admitted, kept by the task it joined beside every other, named by the
//! message, and owed at the seat it was sent to, the task's or, for a holder's message, its
//! sender's, under the card there. A wake owed by a send to a selection and by a send of several
//! copies are not built: where a card by prefix says arrivals wake it, a quiet send to a selection
//! holding a key it covers stops there.

use alloc::vec::Vec;

use crate::admit::send::opens::{MESSAGE, TASK};
use crate::parties::acting;
use crate::rules::wakes;
use crate::saying::send::{Addressed, Send};
use crate::saying::task;
use crate::seats::door::wakeable;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Fact, Id, Name, Revision, Time};
use crate::shape::machine::Decision;
use crate::shape::parties::Principal;
use crate::shape::rules::Clause;
use crate::shape::seats::wakes::Request;
use crate::shape::seats::{Card, Seat, Waking};
use crate::shape::task::{Arrival, Deferral, Wake};

/// The stop of a wake owed at an address of a selection, which each address decides.
const SELECTION: &str = "a wake owed at an address of a selection (§4.7; §8.4, rule 7)";

/// The stop of a wake owed by a send of several copies.
const COPIES: &str = "a wake owed by a send of several copies (§4.7; §8.4, rule 7)";

/// The stop of a wake owed at an address that the registrations of several principals serve, a
/// card among theirs saying it may be woken.
const POOL: &str = "a wake owed at an address that the registrations of several principals serve, \
                    a pool (§3.4; §8.4, rule 7)";

/// What a send owes of a wake at its one address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owing {
    /// Nothing.
    Nothing,
    /// A wake at its address, under the card there, where there is one.
    Wake(Seat, Option<Card>),
}

impl Owing {
    /// Returns the address it owes a wake at, where it owes one.
    #[must_use]
    pub const fn to(&self) -> Option<&Seat> {
        match self {
            Self::Wake(to, _) => Some(to),
            Self::Nothing => None,
        }
    }
}

/// Names the reads the wake of `send`, made by `principal`, rests on at `now` under the rules that
/// may match it, where they are known: where it owes a wake at its one address, or may, and no
/// rule gates it, each sum the guard on wakes reads there. A send that asks for one names them
/// before the card at its address is known, so that its wake costs it no round of its own; one
/// owed by the card alone, once the card is.
pub fn reads(
    send: &Send,
    rules: Option<&Vec<Clause>>,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) {
    let (to, rules) = match (&send.to, rules) {
        (Addressed::Seat(to), Some(rules)) => (to, rules),
        (Addressed::Seat(_) | Addressed::Selection(_), _) => return,
    };
    let gated = crate::rules::gate::waits(rules).is_ok_and(|waits| waits.is_some());
    if send.copies != 1 || gated {
        return;
    }
    let cards = known(to, round);
    let owed = send.wake || cards.as_ref().is_some_and(|cards| arrives(cards));
    if owed && !cards.is_some_and(|cards| forbidden(&cards)) {
        wakes::reads(to, principal, now, round);
        there(to, now, round);
    }
}

/// Names the reads of what is owed at `to`, and of what happened there.
fn there(to: &Seat, now: Time, round: &mut Round<'_>) {
    if let Some(Some(wakes)) = round.read::<kind::Wakes>(to.clone()) {
        wakes::stand(wakes, now, round);
    }
    round.read::<kind::Looked>(wakes::key(to));
}

/// Returns the cards at `to` where they are known: for each registration that serves it
/// (`acting::serving`), one for each principal that attends it, the card it gave, none where it
/// gave none.
pub fn known(to: &Seat, round: &mut Round<'_>) -> Option<Vec<Option<Card>>> {
    let holders = round.read::<kind::Holders>(to.clone())?;
    let mut cards = Vec::new();
    for registration in acting::serving(to, holders) {
        cards.push(*round.read::<kind::Card>(registration.id.clone())?);
    }
    Some(cards)
}

/// Returns the cards at `to`: for each registration that serves it (`acting::serving`), one for
/// each principal that attends it, the card it gave, none where it gave none.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of the seat or a registration's card is not known.
fn cards(to: &Seat, round: &mut Round<'_>) -> Result<Vec<Option<Card>>, Stop> {
    let holders = round.need::<kind::Holders>(to.clone())?;
    let mut cards = Vec::new();
    for registration in acting::serving(to, holders) {
        cards.push(*round.need::<kind::Card>(registration.id.clone())?);
    }
    Ok(cards)
}

/// Returns the card a wake owed at an address is decided by, among `cards`, those of the
/// registrations that serve it: the one principal's that attends it, none where it gave none or
/// none attends it; and none where several principals' registrations serve it, a pool (§3.4), and
/// no card among theirs says it may be woken, so that it is deferred by the card, as each of
/// theirs would defer it.
///
/// # Errors
///
/// [`Stop::NotBuilt`] where several principals' registrations serve it and a card among theirs
/// says it may be woken: which of them receives decides it.
fn receiver(cards: &[Option<Card>]) -> Result<Option<Card>, Stop> {
    match cards {
        [] => Ok(None),
        [card] => Ok(*card),
        [_, _, ..] if !cards.iter().flatten().any(wakeable) => Ok(None),
        [_, _, ..] => Err(Stop::NotBuilt(NotBuilt(POOL))),
    }
}

/// Returns whether a wake owed where the registrations that serve an address gave `cards` is never
/// decided by the guard on wakes: no card there says what runs at its door may be woken, or it is a
/// pool's.
fn forbidden(cards: &[Option<Card>]) -> bool {
    !receiver(cards).is_ok_and(|card| card.is_some_and(|card| wakeable(&card)))
}

/// Returns whether a card among `cards` says arrivals wake what runs at its door.
fn arrives(cards: &[Option<Card>]) -> bool {
    cards.iter().flatten().any(|card| match card.waking {
        Waking::OnArrival => true,
        Waking::Not | Waking::WhenAsked => false,
    })
}

/// Returns what `send` owes of a wake: nothing where it asks for none and no card at its address
/// says arrivals wake it; else a wake at its one address, under the card there.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of an address or a card is not known; [`Stop::NotBuilt`] for a
/// wake owed at an address of a selection, by a send of several copies, or at an address that the
/// registrations of several principals serve, a pool, a card among theirs saying it may be woken.
pub fn owing(send: &Send, round: &mut Round<'_>) -> Result<Owing, Stop> {
    let not_built = |what: &'static str| Err(Stop::NotBuilt(NotBuilt(what)));
    let to = match &send.to {
        Addressed::Seat(to) => to,
        Addressed::Selection(_) if send.wake => return not_built(SELECTION),
        Addressed::Selection(seats) => {
            for seat in seats {
                if arrives(&cards(seat, round)?) {
                    return not_built(SELECTION);
                }
            }
            return Ok(Owing::Nothing);
        }
    };
    let cards = cards(to, round)?;
    if !send.wake && !arrives(&cards) {
        return Ok(Owing::Nothing);
    }
    if send.copies != 1 {
        return not_built(COPIES);
    }
    Ok(Owing::Wake(to.clone(), receiver(&cards)?))
}

/// Returns whether `owing` holds a card that says arrivals wake its door, which a gated send keeps
/// as owing a wake at its pass.
#[must_use]
pub fn arrivals(owing: &Owing) -> bool {
    match owing {
        Owing::Wake(_, card) => arrives(&[*card]),
        Owing::Nothing => false,
    }
}

/// Returns `verdict` with the wake `owing` decided at `now` (§8.4, rule 7): kept by the one task
/// it opens, under the first id the plane makes for a task, said on its receipt, and owed at its address
/// unless its card defers it; a door serves the address where `served` says so.
///
/// # Errors
///
/// [`Stop::Ask`] where the id it opened its task under is not known; as [`decide`].
pub fn decided(
    mut verdict: Verdict,
    (owing, served): (Owing, bool),
    (rules, principal): (&[Clause], &Principal),
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let (to, card) = match owing {
        Owing::Wake(to, card) => (to, card),
        Owing::Nothing => return Ok(verdict),
    };
    let opened = round.need::<kind::Made>((Name(TASK.into()), 1))?.clone();
    let owed = (&to, card, served);
    kept(
        &mut verdict,
        (&opened, opened.clone()),
        owed,
        (rules, principal),
        now,
        round,
    )?;
    Ok(verdict)
}

/// Returns `verdict`, a message's that joined the task `about`, with the wake `owing` decided at
/// `now` as a send's is, where it was admitted (§4.3; §8.4, rule 7): kept by the task beside every
/// other, named by the message, said on its receipt, and owed at its address unless its card defers it.
///
/// # Errors
///
/// [`Stop::Ask`] where the id of its message, the doors at its address or a sum the guard reads
/// is not known; as [`decide`].
pub fn joined(
    mut verdict: Verdict,
    (owing, about): (Owing, &Id),
    (rules, principal, now): (&[Clause], &Principal, Time),
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Owing::Wake(to, card) = owing else {
        return Ok(verdict);
    };
    if verdict.act.is_err() {
        return Ok(verdict);
    }
    let served = served(&to, round)?;
    let message = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let owed = (&to, card, served);
    kept(
        &mut verdict,
        (about, message),
        owed,
        (rules, principal),
        now,
        round,
    )?;
    Ok(verdict)
}

/// Returns whether a door that a registration over `to` opened serves it, as a send's tasks are
/// served (`doors::served`).
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of `to` or a door is not known.
fn served(to: &Seat, round: &mut Round<'_>) -> Result<bool, Stop> {
    let holders = round.need::<kind::Holders>(to.clone())?;
    for registration in holders.iter().filter_map(super::registration) {
        if round.need::<kind::Door>(registration.clone())?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Puts on the task `on` among the facts of `verdict`, after every other wake it keeps, the wake
/// `of` names, owed at `to` under `card`, decided at `now` where a door serves it or none does, as
/// `served` says, and says it on the verdict's receipt.
///
/// # Errors
///
/// As [`decide`].
fn kept(
    verdict: &mut Verdict,
    (on, of): (&Id, Id),
    (to, card, served): (&Seat, Option<Card>, bool),
    (rules, principal): (&[Clause], &Principal),
    now: Time,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let Ok(made) = verdict.act.as_ref().map(|entry| entry.revision) else {
        return Ok(());
    };
    let asking = Asking {
        of,
        task: on,
        principal,
        made,
        served,
    };
    let wake = decide(
        card.as_ref(),
        to,
        &asking,
        (&mut verdict.facts, rules),
        now,
        round,
    )?;
    if let Some(receipt) = verdict.receipt.as_mut() {
        receipt.wake = Some(told(&wake));
    }
    Ok(())
}

/// Decides the wake a gated send owed at its pass at `now`, made at `made`, for the task among `facts`
/// its pass opened, made by `principal` under `rules`, as at a send's admission: the task keeps what
/// was decided. No door serves its address, or the pass is not built.
///
/// # Errors
///
/// [`Stop::Ask`] where the cards at its address or what [`decide`] rests on is not known;
/// [`Stop::NotBuilt`] where the registrations of several principals serve it, a pool, a card among
/// theirs saying it may be woken; [`Stop::Fault`] for a pass that opened no task; as [`decide`].
pub fn opened(
    facts: &mut Vec<Fact>,
    (rules, principal, made): (&[Clause], &Principal, Revision),
    now: Time,
    round: &mut Round<'_>,
) -> Result<(), Stop> {
    let (to, task) = (facts.iter().find_map(task::of))
        .map(|found| (task::to(found).clone(), task::id(found).clone()))
        .ok_or(Stop::Fault(Fault("a pass that opened no task")))?;
    let card = receiver(&cards(&to, round)?)?;
    let asking = Asking {
        of: task.clone(),
        task: &task,
        principal,
        made,
        served: false,
    };
    decide(card.as_ref(), &to, &asking, (facts, rules), now, round)?;
    Ok(())
}

/// Names the reads the wake a gated send owes rests on at its pass at `now`: the cards at its
/// address, and each sum the guard on wakes reads there.
pub fn reads_at_pass(
    to: &Seat,
    rules: Option<&Vec<Clause>>,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) {
    let barred = known(to, round).is_some_and(|cards| forbidden(&cards));
    if let (Some(_), false) = (rules, barred) {
        wakes::reads(to, principal, now, round);
        there(to, now, round);
    }
}

/// A wake asked for.
struct Asking<'a> {
    /// What arrived, which names it.
    of: Id,
    /// The task.
    task: &'a Id,
    /// Whom it counts as.
    principal: &'a Principal,
    /// The place of the act that asked.
    made: Revision,
    /// Whether a door serves the address.
    served: bool,
}

/// Decides at `now` the wake `asking` asks for at `to`, under `card` and the lines in force among
/// `rules`, for its task among `facts`, which keeps what was decided: deferred by the card, and nothing
/// owed, where it says what runs at its door may not be woken, or where there is none; else owed at the
/// address, which goes to `facts`, from now, or from the start of a task that waits at a cap there.
///
/// # Errors
///
/// As `wakes::lines` and `wakes::decide`; [`Stop::Ask`] where what is owed there, or a task it is owed
/// for, is not known.
fn decide(
    card: Option<&Card>,
    to: &Seat,
    asking: &Asking<'_>,
    (facts, rules): (&mut Vec<Fact>, &[Clause]),
    now: Time,
    round: &mut Round<'_>,
) -> Result<Wake, Stop> {
    let mut wake = Wake::Deferred(Deferral::Card);
    if card.is_some_and(wakeable) {
        let lines = wakes::lines(rules)?;
        let (guard, at) = wakes::decide(&lines, to, asking.principal, now, round)?;
        let kept = round.need::<kind::Wakes>(to.clone())?.clone();
        let mut kept = kept.unwrap_or_else(|| wakes::none(to));
        wakes::left(&mut kept, |id| wakes::among(facts, id), now, round)?;
        let looked = *round.need::<kind::Looked>(kept.id.clone())?;
        let next = wakes::next(&kept, looked.as_ref());
        let outstanding = wakes::outstanding(&kept, now);
        // An address is looked at too where its door is opened again, or a line moves, though what stands
        // there waits for its retry or for the guard: due is what may be called.
        let due = next <= now
            && asking.served
            && (wakes::coming(&kept, &lines, now, round)?).is_some_and(|coming| coming.at <= now);
        wake = if outstanding.is_some() || due {
            Wake::Folded
        } else {
            guard
        };
        let gated = (facts.iter().filter_map(task::of))
            .any(|found| task::position(found) == task::Position::Gated && task::to(found) == to);
        kept.requests.push(Request {
            of: asking.of.clone(),
            task: asking.task.clone(),
            asked: now,
            came: (!gated).then_some(asking.made),
            by: Some(asking.principal.clone()),
        });
        let soonest = if asking.served && !gated {
            next.min(outstanding.map_or(at, |free| at.max(free)))
        } else {
            next
        };
        kept.next = soonest.min(wakes::latest(&kept));
        kept.moved = asking.made;
        facts.push(Fact::Wakes(kept));
    }
    let mut arrival = Some(Arrival {
        of: asking.of.clone(),
        wake: wake.clone(),
    });
    for fact in facts {
        if let Fact::Task(found) = fact
            && task::id(found) == asking.task
            && let Some(arrival) = arrival.take()
        {
            task::parts_mut(found).1.wakes.push(arrival);
        }
    }
    Ok(wake)
}

/// Returns what a receipt says of `wake`.
#[must_use]
pub const fn told(wake: &Wake) -> Decision {
    match wake {
        Wake::Granted(_) | Wake::Ended => Decision::Granted,
        Wake::Folded => Decision::Folded,
        Wake::Deferred(why) => Decision::Deferred(*why),
    }
}
