// SPDX-License-Identifier: Apache-2.0
//! The keys a fact is found by (§1.2, §1.4): the parties it names, the regions it covers, when it
//! next falls due, and each group of a measure over live facts it counts in. Whoever keeps a fact
//! keeps it under these, and every later decision reads it by them: a hold missing from a region
//! lets a second take in, and a count missing from a group lets a repeat through.
//!
//! A key depends on the fact and on what [`With`] holds beside it, never on the clock or on
//! whether a line stands: a measure's window is applied where it is read, so a line set later
//! reads the facts kept before it.

use alloc::vec;
use alloc::vec::Vec;

use crate::rules::guards;
use crate::saying::task;
use crate::seats::{door, read};
use crate::shape::act::{Gated, Opens};
use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Fact, Keys};
use crate::shape::parties::{Author, Party};
use crate::shape::saying::{Message, Set};
use crate::shape::seats::{Ending, Hold, Holder, Offering, Region, Role};
use crate::shape::task::{Granted, Taken, Task, Wake, Working};

/// What a fact's keys need besides the fact: a hold's role, which says when it next falls due,
/// and a task's message, whose content's digest `repeats` groups it by (§3.2, §6.7). Each other
/// kind needs nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct With<'a> {
    /// The role of the hold, where the fact is one.
    pub role: Option<&'a Role>,
    /// The message of the task, where the fact is one.
    pub message: Option<&'a Message>,
}

/// Returns the keys `fact` is found by, kind by kind (§1.2, §1.4):
/// - a role, none: it is found by its name; a clause, none: it is found by its scope and name; a
///   plan's index, none: it is found by its seat and its digest;
/// - a hold, its holder where that is a seat; its region while it is live and after each of the
///   five lapses (`Lease`, `Term`, `Revoke`, `Source` and `Restore`), whatever its role's
///   `delay`, since a take holds a lapse to the delay in force (`seats::take::occupying`; §3.3,
///   rule 2), and none after a release or a hand; due while it is live, at [`read::due`], and at
///   no time once ended, a `delay` included;
/// - a message, its envelope's parties;
/// - a task, its envelope's parties; while it is open, due at the earlier of its envelope's
///   deadline, a copy's under a set being its set's, which no `amend` moves (§4.7), the time to
///   reply by of a question that stops its clock (§4.3, §5), while it waits at its seat and is not
///   set aside, when the courier next hands it at a door (§8.2, step 10), and, while a holder
///   that took it at a door has it, the line on its staying unfetched (§8.2, step 9); a task gated
///   at a cap, at its deadline and, while a step that freed a place at its seat has woken it, at
///   once, never while it sleeps, so that the courier reads it only once room may have come for
///   it (§6.7; §8.2, step 7; `rules::room`); and what it counts in, by [`guards::counts`]; and,
///   while it waits at its seat and is not set aside, found within that seat, where a door opened
///   over it finds it (§8.4), as one gated there is, where a step that frees a place finds it; and,
///   whatever its position, within each seat a wake owed to it is owed at (§8.4, rule 7);
/// - a gated act, the seat its author acts as and the seat it would send to, a plan's author's seat
///   alone, since only its author sees a plan until it passes (§5); while it waits, due at its
///   expiry, and what it counts in, by [`guards::counts_waiting`];
/// - an offer, the seat it offers;
/// - a set, its sender; due at its deadline while it is open;
/// - what is owed of wakes at an address, found within it while anything is; due when the plane looks
///   at it next.
///
/// An ended fact counts in nothing and falls due at no time.
#[must_use]
pub fn of(fact: &Fact, with: &With<'_>) -> Keys {
    match fact {
        Fact::Role(_) | Fact::Clause(_) | Fact::PlanIndex(_) => Keys::default(),
        Fact::Wakes(wakes) => Keys {
            within: (wakes.requests.first())
                .map(|_| Region::Seat(wakes.to.clone()))
                .into_iter()
                .collect(),
            due: Some(wakes.next),
            ..Keys::default()
        },
        Fact::Hold(hold) => held(hold, with.role),
        Fact::Message(message) => Keys {
            parties: parties(&message.envelope),
            regions: Vec::new(),
            within: Vec::new(),
            due: None,
            counts: Vec::new(),
        },
        Fact::Task(task) => owed(task, with.message),
        Fact::Gated(gated) => waited(gated),
        Fact::Offer(offer) => {
            let Offering::Seat(seat) = &offer.of;
            Keys {
                parties: vec![Party::Seat(seat.clone())],
                regions: Vec::new(),
                within: Vec::new(),
                due: None,
                counts: Vec::new(),
            }
        }
        Fact::Set(set) => {
            let (sender, due) = match set {
                Set::Open(open) => (&open.sender, Some(open.deadline)),
                Set::Closed(closed) => (&closed.sender, None),
            };
            Keys {
                parties: vec![Party::Seat(sender.clone())],
                regions: Vec::new(),
                within: Vec::new(),
                due,
                counts: Vec::new(),
            }
        }
    }
}

/// The keys of a hold of `role`.
fn held(hold: &Hold, role: Option<&Role>) -> Keys {
    let (holder, region) = read::held(hold);
    let parties = match holder {
        Holder::Seat(seat) => vec![Party::Seat(seat.clone())],
        Holder::Principal(_) => Vec::new(),
    };
    let (keeps, due) = match hold {
        Hold::Live(live) => (true, role.and_then(|role| read::due(role, live))),
        Hold::Ended(ended) => match ended.ending {
            Ending::Lapse(_) => (true, None),
            Ending::Release | Ending::Hand(_) => (false, None),
        },
    };
    Keys {
        parties,
        regions: if keeps {
            vec![region.clone()]
        } else {
            Vec::new()
        },
        within: Vec::new(),
        due,
        counts: Vec::new(),
    }
}

/// Returns when `task` falls due by its own clock, as its keys say (§8.2): at its deadline, at the
/// time its reply is owed by, at its key's next attempt at a door while it waits and is not set
/// aside, while it is in hand, when its hand at a door is left unfetched, and, while a wake is owed
/// to it, at the soonest of each such wake's next call and, once called, its fold's end (§8.4, rule
/// 7); once it is closed, only at what is owed of its wakes.
#[must_use]
pub fn due(task: &Task) -> Option<crate::shape::ledger::Time> {
    let envelope = task::envelope(task);
    let history = task::history(task);
    let reply = history.pause.reply.map(|open| open.by);
    let wake = (history.wakes.iter())
        .filter_map(|arrival| woken(&arrival.wake))
        .min();
    match task {
        Task::Gated(gated) => [task::deadline(envelope), gated.history.hands.next, wake]
            .into_iter()
            .flatten()
            .min(),
        Task::Waiting(waiting) => [
            task::deadline(envelope),
            reply,
            waiting
                .history
                .hands
                .next
                .filter(|_| waiting.aside.is_none()),
            wake,
        ]
        .into_iter()
        .flatten()
        .min(),
        Task::Taken(Taken {
            id: _,
            envelope: _,
            message: _,
            to: _,
            custody,
            taken_on: _,
            history: _,
        })
        | Task::Working(Working {
            id: _,
            envelope: _,
            message: _,
            to: _,
            custody,
            taken_on: _,
            history: _,
        }) => [
            task::deadline(envelope),
            reply,
            crate::seats::door::unfetched_by(custody),
            wake,
        ]
        .into_iter()
        .flatten()
        .min(),
        Task::Closed(_) => wake,
    }
}

/// Returns when a wake owed to a task falls due by its own clock, whatever the task's position
/// (§8.4, rule 7): at its next call, where a door serves its address, and, once it was called, at
/// its fold's end, after which it is owed no more; at [`door::AWAITED`], which a door's opening
/// brings forward, where it waits for a door and was never called; none where none is owed.
fn woken(wake: &Wake) -> Option<crate::shape::ledger::Time> {
    let (ends, owed) = match wake {
        Wake::Granted(Granted { at: _, ends, owed }) => (*ends, owed),
        Wake::Ended | Wake::Folded | Wake::Deferred(_) => return None,
    };
    let awaited = (owed.next.is_none() && owed.calls == 0).then_some(door::AWAITED);
    [owed.next, (owed.calls > 0).then_some(ends), awaited]
        .into_iter()
        .flatten()
        .min()
}

/// The keys of a task whose message is `message`: found within its seat's region while it waits
/// there, not set aside, or is gated at a cap of it, and, whatever its position, within the seat
/// each wake owed to it is owed at, so that a read of a region finds each wake owed at the seats it
/// covers (§8.4, rule 7): a holder's message to its sender owes one at the sender's seat.
fn owed(task: &Task, message: Option<&Message>) -> Keys {
    let envelope = task::envelope(task);
    let due = due(task);
    let mut within = match task {
        Task::Waiting(waiting) if waiting.aside.is_none() => vec![Region::Seat(waiting.to.clone())],
        Task::Gated(gated) => vec![Region::Seat(gated.to.clone())],
        Task::Waiting(_) | Task::Taken(_) | Task::Working(_) | Task::Closed(_) => Vec::new(),
    };
    for (_, granted) in door::owes(task) {
        let region = Region::Seat(granted.owed.to.clone());
        if !within.contains(&region) {
            within.push(region);
        }
    }
    Keys {
        parties: parties(envelope),
        regions: Vec::new(),
        within,
        due,
        counts: guards::counts(task, message),
    }
}

/// The keys of a gated act.
fn waited(gated: &Gated) -> Keys {
    let (author, opens) = match gated {
        Gated::Waiting(waiting) => (&waiting.author, &waiting.opens),
        Gated::Passed(passed) => (&passed.author, &passed.opens),
        Gated::Ended(ended) => (&ended.author, &ended.opens),
    };
    let mut parties = match author {
        Author::Principal {
            principal: _,
            seat,
            capacity: _,
            chain: _,
        } => vec![Party::Seat(seat.clone())],
        Author::Owner(_) | Author::Plane(_) => Vec::new(),
    };
    match opens {
        Opens::Send(send) => parties.push(Party::Seat(send.to.clone())),
        Opens::Plan(_) => {}
    }
    let (due, counts) = match gated {
        Gated::Waiting(waiting) => (Some(waiting.expires), guards::counts_waiting(waiting)),
        Gated::Passed(_) | Gated::Ended(_) => (None, Vec::new()),
    };
    Keys {
        parties,
        regions: Vec::new(),
        within: Vec::new(),
        due,
        counts,
    }
}

/// The parties an envelope names, in its order.
fn parties(envelope: &Envelope) -> Vec<Party> {
    envelope
        .parties
        .iter()
        .map(|(_, party)| party.clone())
        .collect()
}
