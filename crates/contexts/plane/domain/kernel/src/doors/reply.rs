// SPDX-License-Identifier: Apache-2.0
//! The decider of a door's reply to a hand (§8.4, rules 2 and 3): what the plane records of it, as
//! a [`Replied`].
//!
//! A reply counts only for the hand its bell named, and only while that hand is outstanding at the
//! door: one that is none of the three replies, one that comes once the hand's wait has run out,
//! and one to a hand that has ended, though another hand of the same task is outstanding there,
//! decides nothing (rule 2). One that counts ends the hand with it, at its key; where the door was unreached, the
//! plane's `change status` to `present` comes first. `taken` is the runtime's `take` of the task,
//! made as the task's seat under the door's registration, which must still be live and cover it,
//! or the take is refused `not_holder` and nothing moves; `refused` and `gone` are the plane's
//! `end`, the task refused with the reason `declined` or `gone`, and `gone` retires the key at that
//! door for the registration's life, which the hand ended there keeps (§8.4, rule 2). A task so
//! ended frees its place, which wakes what is gated at its seat (`rules::room`). What waits under
//! the door falls due again by the hand's end, or, where the door's registration has ended, what
//! waits under the door that serves the key now: the task first at each key, in the order of the
//! key's head, when the door may hand it, and each behind it never until it is first there (§8.4,
//! rule 4), so that a reply moves no task that waits behind another.

use alloc::vec;
use alloc::vec::Vec;

use super::queue::{requeue, serving};
use crate::admit::entry::{derived, repeated};
use crate::admit::task::{Order, ended, ends};
use crate::saying::{copies, custody, ending, on, task};
use crate::seats::door::{self, Replying};
use crate::seats::region;
use crate::shape::ask::{Decider, NotBuilt, Replied, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::hand::{Hands, Outstanding, Reply};
use crate::shape::ledger::{Bookmark, Digest, Effect, Entry, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::{Reaction, Refusal, Values};
use crate::shape::parties::Author;
use crate::shape::seats::{Hold, Holder, Region};
use crate::shape::task::{Ending, Reason, Task};

/// The decider of a door's reply to a hand (§8.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Receive;

impl Decider for Receive {
    type Happened = Replying;
    type Output = Replied;

    fn reads(replying: &Replying, now: Time, round: &mut Round<'_>) {
        if replying.answer.is_none() {
            return;
        }
        round.read::<kind::Revision>(());
        round.read::<kind::Door>(replying.door.clone());
        let hands = round.read::<kind::Hands>(replying.door.clone());
        if let Some(Some(Hold::Live(_))) = round.read::<kind::Hold>(replying.door.clone())
            && let Some(hands) = hands
            && let Some(hand) = (hands.outstanding.iter()).find(|hand| hand.id == replying.hand)
        {
            round.read::<kind::Under>(Region::Seat(hand.key.clone()));
        }
        let Some(Some(found)) = round.read::<kind::Task>(replying.task.clone()) else {
            return;
        };
        if replying.answer != Some(Reply::Taken) && task::unattended(found) {
            crate::rules::room::reads(task::to(found), now, round);
        }
        round.read::<kind::Copies>(task::message(found).clone());
        for meter in ending::budgeted(found) {
            round.read::<kind::Budget>((task::id(found).clone(), meter));
        }
    }

    fn checks(replying: &Replying, now: Time, round: &mut Round<'_>) -> Result<Replied, Stop> {
        let replied = decided(replying, now, round)?;
        if replied.refused.is_some() || replied.entries.is_empty() {
            return Ok(replied);
        }
        let mut replied = rekeyed(replied, now, round)?;
        let freed = crate::rules::room::freed(&replied.facts, round)?;
        replied.facts = crate::rules::room::woken(&freed, replied.facts, now, round)?;
        Ok(replied)
    }
}

/// Returns what a reply decides, before what waits under its door falls due again by it.
///
/// # Errors
///
/// As [`Receive`]'s checks.
fn decided(replying: &Replying, now: Time, round: &mut Round<'_>) -> Result<Replied, Stop> {
    let Some(answer) = replying.answer else {
        return Ok(Replied::default());
    };
    let hands = round.need::<kind::Hands>(replying.door.clone())?.clone();
    let Some(hand) = (hands.outstanding.iter())
        .find(|hand| {
            hand.id == replying.hand && hand.task == replying.task && hand.counts_until >= now
        })
        .cloned()
    else {
        return Ok(Replied::default());
    };
    let Some(found) = round.need::<kind::Task>(replying.task.clone())?.clone() else {
        return Ok(Replied::default());
    };
    let at = *round.need::<kind::Revision>(())?;
    let mut order = Order(at);
    let mut replied = Replied::default();
    let hands = reached(&replying.door, hands, &hand, now, &mut order, &mut replied);
    replied.doors.push((replying.door.clone(), hands));
    let ending = match answer {
        Reply::Taken => return took(&replying.door, &hand, found, now, order, replied, round),
        Reply::Refused => Ending::Refused(Reason::Declined),
        Reply::Gone => Ending::Refused(Reason::Gone),
    };
    if task::history(&found).set.is_some() {
        return Err(Stop::NotBuilt(NotBuilt(
            "a door's reply that ends a copy under a line (§4.7, §8.4)",
        )));
    }
    replied
        .entries
        .push(ended(&replying.task, ending, now, &mut order));
    let ends = ends(&found, ending, now, &mut order, round)?;
    replied.entries.extend(ends.follows);
    replied.facts.push(Fact::Task(ends.task));
    replied.facts.extend(ends.facts);
    replied.heads.extend(ends.served);
    replied.budgets.extend(ends.budgets);
    replied.ended = Some(door::ended(&hand, now, Some(answer)));
    Ok(replied)
}

/// Returns `replied` with the key of the hand it ended keyed again at its door
/// (`queue::requeue`): the next task first there joins the door's queue, and the door's room
/// makes the door due, so that the courier hands it, or the next the queue holds (§8.2, step 10;
/// §8.4, rule 4). Where the registration has ended, its door hands no more, and the key is keyed
/// again at the one door that serves it now, by that door's own hands and attempts (rule 9): the
/// task ended may have been first there. No other key moves.
///
/// # Errors
///
/// As `queue::requeue`, and [`Stop::Ask`] where the registration, the holders of the key, or the
/// hands of the door that serves it are not known.
fn rekeyed(mut replied: Replied, now: Time, round: &mut Round<'_>) -> Result<Replied, Stop> {
    let (Some((registration, hands)), Some(ended)) =
        (replied.doors.last().cloned(), replied.ended.clone())
    else {
        return Ok(replied);
    };
    let stepped: Vec<Task> = (replied.facts.iter().filter_map(task::of))
        .cloned()
        .collect();
    let keys = [ended.key.clone()];
    let ended = [ended];
    let (registration, hands) = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(_)) => {
            replied.doors.pop();
            (registration, hands)
        }
        Some(Hold::Ended(_)) => match serving(&keys, round)?.as_slice() {
            [(next, _)] => (
                next.clone(),
                round.need::<kind::Hands>(next.clone())?.clone(),
            ),
            [] | [_, _, ..] => return Ok(replied),
        },
        None => return Ok(replied),
    };
    let requeued = requeue(
        &registration,
        (hands, &ended),
        &keys,
        (&stepped, &[]),
        now,
        round,
    )?;
    replied
        .facts
        .extend(requeued.moved.into_iter().map(Fact::Task));
    replied.doors.push((registration, requeued.hands));
    Ok(replied)
}

/// Returns the door's `hands` with `hand` no longer outstanding, and records in `replied` the
/// plane's `change status` to `present` at the next place after `order`'s, where the door was
/// unreached (§8.4, rule 8).
fn reached(
    registration: &Id,
    mut hands: Hands,
    hand: &Outstanding,
    now: Time,
    order: &mut Order,
    replied: &mut Replied,
) -> Hands {
    hands
        .outstanding
        .retain(|outstanding| outstanding.id != hand.id);
    if hands.unreached {
        hands.unreached = false;
        hands.changes = hands.changes.saturating_add(1);
        let at = order.next();
        replied
            .entries
            .push(status(registration, "present", &hands, at, now));
    }
    hands
}

/// Returns what a `taken` records after `replied`: the runtime's `take` of `found`, made as the
/// task's seat under the door's registration, at the next place after `order`'s; or its refusal
/// `not_holder` where the registration is no longer live or does not cover the task's seat, and
/// `one_copy_each` where its registrant holds another copy of what was said there (§4.7, §8.4,
/// rule 3); a take of a task that does not wait is no reply, and decides nothing.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::Fault`] where the custody cannot
/// be taken.
fn took(
    registration: &Id,
    hand: &Outstanding,
    found: Task,
    now: Time,
    mut order: Order,
    mut replied: Replied,
    round: &mut Round<'_>,
) -> Result<Replied, Stop> {
    let to = task::to(&found).clone();
    let live = match round.need::<kind::Hold>(registration.clone())? {
        Some(Hold::Live(live)) if region::covers(&live.region, &to) => live,
        Some(Hold::Live(_) | Hold::Ended(_)) | None => return Ok(refused("not_holder")),
    };
    let Holder::Principal(principal) = &live.holder else {
        return Ok(refused("not_holder"));
    };
    if task::position(&found) != task::Position::Waiting {
        return Ok(Replied::default());
    }
    let made = round.need::<kind::Copies>(task::message(&found).clone())?;
    if copies::held_another(made, &found, principal) {
        return Ok(refused("one_copy_each"));
    }
    let (mut custody, landing) = on::custody(principal, &to, &to, live, now);
    custody.milestones.handed = Some(now);
    let mut taken = custody::took(found, custody, landing, now).map_err(Stop::Fault)?;
    let place: Bookmark = order.next();
    let handing = &mut task::parts_mut(&mut taken).1.hands;
    handing.next = None;
    handing.taken = Some(place);
    let id = derived(
        Reaction::Hand,
        &[hand.id.0.as_str(), "taken"],
        place.generation,
        1,
    );
    replied.entries.push(Entry {
        generation: place.generation,
        revision: place.revision,
        time: now,
        author: Author::Principal {
            principal: principal.clone(),
            seat: to,
            capacity: None,
            chain: vec![live.generation],
        },
        act: crate::shape::act::Act::Take,
        declared: Declared {
            said: vec![Said::Name(principal.0.clone())],
            ..Declared::default()
        },
        digest: Digest(id.0.clone()),
        id,
        outcome: Outcome::Admitted,
        effects: vec![Effect::from(hand.task.clone())],
    });
    replied.facts.push(Fact::Task(taken));
    replied.ended = Some(door::ended(hand, now, Some(Reply::Taken)));
    Ok(replied)
}

/// What a reply whose take is refused with `code` decides: the refusal, and nothing moves.
fn refused(code: &str) -> Replied {
    Replied {
        refused: Some(Refusal {
            code: Name(code.into()),
            rule: None,
            values: Values::None,
        }),
        ..Replied::default()
    }
}

/// The plane's `change status` of `registration`'s door to `word`, its `changes`-th, at the place
/// `at` (§8.4, rule 8).
#[must_use]
pub fn status(registration: &Id, word: &str, hands: &Hands, at: Bookmark, now: Time) -> Entry {
    repeated(
        Reaction::ChangeStatus,
        Declared {
            said: vec![Said::Name(Name(word.into()))],
            ..Declared::default()
        },
        (at, now),
        &[registration],
        hands.changes,
    )
}
