// SPDX-License-Identifier: Apache-2.0
//! A send's wake (§6.7; §8.4, rule 7): what it owes its address, and what the plane decides of it.
//!
//! A send owes a wake where it asks for one, or where the receiver's card says arrivals wake it.
//! The receiver's card is the one the registration that serves its address gave (`serving`): for
//! each principal that attends the seat, the registration its acts there are made under, a prefix
//! that covers the seat included. The reference model's `card_of` reads only a registration of
//! exactly the seat, which no vector tells apart; this follows the text. Where the registrations of
//! several principals each gave one, a pool's, a wake owed there is not built. A wake owed is
//! decided as the send is admitted, after every check that may refuse it: deferred by the card
//! where the card says what runs there may not be woken, or where there is no card; else under
//! the guard on wakes (`rules::wakes`). The task the send opens keeps what was decided, and a wake
//! granted is owed to it, whatever becomes of the task: called at the next pass where a door
//! serves its address, else at the first pass after a door opens over it. The receipt says what
//! was decided. A gated send's wake is decided at its pass, as a send's is, for the task the pass
//! opens. A send about a fact that opens a task of its own owes
//! a wake as any send does. A wake owed by a send to a selection, by a send of several copies, and
//! by a message that joins a task ([`joins`]), are not built.

use alloc::vec::Vec;

use crate::admit::send::opens::TASK;
use crate::parties::acting;
use crate::rules::wakes;
use crate::saying::send::{Addressed, Send};
use crate::saying::task;
use crate::seats::region;
use crate::shape::ask::{Fault, NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Appended, Fact, Id, Name, Time};
use crate::shape::machine::Decision;
use crate::shape::parties::Principal;
use crate::shape::rules::Clause;
use crate::shape::seats::{Card, Hold, Holder, Seat, Waking};
use crate::shape::task::{Deferral, Wake};

/// The stop of a wake owed at an address of a selection, which each address decides.
const SELECTION: &str = "a wake owed at an address of a selection (§4.7; §8.4, rule 7)";

/// The stop of a wake owed by a send of several copies.
const COPIES: &str = "a wake owed by a send of several copies (§4.7; §8.4, rule 7)";

/// The stop of a wake owed by a message that joins a task, which opens none to owe it on.
const JOINED: &str = "a wake owed by a message that joins a task (§4.3; §8.4, rule 7)";

/// The stop of a wake owed at an address that the registrations of several principals serve, each
/// with a card.
const POOL: &str = "a wake owed at an address whose several registrations each gave a card, a \
                    pool (§3.4; §8.4, rule 7)";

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
    if send.copies != 1 || send.about.is_some() || gated {
        return;
    }
    let cards = known(to, round);
    let owed = send.wake || cards.as_ref().is_some_and(|cards| arrives(cards));
    let forbidden = cards.is_some_and(|cards| !cards.iter().any(wakeable));
    if owed && !forbidden {
        wakes::reads(rules, to, principal, now, round);
    }
}

/// Returns the cards at `to` where they are known: each a registration that serves it gave
/// (`serving`).
pub fn known(to: &Seat, round: &mut Round<'_>) -> Option<Vec<Card>> {
    let holders = round.read::<kind::Holders>(to.clone())?;
    let mut cards = Vec::new();
    for registration in serving(to, holders) {
        if let Some(card) = round.read::<kind::Card>(registration.clone())? {
            cards.push(*card);
        }
    }
    Some(cards)
}

/// Returns the cards at `to`: each a registration that serves it gave (`serving`).
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of the seat or a registration's card is not known.
fn cards(to: &Seat, round: &mut Round<'_>) -> Result<Vec<Card>, Stop> {
    let holders = round.need::<kind::Holders>(to.clone())?;
    let mut cards = Vec::new();
    for registration in serving(to, holders) {
        if let Some(card) = round.need::<kind::Card>(registration.clone())? {
            cards.push(*card);
        }
    }
    Ok(cards)
}

/// Returns the ids of the registrations among `holders`, the live holds that cover `to`, that
/// serve it, whose cards are its receiver's (§8.4, rule 7): for each principal that attends the
/// seat by a registration of it or of a region of its role that covers it (§2), the one its acts
/// there are made under, of exactly that seat, else the one begun first (§3.1: "An act at a seat
/// that more than one hold of its author covers is made under the hold of exactly that seat, and
/// otherwise under the one of them begun first"), as `Attending::standing` chooses; what is sent
/// there is handed at that principal's door (§3.4). The registrations of several principals are a
/// pool's (§3.4).
fn serving<'h>(to: &Seat, holders: &'h [Hold]) -> Vec<&'h Id> {
    let mut principals: Vec<&Principal> = Vec::new();
    for hold in holders {
        if let Hold::Live(live) = hold
            && let Holder::Principal(principal) = &live.holder
            && !principals.contains(&principal)
        {
            principals.push(principal);
        }
    }
    (principals.into_iter())
        .filter_map(|principal| {
            let lives = acting::registrations(principal, to, holders);
            let first = *lives.first()?;
            let under = (lives.iter())
                .find(|live| region::exactly(&live.region, to))
                .map_or(first, |live| *live);
            Some(&under.id)
        })
        .collect()
}

/// Holds that a message about a fact that joins its task at `to` owes no wake: it asks for none,
/// and no card at `to` says arrivals wake what runs there. A wake it owes is owed on no task, and
/// is not built.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of `to` or a card is not known; [`Stop::NotBuilt`] for a wake
/// it owes.
pub fn joins(send: &Send, to: &Seat, round: &mut Round<'_>) -> Result<(), Stop> {
    if send.wake || arrives(&cards(to, round)?) {
        return Err(Stop::NotBuilt(NotBuilt(JOINED)));
    }
    Ok(())
}

/// Returns whether a card among `cards` says arrivals wake what runs at its door.
fn arrives(cards: &[Card]) -> bool {
    cards.iter().any(|card| match card.waking {
        Waking::OnArrival => true,
        Waking::Not | Waking::WhenAsked => false,
    })
}

/// Returns whether `card` says what runs at its door may be woken.
fn wakeable(card: &Card) -> bool {
    match card.waking {
        Waking::WhenAsked | Waking::OnArrival => true,
        Waking::Not => false,
    }
}

/// Returns what `send` owes of a wake: nothing where it asks for none and no card at its address
/// says arrivals wake it; else a wake at its one address, under the card there.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of an address or a card is not known; [`Stop::NotBuilt`] for a
/// wake owed at an address of a selection, by a send of several copies, or at an address several
/// registrations' cards describe.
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
    match cards.as_slice() {
        [] => Ok(Owing::Wake(to.clone(), None)),
        [card] => Ok(Owing::Wake(to.clone(), Some(*card))),
        [_, _, ..] => not_built(POOL),
    }
}

/// Returns whether `owing` holds a card that says arrivals wake its door, which a gated send keeps
/// as owing a wake at its pass.
#[must_use]
pub fn arrivals(owing: &Owing) -> bool {
    match owing {
        Owing::Wake(_, card) => arrives(card.as_slice()),
        Owing::Nothing => false,
    }
}

/// Returns `verdict` with the wake `owing` decided at `now` (§8.4, rule 7): kept by the one task
/// it opens, under the first id the plane makes for a task, said on its receipt, and, where it is
/// granted, appended to the guard on wakes and owed, its first call at `first`: at once where a
/// door serves the address, else none.
///
/// # Errors
///
/// [`Stop::Ask`] where the id it opened its task under is not known; as [`decide`].
pub fn decided(
    mut verdict: Verdict,
    owing: Owing,
    first: Option<Time>,
    (rules, principal): (&[Clause], &Principal),
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let (to, card) = match owing {
        Owing::Wake(to, card) => (to, card),
        Owing::Nothing => return Ok(verdict),
    };
    let (wake, appended) = decide(card.as_ref(), (&to, first), (rules, principal), now, round)?;
    let opened = round.need::<kind::Made>((Name(TASK.into()), 1))?;
    for fact in &mut verdict.facts {
        if let Fact::Task(found) = fact
            && task::id(found) == opened
        {
            task::parts_mut(found).1.wake = Some(wake);
        }
    }
    if let Some(receipt) = verdict.receipt.as_mut() {
        receipt.wake = Some(told(&wake));
    }
    verdict.measures.extend(appended);
    Ok(verdict)
}

/// Returns what a wake granted appends, once the wake a gated send owed is decided at its pass at
/// `now` for the task among `facts` its pass opened, made by `principal` under `rules`, as at a
/// send's admission: the task keeps it. No door serves its address, or the pass is not built.
///
/// # Errors
///
/// [`Stop::Ask`] where the cards at its address or a sum the guard reads is not known;
/// [`Stop::NotBuilt`] where several registrations' cards describe it; [`Stop::Fault`] for a pass
/// that opened no task; as [`decide`].
pub fn opened(
    facts: &mut [Fact],
    (rules, principal): (&[Clause], &Principal),
    now: Time,
    round: &mut Round<'_>,
) -> Result<Vec<Appended>, Stop> {
    let to = (facts.iter().find_map(task::of))
        .map(|found| task::to(found).clone())
        .ok_or(Stop::Fault(Fault("a pass that opened no task")))?;
    let card = match cards(&to, round)?.as_slice() {
        [] => None,
        [card] => Some(*card),
        [_, _, ..] => return Err(Stop::NotBuilt(NotBuilt(POOL))),
    };
    let (wake, appended) = decide(card.as_ref(), (&to, None), (rules, principal), now, round)?;
    for fact in facts {
        if let Fact::Task(found) = fact {
            task::parts_mut(found).1.wake = Some(wake);
        }
    }
    Ok(appended)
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
    let forbidden = known(to, round).is_some_and(|cards| !cards.iter().any(wakeable));
    if let (Some(rules), false) = (rules, forbidden) {
        wakes::reads(rules, to, principal, now, round);
    }
}

/// Returns what the plane decides of a wake owed at `to`, made by `principal`, under `card` and
/// the lines in force among `rules`, at `now`, and what it appends: deferred by the card where it
/// says what runs at its door may not be woken, or where there is none; else as the guard on wakes
/// decides, a wake granted appended there and owed, its first call at `first`.
///
/// # Errors
///
/// As `wakes::lines` and `wakes::decide`.
fn decide(
    card: Option<&Card>,
    (to, first): (&Seat, Option<Time>),
    (rules, principal): (&[Clause], &Principal),
    now: Time,
    round: &mut Round<'_>,
) -> Result<(Wake, Vec<Appended>), Stop> {
    if !card.is_some_and(wakeable) {
        return Ok((Wake::Deferred(Deferral::Card), Vec::new()));
    }
    let lines = wakes::lines(rules)?;
    let mut wake = wakes::decide(&lines, to, principal, now, round)?;
    match &mut wake {
        Wake::Granted(granted) => {
            if let Some(owed) = granted.owed.as_mut() {
                owed.next = first;
            }
            Ok((wake, wakes::counted(to, principal)))
        }
        Wake::Folded | Wake::Deferred(_) => Ok((wake, Vec::new())),
    }
}

/// Returns what a receipt says of `wake`.
#[must_use]
pub const fn told(wake: &Wake) -> Decision {
    match wake {
        Wake::Granted(_) => Decision::Granted,
        Wake::Folded => Decision::Folded,
        Wake::Deferred(why) => Decision::Deferred(*why),
    }
}
