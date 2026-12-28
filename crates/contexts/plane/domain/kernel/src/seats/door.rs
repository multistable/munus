// SPDX-License-Identifier: Apache-2.0
//! A registration's door and card (§3.4, §8.4): the two signals that open a door and describe
//! what runs at it, which change no fact and take no revision; and the door's own clauses, its
//! wait, the hands it may have outstanding, when a key is tried again and when a wake is called
//! again (rules 2, 4, 7 and 9).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::saying::task;
use crate::seats::region::covers;
use crate::shape::hand::{Carries, Ended, Hands, Outstanding, Reply};
use crate::shape::ledger::{Bookmark, Fact, Id, Kept, Name, Signalled, Time};
use crate::shape::parties::Credential;
use crate::shape::seats::{Card, Door, Region, Seat, Waking};
use crate::shape::task::{Custody, Granted, Milestones, Owed, Task, Wake};
use crate::shape::turn::{Item, Served};

/// The wait a door has where neither it nor its card states one (§8.4, rule 2).
pub const WAIT: Time = Time(30);

/// The ceiling on a stated wait, which the grammar publishes (§6.7, §8.4).
pub const CEILING: Time = Time(300);

/// How long a key waits before its first retry, which doubles with each attempt (§8.4, rule 9).
pub const RETRY: Time = Time(60);

/// The longest a key waits between two attempts (§8.4, rule 9).
pub const LONGEST: Time = Time(3600);

/// When a wake that waits for a door and was never called falls due by its own clock: the last
/// time a store keeps, 2^63 − 1 seconds, which never comes. It is a time all the same, so that a
/// door opened over its address brings it forward, as it brings forward a task waiting there (rule
/// 2), whatever the task's position, a closed task's included: so the wake is called at least once
/// (§8.4, rule 7).
pub const AWAITED: Time = Time(9_223_372_036_854_775_807);

/// The line on how long a task taken at a door stays unfetched before the plane takes it back
/// (§4.4, §6.7; §8.2, step 9).
pub const UNFETCHED: Time = Time(86_400);

/// Returns when the line on staying unfetched comes for a task under `custody`: [`UNFETCHED`] after
/// its take, where a door's `taken` made it; none for a take by act, which has no such line (§4.4).
#[must_use]
pub fn unfetched_by(custody: &Custody) -> Option<Time> {
    let Milestones {
        handed,
        taken,
        shown: _,
    } = custody.milestones;
    let taken = handed.and(taken)?;
    Some(Time(taken.0.saturating_add(UNFETCHED.0)))
}

/// A door as its registrant opens it: with its credential, on a registration, where it is
/// reached and what its hands carry, and the wait and the hands at once it states, where it
/// states them (§3.4, §8.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Opening {
    /// The credential it is sent with.
    pub credential: Credential,
    /// The registration.
    pub registration: Id,
    /// Where it is reached.
    pub address: Name,
    /// What its hands carry.
    pub carries: Carries,
    /// The wait it states, where it states one.
    pub wait: Option<Time>,
    /// How many hands it has outstanding at once, where it states it.
    pub at_once: Option<u32>,
}

/// A card as its registrant gives it: with its credential, on a registration (§8.4, §12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Carding {
    /// The credential it is sent with.
    pub credential: Credential,
    /// The registration.
    pub registration: Id,
    /// What the card says.
    pub card: Card,
}

/// A door's reply to a hand, as the plane hears it (§8.4, rule 2): the door, by its registration,
/// the hand its bell named and the task that hand named, and the reply, none where it is none of
/// the three. It counts for that hand alone, while it is outstanding.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Replying {
    /// The door's registration.
    pub door: Id,
    /// The hand the bell named, by its id.
    pub hand: Id,
    /// The task the hand named.
    pub task: Id,
    /// The reply, where it is one.
    pub answer: Option<Reply>,
}

/// A door's `ok` to a wake (§8.4, rule 7): the door, by its registration, and what the wake was
/// named by; the runtime will take a turn. Any other answer is no answer, and decides nothing.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Woke {
    /// The door's registration.
    pub door: Id,
    /// What the wake was named by: the task a send opened, or the message that joined one.
    pub of: Id,
}

/// Returns the door `opening` opens beside the card `card` its registration gave, where it gave
/// one: its wait its own, else its card's, else [`WAIT`], and never past [`CEILING`]; one hand
/// outstanding at once where it states no other number (§8.4, rules 2 and 4).
#[must_use]
pub fn door(opening: &Opening, card: Option<&Card>) -> Door {
    let wait = opening
        .wait
        .or_else(|| card.and_then(|card| card.wait))
        .unwrap_or(WAIT)
        .min(CEILING);
    Door {
        registration: opening.registration.clone(),
        address: opening.address.clone(),
        carries: opening.carries,
        wait,
        at_once: opening.at_once.unwrap_or(1),
    }
}

/// Returns whether `card` says what runs at its door may be woken (§8.4, rule 7): woken when asked,
/// or by each arrival.
#[must_use]
pub const fn wakeable(card: &Card) -> bool {
    match card.waking {
        Waking::WhenAsked | Waking::OnArrival => true,
        Waking::Not => false,
    }
}

/// Returns what the plane keeps of `door` opened at `now`, with the tasks waiting under it that it
/// `wakes`, each with when it falls due (§8.4, rule 2), and when its hands `fall` due, where the
/// opening moves that.
#[must_use]
pub fn opened(door: Door, wakes: Vec<(Id, Time)>, fall: Option<Time>, now: Time) -> Signalled {
    Signalled::Door {
        door,
        wakes,
        hands: fall,
        kept: Kept { at: now, due: None },
    }
}

/// Returns what the plane keeps of `carding` at `now`.
#[must_use]
pub fn described(carding: &Carding, now: Time) -> Signalled {
    Signalled::Card {
        registration: carding.registration.clone(),
        card: carding.card,
        kept: Kept { at: now, due: None },
    }
}

/// Returns `hand` ended at `ended` by `reply`, or unanswered where none came (§8.4, rule 2).
#[must_use]
pub fn ended(hand: &Outstanding, ended: Time, reply: Option<Reply>) -> Ended {
    Ended {
        id: hand.id.clone(),
        task: hand.task.clone(),
        key: hand.key.clone(),
        door: hand.door.clone(),
        attempt: hand.attempt,
        carries: hand.carries,
        ended,
        reply,
    }
}

/// When the next attempt at a key may be made, by the last hand that ended there (§8.4, rules 2
/// and 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The first of an attempt, at once: none ended there, or the last had a reply that leaves
    /// the key open.
    First,
    /// Attempt `n`, once `at` has come: the last went unanswered, and its key waits a minute
    /// after its wait ran out, doubling with each attempt, to an hour (rule 9).
    Again {
        /// The attempt.
        n: u32,
        /// When it may be made.
        at: Time,
    },
    /// Never: the door said `gone` at the key, for the registration's life (rule 2).
    Never,
}

/// Returns when the next attempt at a key may be made, after `last`, the last hand that ended
/// there, where one did (§8.4, rules 2 and 9).
#[must_use]
pub fn next(last: Option<&Ended>) -> Next {
    let Some(last) = last else {
        return Next::First;
    };
    match last.reply {
        Some(Reply::Gone) => Next::Never,
        Some(Reply::Taken | Reply::Refused) => Next::First,
        None => Next::Again {
            n: last.attempt.saturating_add(1),
            at: Time(last.ended.0.saturating_add(backoff(last.attempt).0)),
        },
    }
}

/// Returns how long after attempt `attempt` went unanswered the next is made (rule 9): a minute,
/// doubling with each attempt, to an hour.
#[must_use]
pub fn backoff(attempt: u32) -> Time {
    let doubled = 1_u64
        .checked_shl(attempt.saturating_sub(1))
        .map_or(LONGEST.0, |times| RETRY.0.saturating_mul(times));
    Time(doubled.min(LONGEST.0))
}

/// Returns when a wake called at `door` at `now`, as call `calls`, is called again where no `ok`
/// came (§8.4, rules 7 and 9): once the door's wait has run out, and the schedule's wait after
/// it.
#[must_use]
pub fn recalled(door: &Door, calls: u32, now: Time) -> Time {
    Time(
        now.0
            .saturating_add(door.wait.0)
            .saturating_add(backoff(calls).0),
    )
}

/// Returns when a door's `hands` next fall due: the earliest time by which a reply to one of them
/// counts, after which its wait has run out (§8.2, step 8); and, where its queue holds a task and
/// the door has room for another hand, at once, since the first joined it, so that the courier
/// hands it (step 10). None where neither is.
#[must_use]
pub fn due(hands: &Hands) -> Option<Time> {
    let ran_out = hands.outstanding.iter().map(|hand| hand.counts_until).min();
    let queued = (hands.queue.iter())
        .map(|queued| queued.since)
        .min()
        .filter(|_| roomy(hands));
    [ran_out, queued].into_iter().flatten().min()
}

/// Returns whether a door whose hands are `hands` has room for another hand, by how many the door
/// open now has at once, as each hand outstanding says it ([`reopened`]): always where none is.
#[must_use]
pub fn roomy(hands: &Hands) -> bool {
    hands.outstanding.first().is_none_or(|hand| {
        hands.outstanding.len() < usize::try_from(hand.door.at_once).unwrap_or(usize::MAX)
    })
}

/// Returns `hands` as they stand at `door`, the door open now on their registration (§8.4, rules 2
/// and 4): each hand outstanding stays, called where and as it was, and says how many hands `door`
/// has at once, whatever the door it was called at had. So a door's hands say its room by the door
/// open now, and nothing else does.
#[must_use]
pub fn reopened(mut hands: Hands, door: &Door) -> Hands {
    for hand in &mut hands.outstanding {
        hand.door.at_once = door.at_once;
    }
    hands
}

/// Returns the last of `ended`, hands in the order they ended, that ended at the key `key` of
/// `registration`'s door; none where none did. A hand ended at another registration's door says
/// nothing of this one's key, whatever the seat: each door keeps its own attempts and its own
/// `gone` (§8.4, rules 2 and 9).
#[must_use]
pub fn last_ended<'a>(ended: &'a [Ended], registration: &Id, key: &Seat) -> Option<&'a Ended> {
    (ended.iter().rev()).find(|last| last.door.registration == *registration && last.key == *key)
}

/// Where a key of a door stands for its next hand (§8.4, rules 2, 4 and 9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// A hand of a task there is outstanding.
    Busy,
    /// The door said `gone` there: it hands nothing more at the key.
    Gone,
    /// Its next attempt waits until then.
    Again(Time),
    /// Its next attempt is due: the task first there may be handed once the door has room.
    Ready,
}

/// Returns where the key `key` of a door whose hands are `hands`, and whose last hand ended there
/// is `last`, stands at `now`.
#[must_use]
pub fn standing(hands: &Hands, key: &Seat, last: Option<&Ended>, now: Time) -> Standing {
    if hands.outstanding.iter().any(|hand| hand.key == *key) {
        return Standing::Busy;
    }
    match next(last) {
        Next::Never => Standing::Gone,
        Next::Again { n: _, at } if at > now => Standing::Again(at),
        Next::Again { n: _, at: _ } | Next::First => Standing::Ready,
    }
}

/// Returns the seat whose head is told that a registration covering `region` is unreached (§4.6,
/// §8.4, rule 8): the seat it covers, or, for a prefix, the seat its prefix names; none for an
/// interval or a whole role, which name no seat.
#[must_use]
pub fn told(region: &Region) -> Option<Seat> {
    match region {
        Region::Seat(seat) => Some(seat.clone()),
        Region::Prefix {
            space,
            role,
            prefix,
        } => Some(Seat {
            space: space.clone(),
            role: role.clone(),
            point: prefix.clone(),
        }),
        Region::Interval {
            space: _,
            role: _,
            within: _,
            from: _,
            to: _,
        }
        | Region::All { space: _, role: _ } => None,
    }
}

/// Returns when a task waiting at `key` may next be handed at `door`, whose hands are `hands` and
/// whose last hand ended at the key is `last`, at `now`; none where it never may (§8.4, rules 2, 4
/// and 9): once its key's hand outstanding there runs out, where one is, a reply ending it sooner;
/// never after `gone` at the key; else once its key's next attempt is due and, where the door has
/// its hands at once outstanding, once the first of them runs out.
#[must_use]
pub fn when(
    door: &Door,
    hands: &Hands,
    key: &Seat,
    last: Option<&Ended>,
    now: Time,
) -> Option<Time> {
    if let Some(busy) = hands.outstanding.iter().find(|hand| hand.key == *key) {
        return Some(busy.counts_until);
    }
    let base = match next(last) {
        Next::Never => return None,
        Next::First => now,
        Next::Again { n: _, at } => at.max(now),
    };
    let full = hands.outstanding.len() >= usize::try_from(door.at_once).unwrap_or(usize::MAX);
    Some(if full {
        base.max(due(hands).unwrap_or(base))
    } else {
        base
    })
}

/// Returns the first of `waiting`, tasks waiting at one key of a door, in the order of that key's
/// `head` (§4.6; §8.4, rule 4): the one the head served first, a task's opening or its start, by
/// the first place it holds there; after those, one the head has not served yet, as a task a step
/// starts is served by that step, by the place of the entry that made it, as `made` says, then by
/// id. A door hands a key's tasks one at a time, in that order, so only the first there may be
/// handed next, and each behind it falls due once it is first.
#[must_use]
pub fn first<'a>(
    waiting: &[&'a Task],
    head: &[Served],
    made: &[(Id, (Bookmark, usize))],
) -> Option<&'a Task> {
    let mut places: BTreeMap<&Id, usize> = BTreeMap::new();
    for (place, item) in head.iter().enumerate() {
        if item.word == Item::Task {
            places.entry(&item.fact).or_insert(place);
        }
    }
    (waiting.iter().copied()).min_by_key(|found| {
        let id = task::id(found);
        let made = (made.iter())
            .find(|(was, _)| was == id)
            .map(|(_, made)| *made);
        (
            places.get(id).copied().unwrap_or(usize::MAX),
            made,
            id.clone(),
        )
    })
}

/// Returns each of `facts` that is a task to which a wake is owed at a seat `region` covers,
/// whatever its position, in the order owed: of the first such grant of each, and of their ids
/// among grants at one time (§8.4, rule 7).
#[must_use]
pub fn owed<'a>(facts: impl Iterator<Item = &'a Fact>, region: &Region) -> Vec<Task> {
    let mut owed: Vec<(Time, Task)> = facts
        .filter_map(task::of)
        .filter_map(|found| {
            (owes(found).filter(|(_, _, owed)| covers(region, &owed.to)))
                .map(|(_, granted, _)| granted.at)
                .min()
                .map(|at| (at, found.clone()))
        })
        .collect();
    owed.sort_by(|(at, found), (other, then)| (at, task::id(found)).cmp(&(other, task::id(then))));
    owed.into_iter().map(|(_, found)| found).collect()
}

/// Returns each wake owed to `found`, with what it is named by, its grant and what is owed of it,
/// in the order they came: each from its grant until a door answers `ok`, or its fold ends after a
/// call, whatever becomes of the task meanwhile (§8.4, rule 7).
pub fn owes(found: &Task) -> impl Iterator<Item = (&Id, &Granted, &Owed)> {
    (task::history(found).wakes.iter()).filter_map(|arrival| match &arrival.wake {
        Wake::Granted(granted) => Some((&arrival.of, granted, &granted.owed)),
        Wake::Ended | Wake::Folded | Wake::Deferred(_) => None,
    })
}

/// Returns whether a wake owed to `found` at a seat `region` covers waits for a door: no door
/// served its address when it was last to be called, so that its next call has no time until a
/// door opens over it (§8.4, rule 7).
#[must_use]
pub fn awaits(found: &Task, region: &Region) -> bool {
    owes(found).any(|(_, _, owed)| owed.next.is_none() && covers(region, &owed.to))
}

/// Returns each of `facts` that is a task waiting under `region` to be handed: waiting at its seat,
/// not set aside, at a seat the region covers (§8.4).
#[must_use]
pub fn under<'a>(facts: impl Iterator<Item = &'a Fact>, region: &Region) -> Vec<Task> {
    facts
        .filter_map(task::of)
        .filter(|found| task::position(found) == task::Position::Waiting)
        .filter(|found| covers(region, task::to(found)))
        .cloned()
        .collect()
}
