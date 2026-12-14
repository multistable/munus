// SPDX-License-Identifier: Apache-2.0
//! An `ask` (§4.7, §8.1): its checks in §8.1's order and the set it opens; an addition to its
//! expected set, by an `ask` naming its set, in `addition`; an answer of it in `answer`.
//!
//! An ask opens no task: its entry names no effect, it leaves a message to the seat it is `to`,
//! about nothing, and opens its set, which its receipt names with no outcome; `ask` is served at
//! the seat it is `to`. It is made in no capacity and about no fact, which the reference model's
//! ask takes neither of: each stops it as not built. It meets the guards on messages but repeats,
//! and no cap, since it opens no task; a rule that gates it stops it as not built.

pub mod addition;
pub mod answer;

use alloc::vec;
use alloc::vec::Vec;

use crate::acts::Made;
use crate::admit::due;
use crate::admit::entry::{admitted, missed, refused, stating};
use crate::admit::nearest::nearest;
use crate::admit::owed::{Rooting, attended};
use crate::admit::send::opens::{MESSAGE, SET};
use crate::admit::send::under;
use crate::ledger::order::next;
use crate::parties::acting::Attending;
use crate::parties::capacity::InCapacity;
use crate::rules::gate;
use crate::rules::guards::{self, Guard};
use crate::rules::messages::{self, Sent};
use crate::rules::unit;
use crate::saying::ask::{self, Ask, Member, Opening};
use crate::saying::send::{self, Saying};
use crate::saying::{selection, task};
use crate::shape::act::Act;
use crate::shape::ask::{NotBuilt, Round, Stop, Verdict, kind};
use crate::shape::ledger::{Bookmark, Fact, Id, Name, Time};
use crate::shape::machine::{Receipt, Referred};
use crate::shape::parties::Principal;
use crate::shape::rules::{Clause, Scope};
use crate::shape::seats::Seat;
use crate::shape::task::Task;
use crate::shape::turn::{Item, Served};

/// Names every read an ask needs once its id is looked up: the chain at the seat it is made as, its
/// role and what falls due on its registration, the revision, the role of the seat it is `to` and
/// of each member that is a seat, every role's name where one is not declared, the rules that may
/// match, the unit it is counted as, and the ids of its message and its set; then, from those answers, the turn its
/// registration has open at the seat.
pub fn reads(made: &Made, ask: &Ask, principal: &Principal, round: &mut Round<'_>) {
    let Some(seat) = &made.seat else {
        return;
    };
    due::chained(made, principal, round);
    round.read::<kind::Revision>(());
    looked_up(&ask.to, &ask.expected, round);
    round.read::<kind::Rules>((Scope::Space(made.space.clone()), Act::Ask));
    unit::read(made, principal, round);
    round.read::<kind::Made>((Name(MESSAGE.into()), 1));
    round.read::<kind::Made>((Name(SET.into()), 1));
    if let Some(Some(chain)) = round.read::<kind::Chain>((principal.clone(), seat.clone(), None)) {
        round.read::<kind::OpenTurn>((chain.registration.id.clone(), seat.clone()));
    }
}

/// Names the reads of the roles an ask looks up: of the seat it is `to`, and of each member that is
/// a seat; and every role's name where one of them is not declared.
fn looked_up(to: &Seat, members: &[Member], round: &mut Round<'_>) {
    let seats = members.iter().filter_map(|member| match member {
        Member::Seat(seat) => Some(seat),
        Member::Name(_) => None,
    });
    for seat in core::iter::once(to).chain(seats) {
        if let Some(None) = round.read::<kind::Role>(seat.role.clone()) {
            round.read::<kind::Roles>(());
        }
    }
}

/// Makes an ask's checks and returns its verdict (§4.7, §8.1): the seat it is made as, attended
/// (step 3; `not_holder`); what falls due on its author's registration, recorded first and carried
/// whatever follows, an author whose registration ended on the way refused `not_holder` (step 4);
/// its lookups, in the reference model's order, every member that is no seat, of the expected set
/// and then of the escalation, before the role of the seat it is `to` and of each expected member
/// in the order stated (`undeclared`, with the nearest declared roles where a role is not); its
/// shape, a seat named twice across its expected set and its escalation (`selection_repeats`), then
/// its line against its expected set alone; its parent and turn by §10's table; the guards on
/// messages in force; and last its budget, which nothing of an ask can carry
/// (`budget_without_task`).
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for an ask in a
/// capacity it names, for a rule that may match it or gates it, and for what falls due on its way
/// that is not built; [`Stop::Fault`] for a parent its turn fetched that the store does not hold.
pub fn checks(
    made: &Made,
    ask: &Ask,
    principal: &Principal,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let Rooting {
        attending,
        at,
        fallen,
    } = match attended(made, principal, now, round)? {
        Ok(rooted) => rooted,
        Err(refusal) => return Ok(refusal),
    };
    let (Some(expected), Some(escalation)) =
        (ask::seats(&ask.expected), ask::seats(&ask.escalation))
    else {
        return Ok(fallen.carried(missed("undeclared", Vec::new())));
    };
    for seat in core::iter::once(&ask.to).chain(&expected) {
        if round.need::<kind::Role>(seat.role.clone())?.is_none() {
            let roles = round.need::<kind::Roles>(())?;
            return Ok(fallen.carried(missed("undeclared", nearest(&seat.role, roles))));
        }
    }
    let mut members = expected.clone();
    members.extend(escalation.iter().cloned());
    if selection::repeated(&members) {
        return Ok(fallen.carried(refused("selection_repeats", None)));
    }
    if let Some(code) = ask::refused(ask.line, expected.len()) {
        return Ok(fallen.carried(refused(code, None)));
    }
    let parent = match under::turned(ask.turn.as_ref(), None, &attending, now, round)? {
        Ok(parent) => parent,
        Err(refusal) => return Ok(fallen.carried(refusal)),
    };
    let rules = round.need::<kind::Rules>((Scope::Space(made.space.clone()), Act::Ask))?;
    let counting = Sent {
        unit: unit::need(made, attending.principal(), round)?,
        from: attending.seat(),
        to: core::slice::from_ref(&ask.to),
        reach: u32::try_from(expected.len()).unwrap_or(u32::MAX),
    };
    if let Some(refusal) = guarded(rules, parent, &counting, now, round)? {
        return Ok(fallen.carried(refusal));
    }
    let counted = messages::counted(&counting);
    let parent = parent.map(|parent| task::id(parent).clone());
    if !ask.budget.is_empty() {
        return Ok(fallen.carried(refused("budget_without_task", None)));
    }
    let members = (expected, escalation, parent);
    let mut verdict = opened(
        made,
        ask,
        &attending,
        members,
        next(fallen.after(at)),
        now,
        round,
    )?;
    verdict.measures = counted;
    Ok(fallen.carried(verdict))
}

/// What an ask names beside the seat it is `to`, once it is admitted: its expected set and its
/// escalation as seats, and the task it was made under, where it has one.
type Members = (Vec<Seat>, Vec<Seat>, Option<Id>);

/// Returns the verdict of an ask by `attending` with nothing left to check, its entry at the place
/// `at` (§1.1, §4.6, §4.7): its entry, naming no effect; its message, to the seat it is `to` and
/// about nothing; its set, open with nothing answered; `ask` served at the seat it is `to`; and its
/// receipt, the set, with no outcome.
///
/// # Errors
///
/// [`Stop::Ask`] where the id of its message or of its set is not known.
fn opened(
    made: &Made,
    ask: &Ask,
    attending: &Attending<'_>,
    (expected, escalation, parent): Members,
    at: Bookmark,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Verdict, Stop> {
    let message = round.need::<kind::Made>((Name(MESSAGE.into()), 1))?.clone();
    let id = round.need::<kind::Made>((Name(SET.into()), 1))?.clone();
    let seat = attending.seat();
    let author = attending.author(&InCapacity::Alone);
    let saying = Saying {
        act: &made.id,
        author: &author,
        from: seat,
        to: &ask.to,
        about: None,
    };
    let said = send::message(&saying, message.clone(), None, ask.content.clone(), now);
    let opening = Opening {
        id: id.clone(),
        root: message,
        sender: seat.clone(),
        principal: attending.principal().clone(),
        expected,
        escalation,
        parent,
    };
    let opened = ask::opened(ask, opening, now);
    let entry = stating(made, author, made.stated.declared(), at, now, &[]);
    let served = Served {
        seat: ask.to.clone(),
        word: Item::Ask,
        fact: id.clone(),
    };
    let receipt = Receipt {
        refers: Referred::One(id),
        outcome: None,
    };
    Ok(admitted(
        entry,
        vec![Fact::Message(said), Fact::Set(opened)],
        vec![served],
        Some(receipt),
    ))
}

/// The guards an ask meets (§6.7): the guard on hops, and the guards on messages but repeats.
const MET: [Guard; 4] = [Guard::Hops, Guard::Rate, Guard::Burst, Guard::Pair];

/// Holds an ask under `parent`, or an addition to one, said as `counting`, to the rules in force at
/// `now` (§6.7, §8.1): it meets the guard on hops, refused `hops` where the task it would open
/// under its parent is past the line, then the rate, the burst and the limit for a pair; neither
/// repeats nor a cap, since it opens no task. Returns its refusal, or none.
///
/// # Errors
///
/// [`Stop::NotBuilt`] for a rule that may match it, and a rule that gates it; as `guards::line` for
/// a guard's line; [`Stop::Ask`] where a sum it rests on is not known.
pub fn guarded(
    rules: &[Clause],
    parent: Option<&Task>,
    counting: &Sent<'_>,
    now: Time,
    round: &mut Round<'_>,
) -> Result<Option<Verdict>, Stop> {
    for guard in guards::met(rules).map_err(Stop::NotBuilt)? {
        if guard == Guard::Hops
            && let Some(refusal) = super::hops(rules, parent)?
        {
            return Ok(Some(refusal));
        }
        if MET.contains(&guard)
            && let Some(refusal) = super::on_messages(counting, guard, rules, now, round)?
        {
            return Ok(Some(refusal));
        }
    }
    if gate::waits(rules).map_err(Stop::NotBuilt)?.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "an ask that a rule gates, which waits as a gated act",
        )));
    }
    Ok(None)
}
