// SPDX-License-Identifier: Apache-2.0
//! Steps 8 and 10 of a pass (§8.2), at doors that ring a bell (§8.4): the hands whose wait ran
//! out, then the hands due, after the steps before them.
//!
//! Step 8 records, for each hand whose wait ran out, in the order of the hands at every door, the
//! plane's `hand` stating `unknown`, due at the time by which a reply counted; and, where the door
//! was reached, its `change status` to `unreached`. Neither is charged to the task, whose lines
//! the hand moves not (rule 2): the task, where it still waits, is handed again once its key's
//! next attempt is due (rule 9).
//!
//! Step 10 hands each task due to be handed, in the order of the entries that made them, at the
//! live door that serves its seat: recorded here, before any call is made (rule 1); never at a
//! key that has a hand outstanding, nor past the hands the door has at once, nor where the door
//! said `gone` at the key, nor before the key's next attempt is due (rules 2, 4 and 9). A task
//! that cannot be handed yet stays due. A task several live doors serve, a pool's, one at a door
//! that pushes, and a hand at a door covering no seat with a head are held: none is built.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::admit::entry::{derived, reaction, repeated};
use crate::admit::task::Order;
use crate::doors::reply::status;
use crate::saying::task;
use crate::seats::door::{self, Next};
use crate::shape::ask::{Held, NotBuilt, Round, Stop, kind};
use crate::shape::envelope::{Declared, Said};
use crate::shape::hand::{Carries, Ended, Hands, Outstanding};
use crate::shape::ledger::{Bookmark, Digest, Entry, Fact, Id, Name, Outcome, Time};
use crate::shape::machine::Reaction;
use crate::shape::parties::Principal;
use crate::shape::seats::{Door, Hold, Holder, Seat};
use crate::shape::task::Task;
use crate::shape::turn::{Item, Served};

/// The stop of a pass at a task that several live doors serve.
const POOL: &str = "a task whose seat several live doors serve, a pool (§8.4, rule 2)";

/// The stop of a pass at a door that pushes.
const PUSH: &str = "a hand at a door that pushes the task's content (§8.4, rule 2)";

/// The most hands one pass records. What a pass leaves stays due at its time, so the next pass,
/// which the landing of this one starts at once, hands it in the same order: no amount of work due
/// at doors makes a pass that cannot be decided.
pub const HANDS: usize = 32;

/// What a pass has recorded at doors so far, at its time: its entries and the place the next
/// takes, and each door's hands, each hand it ended, each task it moved and what it served, as
/// each now stands.
#[derive(Clone, Debug)]
pub struct Rung {
    /// The pass's time.
    now: Time,
    /// The place of the last entry recorded so far.
    order: Order,
    /// Its entries, in the order of their revisions.
    entries: Vec<Entry>,
    /// Each door's hands it read or moved, by its registration.
    hands: BTreeMap<Id, Hands>,
    /// The doors whose hands it moved, in the order it first moved them.
    moved: Vec<Id>,
    /// Each hand it ended, the last at its key.
    ended: Vec<Ended>,
    /// Each task it moved, at its new value.
    tasks: Vec<Task>,
    /// What it serves to each seat's head, in order (§4.6).
    served: Vec<Served>,
    /// Each door whose hands it moved, or that it looked to hand at, by its registration, in the
    /// order it first did: what waits under each falls due again by what it now holds.
    touched: Vec<Id>,
    /// Each fact it held at what is not built, in order.
    held: Vec<Held>,
}

impl Rung {
    /// Returns a rung of a pass at `now` that has recorded nothing at doors yet, whose next entry
    /// takes the place after `order`'s.
    #[must_use]
    pub fn new(order: Order, now: Time) -> Self {
        Self {
            now,
            order,
            entries: Vec::new(),
            hands: BTreeMap::new(),
            moved: Vec::new(),
            ended: Vec::new(),
            tasks: Vec::new(),
            served: Vec::new(),
            touched: Vec::new(),
            held: Vec::new(),
        }
    }

    /// Returns each door it touched, by its registration, in order.
    #[must_use]
    pub fn touched(&self) -> Vec<Id> {
        self.touched.clone()
    }

    /// Marks the door of `registration` touched.
    pub(super) fn touch(&mut self, registration: &Id) {
        if !self.touched.contains(registration) {
            self.touched.push(registration.clone());
        }
    }

    /// Names the read of the hands at the door of `registration`, where this pass has not moved
    /// them, so that it is asked beside the reads of other doors.
    pub fn read_hands(&self, registration: &Id, round: &mut Round<'_>) {
        if !self.hands.contains_key(registration) {
            round.read::<kind::Hands>(registration.clone());
        }
    }

    /// Returns the hands at the door of `registration`, as this pass left them, else as `round`
    /// answers.
    ///
    /// # Errors
    ///
    /// [`Stop::Ask`] where they are not known.
    pub fn hands_of(&self, registration: &Id, round: &mut Round<'_>) -> Result<Hands, Stop> {
        match self.hands.get(registration) {
            Some(hands) => Ok(hands.clone()),
            None => Ok(round.need::<kind::Hands>(registration.clone())?.clone()),
        }
    }

    /// Returns the pass's time.
    #[must_use]
    pub const fn now(&self) -> Time {
        self.now
    }

    /// Returns its entries, in order.
    #[must_use]
    pub fn entries(&self) -> Vec<Entry> {
        self.entries.clone()
    }

    /// Records the entry `entry` makes at the next place, and returns that place and the entry's
    /// id.
    pub(super) fn record(&mut self, entry: impl FnOnce(Bookmark, Time) -> Entry) -> (Bookmark, Id) {
        let place = self.order.next();
        let entry = entry(place, self.now);
        let id = entry.id.clone();
        self.entries.push(entry);
        (place, id)
    }

    /// Returns the doors it moved, each with its hands, in order.
    #[must_use]
    pub fn doors(&self) -> Vec<(Id, Hands)> {
        (self.moved.iter())
            .filter_map(|id| Some((id.clone(), self.hands.get(id)?.clone())))
            .collect()
    }

    /// Returns each hand it ended, the last at its key.
    #[must_use]
    pub fn ended(&self) -> Vec<Ended> {
        self.ended.clone()
    }

    /// Returns what it serves to each seat's head, in order.
    #[must_use]
    pub fn heads(&self) -> Vec<Served> {
        self.served.clone()
    }

    /// Returns each task it moved that waits at its seat and may be handed now.
    #[must_use]
    pub fn woken(&self) -> Vec<Task> {
        (self.tasks.iter())
            .filter(|found| task::position(found) == task::Position::Waiting)
            .filter(|found| {
                task::history(found)
                    .hands
                    .next
                    .is_some_and(|next| next <= self.now)
            })
            .cloned()
            .collect()
    }

    /// Returns each fact it held, in order.
    #[must_use]
    pub fn held(&self) -> Vec<Held> {
        self.held.clone()
    }

    /// Holds the fact `fact` at what is not built, in `words`.
    fn hold(&mut self, fact: &Id, words: &'static str) {
        self.held.push(Held {
            fact: fact.clone(),
            words,
        });
    }

    /// Returns each task it moved, as a fact.
    #[must_use]
    pub fn facts(&self) -> Vec<Fact> {
        self.tasks.iter().cloned().map(Fact::Task).collect()
    }

    /// Puts a door's hands at their new value.
    fn put(&mut self, registration: &Id, hands: Hands) {
        self.touch(registration);
        if !self.moved.contains(registration) {
            self.moved.push(registration.clone());
        }
        self.hands.insert(registration.clone(), hands);
    }

    /// Puts a hand ended, the last at its door's key.
    fn end(&mut self, ended: Ended) {
        self.ended.retain(|last| {
            last.door.registration != ended.door.registration || last.key != ended.key
        });
        self.ended.push(ended);
    }

    /// Puts a task at its new value.
    pub(super) fn moved(&mut self, found: Task) {
        self.tasks.retain(|was| task::id(was) != task::id(&found));
        self.tasks.push(found);
    }

    /// Returns the task `id` as this pass left it, where it moved it.
    pub(super) fn task(&self, id: &Id) -> Option<&Task> {
        self.tasks.iter().find(|found| task::id(found) == id)
    }

    /// Returns the last hand ended at `registration`'s key `key`, as this pass left it, else as
    /// `round` answers.
    pub(super) fn last(
        &self,
        registration: &Id,
        key: &Seat,
        round: &mut Round<'_>,
    ) -> Result<Option<Ended>, Stop> {
        let ended = (self.ended.iter())
            .rev()
            .find(|last| last.door.registration == *registration && last.key == *key);
        match ended {
            Some(ended) => Ok(Some(ended.clone())),
            None => Ok(round
                .need::<kind::Keyed>((registration.clone(), key.clone()))?
                .clone()),
        }
    }
}

/// Names the reads steps 8 and 10 rest on at `now`: the doors whose hands ran out and their
/// registrations; and, for each of the due facts `due` that waits at its seat and whose deadline
/// has not come, so that it falls due to be handed, the holders of its
/// seat, and for each registration among them, its door, its hands and the last hand ended at the
/// task's key.
pub fn reads(due: &[Fact], now: Time, round: &mut Round<'_>) {
    if let Some(doors) = round.read::<kind::RunOut>(now) {
        for (registration, _) in doors {
            round.read::<kind::Hold>(registration.clone());
        }
    }
    for found in (due.iter())
        .filter_map(task::of)
        .filter(|found| task::position(found) == task::Position::Waiting)
        .filter(|found| task::deadline(task::envelope(found)).is_none_or(|by| by > now))
    {
        let seat = task::to(found);
        let Some(holders) = round.read::<kind::Holders>(seat.clone()) else {
            continue;
        };
        for registration in holders.iter().filter_map(registration) {
            round.read::<kind::Door>(registration.0.clone());
            round.read::<kind::Hands>(registration.0.clone());
            round.read::<kind::Keyed>((registration.0.clone(), seat.clone()));
        }
    }
}

/// Returns `rung` with step 8 at its time recorded after what it holds: for each hand whose wait has run
/// out, in the order of the hands, the plane's `hand` stating `unknown`,
/// due at the time by which a reply counted, then its door's `change status` to `unreached` where
/// it was reached; and the hand ended unanswered at its key, which its key's next attempt waits on
/// (§8.4, rules 2, 8 and 9). What waits under the door falls due again by it (`waiting`). A hand
/// at a door whose registration covers no seat with a head is held by its task, unrecorded.
///
/// # Errors
///
/// [`Stop::Ask`] where a door, its hands or a task is not known.
pub fn ran_out(mut rung: Rung, round: &mut Round<'_>) -> Result<Rung, Stop> {
    let now = rung.now;
    let doors = round.need::<kind::RunOut>(now)?;
    let mut lapsed: Vec<(Id, Outstanding)> = Vec::new();
    for (registration, hands) in doors {
        rung.hands.insert(registration.clone(), hands.clone());
        lapsed.extend(
            (hands.outstanding.iter())
                .filter(|hand| hand.counts_until <= now)
                .map(|hand| (registration.clone(), hand.clone())),
        );
    }
    lapsed.sort_by_key(|(_, hand)| hand.at);
    for (registration, hand) in lapsed {
        let mut hands = rung.hands.get(&registration).cloned().unwrap_or_default();
        let told = if hands.unreached {
            None
        } else {
            match unreached(&registration, round) {
                Ok(told) => Some(told),
                Err(Stop::NotBuilt(NotBuilt(words))) => {
                    rung.hold(&hand.task, words);
                    continue;
                }
                Err(stop) => return Err(stop),
            }
        };
        rung.record(|at, now| unknown(&hand, at, now));
        hands
            .outstanding
            .retain(|outstanding| outstanding.id != hand.id);
        if let Some(told) = told {
            hands.unreached = true;
            hands.changes = hands.changes.saturating_add(1);
            rung.record(|at, now| status(&registration, "unreached", &hands, at, now));
            rung.served.push(told);
        }
        rung.put(&registration, hands);
        let ended = door::ended(&hand, hand.counts_until, None);
        rung.end(ended);
    }
    Ok(rung)
}

/// Returns `rung` with step 10 at its time recorded after what it holds: for each of `owed`, in
/// the order given, the order of the places that made them, that waits at its seat as the steps
/// before left it, where the live door that serves its seat may hand it now (`door::when`), the
/// plane's `hand` stating that door's registrant (§8.4, rules 1, 2, 4 and 9); the task, counted as
/// handed there; and the hand outstanding at its door; at most [`HANDS`] of them, the rest left due
/// for the next pass. Each door it looks at is touched, so that what waits under it then falls due
/// as that door can next hand it (`waiting`). A task several live doors serve, a pool's, and one
/// at a door that pushes, are held, and nothing is recorded of them.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known.
pub fn handed(owed: &[(Task, usize)], mut rung: Rung, round: &mut Round<'_>) -> Result<Rung, Stop> {
    let now = rung.now;
    let mut recorded = 0;
    for (found, _) in owed {
        if recorded >= HANDS {
            break;
        }
        let found = rung.task(task::id(found)).unwrap_or(found).clone();
        if task::position(&found) != task::Position::Waiting {
            continue;
        }
        let seat = task::to(&found).clone();
        let (door, principal) = match serving(&seat, round) {
            Ok(Some(serving)) => serving,
            Ok(None) => continue,
            Err(Stop::NotBuilt(NotBuilt(words))) => {
                rung.hold(task::id(&found), words);
                continue;
            }
            Err(stop) => return Err(stop),
        };
        let registration = door.registration.clone();
        rung.touch(&registration);
        let hands = rung.hands_of(&registration, round)?;
        let last = rung.last(&registration, &seat, round)?;
        if door::when(&door, &hands, &seat, last.as_ref(), now).is_none_or(|at| at > now) {
            continue;
        }
        let attempt = match door::next(last.as_ref()) {
            Next::Again { n, at: _ } => n,
            Next::First | Next::Never => 1,
        };
        let mut moved = found.clone();
        let handing = &mut task::parts_mut(&mut moved).1.hands;
        let count = counted(&mut handing.counts, &principal);
        handing.next = None;
        let (place, id) = rung.record(|at, now| {
            let named = named(&principal.0.0);
            repeated(Reaction::Hand, named, (at, now), &[task::id(&found)], count)
        });
        let mut hands = hands;
        hands.outstanding.push(Outstanding {
            id,
            at: place,
            task: task::id(&found).clone(),
            key: seat,
            door: door.clone(),
            attempt,
            carries: door.carries,
            counts_until: Time(now.0.saturating_add(door.wait.0)),
        });
        rung.put(&registration, hands);
        rung.moved(moved);
        recorded += 1;
    }
    Ok(rung)
}

/// Returns the live door that serves `seat`, with its registrant, where one does.
///
/// # Errors
///
/// [`Stop::Ask`] where the holders of the seat or a door is not known; [`Stop::NotBuilt`] where
/// several live doors serve it, a pool, or the one that does pushes.
fn serving(seat: &Seat, round: &mut Round<'_>) -> Result<Option<(Door, Principal)>, Stop> {
    let holders = round.need::<kind::Holders>(seat.clone())?;
    let mut serving: Vec<(Door, Principal)> = Vec::new();
    for (registration, principal) in holders.iter().filter_map(registration) {
        if let Some(door) = round.need::<kind::Door>(registration.clone())? {
            serving.push((door.clone(), principal.clone()));
        }
    }
    match serving.as_slice() {
        [] => Ok(None),
        [one] if one.0.carries == Carries::Push => Err(Stop::NotBuilt(NotBuilt(PUSH))),
        [one] => Ok(Some(one.clone())),
        [_, _, ..] => Err(Stop::NotBuilt(NotBuilt(POOL))),
    }
}

/// Returns the `unreached` served to the head of the seat of `registration`, whose door an
/// unanswered hand has just made unreached: its registrant is told once (§4.6; §8.4, rule 8).
///
/// # Errors
///
/// [`Stop::Ask`] where the registration is not known; [`Stop::NotBuilt`] for one that is no hold,
/// or that covers no seat a head is kept for.
fn unreached(registration: &Id, round: &mut Round<'_>) -> Result<Served, Stop> {
    let seat = round
        .need::<kind::Hold>(registration.clone())?
        .as_ref()
        .and_then(|hold| door::told(crate::seats::read::held(hold).1))
        .ok_or(Stop::NotBuilt(NotBuilt(
            "an unreached door of a registration that covers no seat with a head (§8.4, rule 8)",
        )))?;
    Ok(Served {
        seat,
        word: Item::Unreached,
        fact: registration.clone(),
    })
}

/// Returns a registration among a seat's holders, with its registrant: a live hold whose holder
/// is a principal (§3.4).
fn registration(hold: &Hold) -> Option<(&Id, &Principal)> {
    match hold {
        Hold::Live(live) => match &live.holder {
            Holder::Principal(principal) => Some((&live.id, principal)),
            Holder::Seat(_) => None,
        },
        Hold::Ended(_) => None,
    }
}

/// Adds one to `principal`'s count among `counts`, kept in the order of their names, and returns
/// it.
fn counted(counts: &mut Vec<(Principal, u32)>, principal: &Principal) -> u32 {
    match counts.binary_search_by(|(named, _)| named.cmp(principal)) {
        Ok(at) => counts.get_mut(at).map_or(1, |(_, count)| {
            *count = count.saturating_add(1);
            *count
        }),
        Err(at) => {
            counts.insert(at, (principal.clone(), 1));
            1
        }
    }
}

/// The plane's `hand` stating `unknown` for `hand`, whose wait ran out, at the place `at`: due at
/// the time by which a reply counted, on its task, under an id derived from the hand's own.
fn unknown(hand: &Outstanding, at: Bookmark, now: Time) -> Entry {
    let mut entry = reaction(Reaction::Hand, named("unknown"), at, now, &[&hand.task]);
    let id = derived(
        Reaction::Hand,
        &[hand.task.0.as_str(), "unknown", hand.id.0.as_str()],
        at.generation,
        1,
    );
    entry.digest = Digest(id.0.clone());
    entry.id = id;
    entry.outcome = Outcome::Applied {
        due: hand.counts_until,
    };
    entry
}

/// What states one name alone.
fn named(name: &str) -> Declared {
    Declared {
        said: alloc::vec![Said::Name(Name(name.into()))],
        ..Declared::default()
    }
}
