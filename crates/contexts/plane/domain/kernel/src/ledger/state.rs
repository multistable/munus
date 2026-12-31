// SPDX-License-Identifier: Apache-2.0
//! The state of a space, folded from its verdicts and its signals: the ledger, each fact at its
//! last value, the roles declared, what each seat's head has been served, each budget's numbers,
//! what each measure over a window was appended, each signal's last value, each turn, each
//! clause an act put, and each registration's door and card and the hands at its door.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::ledger::signal::kept;
use crate::saying::{task, turn};
use crate::seats::door;
use crate::shape::ask::{Heard, Reacted, Replied, Verdict};
use crate::shape::hand::{Ended, Hands};
use crate::shape::ledger::{
    Appended, Carried, Digest, Entry, Fact, Generation, Grouped, Id, Kept, Measure, Meter, Name,
    Signal, Signalled, Time, Window,
};
use crate::shape::rules::{Clause, Scope};
use crate::shape::seats::wakes::Looked;
use crate::shape::seats::{Card, Door, Hold, Offer, Role, Seat};
use crate::shape::turn::{Head, Served, Turn};

/// One amount appended to a group of a measure over a window, at the time of its step.
pub type Row = (Time, i64);

/// A space's state, as the fold of the verdicts committed into it from its start, and of the
/// signals kept beside it (§1.1 to §1.5).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The ledger: every entry, in the order of its revision.
    pub entries: Vec<Entry>,
    /// Each fact that has an id, at its last value.
    pub facts: BTreeMap<Id, Fact>,
    /// Each fact's one due time, by its id, as its keys stated it when a verdict, a signal's
    /// outcome or a pass last put the fact: what a store keeps of it, and no due time a later
    /// role or message would give it (§8.2).
    pub dues: BTreeMap<Id, Time>,
    /// Each role declared, by its name.
    pub roles: BTreeMap<Name, Role>,
    /// What each seat's head has been served, in order.
    pub heads: BTreeMap<Seat, Vec<Served>>,
    /// Each budget, by what carries it and its meter, at its last numbers (§1.5).
    pub budgets: BTreeMap<(Id, Meter), Carried>,
    /// What each group of a measure over a window was appended, each amount at the time of its
    /// step, in order (§1.4).
    pub measures: BTreeMap<(Measure, Vec<Grouped>), Vec<Row>>,
    /// Each signal's last value, by the signal and what it names (§1.3).
    pub signals: BTreeMap<(Signal, Id), Kept>,
    /// Each turn, by the registration that pulled it, its incarnation and its name, at its last
    /// value (§4.6): a turn is no fact.
    pub turns: BTreeMap<(Id, Generation, Name), Turn>,
    /// The position shown at each seat where any was reported: how much of its head is passed, the
    /// furthest that any registration at it reported (§4.6).
    pub places: BTreeMap<Seat, Head>,
    /// The custody each task reported as shown was last reported under, by its place among those
    /// the task has had (`saying::custody::place`; §4.6).
    pub reported: BTreeMap<Id, u64>,
    /// When the last work under each hold came, by the hold (§3.2).
    pub worked: BTreeMap<Id, Time>,
    /// Each offer that stands, its own key: whom it is to and what it is of (§3.3, rule 1).
    pub offers: BTreeSet<Offer>,
    /// Each clause an act put, by its scope and its name: an owner's lines (§6.7).
    pub clauses: BTreeMap<(Scope, Name), Clause>,
    /// Each door opened, by its registration (§3.4, §8.4).
    pub doors: BTreeMap<Id, Door>,
    /// Each card given, by its registration (§8.4, §12).
    pub cards: BTreeMap<Id, Card>,
    /// The hands at each door, by its registration, where a step moved them (§8.4): no fact.
    pub hands: BTreeMap<Id, Hands>,
    /// The last hand that ended at each door's key, by its registration and the key (§8.4, rules
    /// 2 and 9): no fact.
    pub keyed: BTreeMap<(Id, Seat), Ended>,
    /// What happened at each address where a wake is owed, and when it is looked at next (§8.4, rule 7).
    pub looked: BTreeMap<Id, Looked>,
    /// The plan each seat last made under each digest, by the seat and the digest: the id the
    /// plane made for its gated act (§5).
    pub plans: BTreeMap<(Seat, Digest), Id>,
}

/// Returns `state` with `verdict` applied: every entry it appends, in the order of their
/// revisions (what fell due on the way, the take the act lands, the act's entry, where it was not
/// refused, and the plane's reactions that follow it); each fact the verdict carries put at its
/// new value; each budget put at its new numbers; what it adds to each measure over a window
/// appended at the time of its last entry; what it serves appended to each head; each turn it
/// moves put at its new value; and the hands at each door it moved, with each hand it ended,
/// put. Whatever a verdict carries is applied: a refused act's verdict
/// carries only what fell due on its way (§1.1), which its decider holds to.
#[must_use]
pub fn apply(mut state: State, verdict: &Verdict) -> State {
    state.entries.extend(verdict.entries().cloned());
    let stepped = verdict.entries().last().map(|entry| entry.time);
    state = stated(state, &verdict.facts);
    state = carried(state, &verdict.budgets);
    if let Some(at) = stepped {
        state = measured(state, at, &verdict.measures);
    }
    for served in &verdict.heads {
        state
            .heads
            .entry(served.seat.clone())
            .or_default()
            .push(served.clone());
    }
    for turn in &verdict.turns {
        state.turns.insert(turned(turn), turn.clone());
    }
    if let Some(worked) = &verdict.worked {
        state.worked.insert(worked.hold.clone(), worked.at);
    }
    rung(state, &verdict.doors, &verdict.ended)
}

/// Returns `state` with what a signal's decider decided folded in, as a verdict is (§1.3, §9,
/// clause 7): the plane's entries that followed appended, each fact they move put at its new
/// value, what they serve appended to each head, and the signal's last value kept where the plane
/// kept one, by `signal::kept`, the one place that writes it. A signal heard and kept nothing of,
/// and a refused one, move nothing but what followed on their way, which their decider holds to;
/// the signal itself takes no revision. A signal's outcome has one kind of entry alone, the plane's
/// own that followed on its way, in order: no take it lands, no entry of its own and nothing after
/// it, so it has no order of entries to keep beside a verdict's.
#[must_use]
pub fn heard(mut state: State, heard: &Heard) -> State {
    state = followed(state, &heard.due, &heard.facts, &heard.heads);
    if let Ok(Some(signalled)) = &heard.kept {
        state = kept(state, signalled);
        match signalled {
            Signalled::Heartbeat { hold: _, kept: _ } => {}
            Signalled::Pull {
                registration: _,
                turn,
                kept: _,
            } => {
                state.turns.insert(turned(turn), (**turn).clone());
            }
            Signalled::Cursor {
                task,
                custody,
                seat: _,
                place: _,
                kept: _,
            } => {
                state.reported.insert(task.clone(), *custody);
            }
            Signalled::News {
                registration: _,
                seat,
                place,
                kept: _,
            } => {
                let furthest = turn::furthest(state.places.get(seat).copied(), *place);
                state.places.insert(seat.clone(), furthest);
            }
            Signalled::Door {
                door: open,
                wakes,
                addresses,
                hands: _,
                kept: _,
            } => {
                state.doors.insert(open.registration.clone(), open.clone());
                if let Some(hands) = state.hands.remove(&open.registration) {
                    let hands = door::reopened(hands, open);
                    state.hands.insert(open.registration.clone(), hands);
                }
                state = put_off(state, wakes.iter().cloned());
                state = looked(state, addresses);
            }
            Signalled::Card {
                registration,
                card,
                addresses,
                kept: _,
            } => {
                state.cards.insert(registration.clone(), *card);
                state = looked(state, addresses);
            }
        }
    }
    state
}

/// Returns `state` with what the courier's decider decided folded in, as a verdict is (§8.2): the
/// plane's entries appended in order, each fact they move put at its new value, each budget put at
/// its new numbers, and what they serve appended to each head. A pass has no act and appends to
/// no measure.
#[must_use]
pub fn reacted(mut state: State, reacted: &Reacted) -> State {
    state = followed(state, &reacted.due, &reacted.facts, &reacted.heads);
    state = rung(state, &reacted.doors, &reacted.ended);
    state = looked(state, &reacted.later);
    carried(state, &reacted.budgets)
}

/// Returns `state` with what each of `kept` says kept of the address or the task it names, due then.
fn looked(mut state: State, kept: &[(Id, Looked)]) -> State {
    state.looked.extend(kept.iter().cloned());
    put_off(
        state,
        kept.iter().map(|(id, looked)| (id.clone(), looked.next)),
    )
}

/// Returns `state` with each fact named due when it says, where it falls due at any time.
fn put_off(mut state: State, dues: impl Iterator<Item = (Id, Time)>) -> State {
    for (id, at) in dues {
        if let Some(due) = state.dues.get_mut(&id) {
            *due = at;
        }
    }
    state
}

/// Returns `state` with what the decider of a door's reply decided folded in, as a pass's is
/// (§8.4): its entries appended in order, each fact they move put at its new value, what they
/// serve appended to each head, each budget put at its new numbers, and the doors' hands and the
/// hand it ended put. A reply whose take is refused is folded as any other: its decider gives what
/// it leaves.
#[must_use]
pub fn replied(mut state: State, replied: &Replied) -> State {
    state = followed(state, &replied.entries, &replied.facts, &replied.heads);
    state = rung(state, &replied.doors, replied.ended.as_slice());
    if let Some(at) = replied.entries.last().map(|entry| entry.time) {
        state = measured(state, at, &replied.measures);
    }
    carried(state, &replied.budgets)
}

/// Returns `state` with each of `measures` appended at `at`.
fn measured(mut state: State, at: Time, measures: &[Appended]) -> State {
    for appended in measures {
        (state.measures)
            .entry((appended.measure.clone(), appended.group.clone()))
            .or_default()
            .push((at, appended.amount));
    }
    state
}

/// Returns `state` with each door's hands of `doors` put at their new value, and each hand of
/// `ended` put as the last ended at its door's key.
fn rung(mut state: State, doors: &[(Id, Hands)], ended: &[Ended]) -> State {
    for (registration, hands) in doors {
        state.hands.insert(registration.clone(), hands.clone());
    }
    for hand in ended {
        state.keyed.insert(
            (hand.door.registration.clone(), hand.key.clone()),
            hand.clone(),
        );
    }
    state
}

/// Returns `state` with each budget of `budgets` put at its new numbers (§1.5).
fn carried(mut state: State, budgets: &[Carried]) -> State {
    for carried in budgets {
        state.budgets.insert(
            (carried.carrier.clone(), carried.budget.meter.clone()),
            carried.clone(),
        );
    }
    state
}

/// Returns `state` with the plane's entries `due` appended, each of `facts` put at its value and
/// what `heads` serves appended to each head: what a signal's and a pass's outcomes share.
fn followed(mut state: State, due: &[Entry], facts: &[Fact], heads: &[Served]) -> State {
    state.entries.extend(due.iter().cloned());
    state = stated(state, facts);
    for served in heads {
        state
            .heads
            .entry(served.seat.clone())
            .or_default()
            .push(served.clone());
    }
    state
}

/// Returns `state` with each of `facts`, which one step makes or moves, put at its value, and
/// then keyed as a store keys a step's facts: its due time by its keys (`ledger::keys::of`), read
/// with the role and the message as they stand once the step's own are put, kept until a step
/// moves the fact again. So a fact's due time moves only where a step moves the fact (§8.2).
#[must_use]
pub fn stated(mut state: State, facts: &[Fact]) -> State {
    for fact in facts {
        state = put(state, fact);
    }
    for fact in facts {
        let Some(id) = id(fact) else {
            continue;
        };
        let role = crate::seats::read::hold(fact).and_then(|hold| {
            let (_, region) = crate::seats::read::held(hold);
            state.roles.get(crate::seats::region::of(region).1)
        });
        let message = task::of(fact)
            .and_then(|found| state.facts.get(task::message(found)))
            .and_then(crate::saying::send::message_of);
        let with = crate::ledger::keys::With { role, message };
        match crate::ledger::keys::of(fact, &with).due {
            Some(due) => {
                state.dues.insert(id.clone(), due);
            }
            None => {
                state.dues.remove(id);
            }
        }
    }
    state
}

/// Returns the id a fact is kept under among the facts of a state, where it is kept there: a
/// role, an offer, a clause and a plan's index are kept by their own keys, and fall due at no time.
#[must_use]
pub fn id(fact: &Fact) -> Option<&Id> {
    match fact {
        Fact::Hold(hold) => Some(held(hold)),
        Fact::Message(message) => Some(&message.id),
        Fact::Task(found) => Some(task::id(found)),
        Fact::Gated(gated) => Some(crate::time::gated::id(gated)),
        Fact::Set(set) => Some(crate::saying::set::id(set)),
        Fact::Wakes(wakes) => Some(&wakes.id),
        Fact::Role(_) | Fact::Offer(_) | Fact::Clause(_) | Fact::PlanIndex(_) => None,
    }
}

/// Returns `state` with `fact` put at its value: a role by its name, a gated act by the id the
/// plane made for it, an offer by whom it is to and what it is of, a clause by its scope and its
/// name, a plan's index by its seat and its digest, any other fact by its id.
fn put(mut state: State, fact: &Fact) -> State {
    match fact {
        Fact::Role(role) => {
            state.roles.insert(role.name.clone(), role.clone());
        }
        Fact::Hold(hold) => {
            state.facts.insert(held(hold).clone(), fact.clone());
        }
        Fact::Message(message) => {
            state.facts.insert(message.id.clone(), fact.clone());
        }
        Fact::Task(task) => {
            state.facts.insert(task::id(task).clone(), fact.clone());
        }
        Fact::Gated(gated) => {
            state
                .facts
                .insert(crate::time::gated::id(gated).clone(), fact.clone());
        }
        Fact::Offer(offer) => {
            state.offers.insert(offer.clone());
        }
        Fact::Set(set) => {
            state
                .facts
                .insert(crate::saying::set::id(set).clone(), fact.clone());
        }
        Fact::Clause(clause) => {
            state
                .clauses
                .insert((clause.scope.clone(), clause.name.clone()), clause.clone());
        }
        Fact::Wakes(wakes) => {
            state.facts.insert(wakes.id.clone(), fact.clone());
        }
        Fact::PlanIndex(index) => {
            state.plans.insert(
                (index.seat.clone(), index.digest.clone()),
                index.gated.clone(),
            );
        }
    }
    state
}

/// Returns the clauses that acts put in `scope`, in the order of their names (§6.1).
pub fn clauses<'s>(state: &'s State, scope: &'s Scope) -> impl Iterator<Item = &'s Clause> {
    state
        .clauses
        .iter()
        .filter(move |((of, _), _)| of == scope)
        .map(|(_, clause)| clause)
}

/// Returns one group of a measure over a window, read at a time, off what the state's verdicts
/// appended to it: each amount the window holds (§1.4).
#[must_use]
pub fn window_holds(
    state: &State,
    key: &(Measure, Vec<Grouped>, Window, Time),
) -> Vec<(Time, i64)> {
    let (measure, group, window, now) = key;
    let rows = state
        .measures
        .get(&(measure.clone(), group.clone()))
        .map_or(&[][..], Vec::as_slice);
    crate::ledger::measure::held(rows, *window, *now)
}

/// Returns each fact of `state` whose one due time has come by `at`, in the order of their ids:
/// the due time its keys stated when a step last put it ([`stated`]), as a store keeps it, so that
/// what is due here is what a store's read by due time finds where no signal has moved a due time
/// later (§8.2). A hold's lease is counted from its last renewal alone, so a hold whose silence a
/// heartbeat or work broke since is among them: the courier decides what has come.
#[must_use]
pub fn due(state: &State, at: Time) -> Vec<Fact> {
    (state.dues.iter())
        .filter(|(_, due)| **due <= at)
        .filter_map(|(id, _)| state.facts.get(id))
        .cloned()
        .collect()
}

/// Returns each door of `state` at which a hand's wait has run out by `at`, by its registration,
/// with its hands, in the order of their registrations: as a store's read by due time finds the
/// hands it keeps of each door, by when they next fall due (`seats::door::due`; §8.2, step 8).
#[must_use]
pub fn run_out(state: &State, at: Time) -> Vec<(Id, Hands)> {
    (state.hands.iter())
        .filter(|(_, hands)| door::due(hands).is_some_and(|due| due <= at))
        .map(|(id, hands)| (id.clone(), hands.clone()))
        .collect()
}

/// Returns a hold's id.
const fn held(hold: &Hold) -> &Id {
    match hold {
        Hold::Live(live) => &live.id,
        Hold::Ended(ended) => &ended.id,
    }
}

/// Returns a turn's key: the registration that pulled it, its incarnation and its name (§4.6).
fn turned(turn: &Turn) -> (Id, Generation, Name) {
    match turn {
        Turn::Open(open) => (
            open.registration.clone(),
            open.incarnation,
            open.name.clone(),
        ),
        Turn::Ended(ended) => (
            ended.registration.clone(),
            ended.incarnation,
            ended.name.clone(),
        ),
    }
}
