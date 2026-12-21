// SPDX-License-Identifier: Apache-2.0
//! The tasks the machine's tests spell: one in each position, with its custody and its history,
//! each with every field other than its default, and the wakes each arrival owed.

use kernel::shape::ledger::{Bookmark, Digest, Generation, Meter, Revision, Time};
use kernel::shape::parties::Runtime;
use kernel::shape::task::{
    self, Acted, Arrival, Canceled, Changed, Closed, Custodian, Custody, Deferral, Former, Granted,
    Handing, History, Milestones, Noted, Owed, Position, Reason, Stamp, Taken, Task, Waiting, Wake,
    Working,
};

use super::{envelope, id, name, principal, seat};

/// A custody of a task by bo's agent's seat under the hold `h2`, handed, taken and shown.
fn custody() -> Custody {
    Custody {
        custodian: Custodian::Seat {
            seat: seat("agent", "bo"),
            principal: principal("bo"),
        },
        source: id("h2"),
        milestones: Milestones {
            handed: Some(Time(6)),
            taken: Some(Time(7)),
            shown: Some(Time(8)),
        },
    }
}

/// A task's notes of what it read as, each position once, in the order of their declaration.
pub fn positions() -> Vec<Noted> {
    let all = [
        Position::Gated,
        Position::Waiting,
        Position::Taken,
        Position::Working,
        Position::InputRequired,
        Position::SetAside,
        Position::Closed,
    ];
    (all.into_iter().zip(20..))
        .map(|(position, at)| Noted {
            at: Revision(at),
            position,
        })
        .collect()
}

/// A history in which every field holds a value other than its default.
fn history() -> Box<History> {
    let runtime = Custody {
        custodian: Custodian::Runtime(Runtime {
            principal: principal("bo"),
            seat: seat("agent", "bo"),
            incarnation: Generation(2),
        }),
        ..custody()
    };
    Box::new(History {
        stamp: Stamp {
            depth: 2,
            nearest: vec![
                (Meter(name("money")), id("t0")),
                (Meter(name("tokens")), id("t1")),
            ],
        },
        turn: Some(name("turn-1")),
        gated: Some(id("g1")),
        formers: vec![
            Former {
                custody: runtime,
                ended: Time(9),
                changed: Changed::Transferred,
            },
            Former {
                custody: custody(),
                ended: Time(10),
                changed: Changed::TakenBack,
            },
        ],
        releases: 1,
        redrives: 2,
        offer: Some(Time(11)),
        joined: vec![id("m2"), id("m3")],
        acts: vec![Acted {
            registration: id("h3"),
            incarnation: Generation(1),
            revision: Revision(12),
            time: Time(12),
        }],
        positions: positions(),
        pause: crate::spell::fourth::pause(),
        set: Some(id("s1")),
        hands: Handing {
            counts: vec![(principal("bo"), 2)],
            next: Some(Time(12)),
            taken: Some(Bookmark {
                generation: Generation(1),
                revision: Revision(7),
            }),
        },
        said: Some(Digest("said".to_owned())),
        wakes: vec![sent(Wake::Granted(Granted {
            at: Time(19),
            ends: Time(919),
            owed: Owed {
                to: seat("agent", "bo"),
                calls: 2,
                next: Some(Time(21)),
            },
        }))],
    })
}

/// The wake `t1`'s send owed, as it was decided: `wake`.
fn sent(wake: Wake) -> Arrival {
    Arrival { of: id("t1"), wake }
}

/// A task in each of its open positions, as [`open`] gives them, and a closed one of each ending,
/// its send's wake folded, or deferred by each of the guard, the share and the card.
pub fn tasks() -> Vec<Task> {
    let closed = |(ending, wake): (task::Ending, Wake)| {
        let mut history = history();
        history.wakes = vec![sent(wake)];
        Task::Closed(Closed {
            id: id("t1"),
            envelope: envelope(),
            message: id("m1"),
            to: seat("agent", "bo"),
            ended: Time(20),
            ending,
            taken_on: None,
            aside: Some(Time(15)),
            history,
        })
    };
    let mut tasks = open();
    tasks.extend([
        closed((task::Ending::Completed(task::By::Answer), Wake::Folded)),
        closed((
            task::Ending::Refused(Reason::Gone),
            Wake::Deferred(Deferral::Guard),
        )),
        closed((
            task::Ending::Canceled(Canceled::Close),
            Wake::Deferred(Deferral::Share),
        )),
        closed((task::Ending::Expired, Wake::Deferred(Deferral::Card))),
    ]);
    tasks
}

/// A task in each of its open positions, its send's wake granted: gated and waiting, owed with its
/// next call set; taken, answered and so ended; at work, owed and waiting for a door, never called,
/// beside the wake a message that joined it owed at its sender's seat, called once.
fn open() -> Vec<Task> {
    let granted = |owed| {
        Wake::Granted(Granted {
            at: Time(19),
            ends: Time(919),
            owed,
        })
    };
    let with = |wakes| {
        let mut history = history();
        history.wakes = wakes;
        history
    };
    let joined = Arrival {
        of: id("m2"),
        wake: Wake::Granted(Granted {
            at: Time(20),
            ends: Time(920),
            owed: Owed {
                to: seat("agent", "ana"),
                calls: 1,
                next: Some(Time(30)),
            },
        }),
    };
    let (envelope, to) = (envelope(), seat("agent", "bo"));
    vec![
        Task::Gated(task::Gated {
            id: id("t1"),
            envelope: envelope.clone(),
            message: id("m1"),
            to: to.clone(),
            history: history(),
        }),
        Task::Waiting(Waiting {
            id: id("t1"),
            envelope: envelope.clone(),
            message: id("m1"),
            to: to.clone(),
            taken_on: Some(Time(17)),
            aside: Some(Time(18)),
            history: history(),
        }),
        Task::Taken(Taken {
            id: id("t1"),
            envelope: envelope.clone(),
            message: id("m1"),
            to: to.clone(),
            custody: custody(),
            taken_on: Some(Time(17)),
            history: with(vec![sent(Wake::Ended)]),
        }),
        Task::Working(Working {
            id: id("t1"),
            envelope,
            message: id("m1"),
            to,
            custody: custody(),
            taken_on: Time(17),
            history: with(vec![
                sent(granted(Owed {
                    to: seat("agent", "bo"),
                    calls: 0,
                    next: None,
                })),
                joined,
            ]),
        }),
    ]
}
