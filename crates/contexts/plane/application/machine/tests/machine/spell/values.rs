// SPDX-License-Identifier: Apache-2.0
//! The values the machine's tests spell: each with every field other than its default, and every
//! list of two, so that a field dropped or two read back in another order is seen.

use kernel::shape::act::{Act, Waits};
use kernel::shape::envelope::{
    About, Declared, End, Envelope, Kind, Label, Lifetime, Recorded, Said, Source,
};
use kernel::shape::ledger::{
    Amount, Bookmark, Budget, Digest, Effect, Entry, Generation, Id, Meter, Name, Outcome,
    Revision, Space, Time,
};
use kernel::shape::machine::{Audience, Grade, Reaction, Timing};
use kernel::shape::parties::{Author, Capacity, Party, Plane, Principal, Runtime, Selection};
use kernel::shape::rules::{Compartment, Enactment, Epoch, Installation, Scope};
use kernel::shape::saying::{Message, Synopsis};
use kernel::shape::seats::{
    Breaks, Eligible, Ended, Ending, Hold, Holder, Lands, Lapse, Lease, Live, Match, OnFull,
    Places, Region, Role, Seat, Token,
};
use kernel::shape::task::{
    self, Acted, Arrival, Canceled, Changed, Closed, Custodian, Custody, Deferral, Former, Granted,
    Handing, History, Milestones, Owed, Reason, Stamp, Taken, Task, Waiting, Wake, Working,
};
use store::Keys;

/// Keys a fact is found by, which the machine passes as it is given them.
pub fn keys() -> Keys {
    Keys {
        parties: vec![Party::Seat(seat("agent", "bo"))],
        regions: vec![Region::Seat(seat("review", "space"))],
        within: Vec::new(),
        due: Some(Time(4)),
        counts: Vec::new(),
    }
}

/// The id `text`.
pub fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The name `text`.
fn name(text: &str) -> Name {
    Name(text.to_owned())
}

/// The space `work`.
fn space() -> Space {
    Space(name("work"))
}

/// The seat `<role>/<point>` of `work`.
pub fn seat(role: &str, point: &str) -> Seat {
    Seat {
        space: space(),
        role: name(role),
        point: name(point),
    }
}

/// The principal `who`.
pub fn principal(who: &str) -> Principal {
    Principal(name(who))
}

/// ana's act as `agent/ana`, in the capacity of the hold `h1`, by a chain of two generations.
pub fn ana() -> Author {
    Author::Principal {
        principal: principal("ana"),
        seat: seat("agent", "ana"),
        capacity: Some(Capacity::Hold(id("h1"))),
        chain: vec![Generation(2), Generation(3)],
    }
}

/// The source of an act by ana, on behalf of bo, under `t0`, in two epochs.
fn source() -> Source {
    Source {
        act: id("a1"),
        author: ana(),
        behalf: Some(principal("bo")),
        parent: Some(id("t0")),
        epochs: vec![
            Epoch {
                scope: Scope::Space(space()),
                number: Generation(4),
            },
            Epoch {
                scope: Scope::Installation(Installation(name("here"))),
                number: Generation(5),
            },
        ],
    }
}

/// What an author stated: a value of each kind, two fields and a budget.
fn declared() -> Declared {
    Declared {
        said: vec![
            Said::Name(name("x")),
            Said::Seat(seat("agent", "bo")),
            Said::Seats(vec![seat("agent", "cy"), seat("agent", "di")]),
            Said::Digest(Digest("d".to_owned())),
            Said::Number(-3),
            Said::Waits(Waits::Approval(vec![principal("owner"), principal("cy")])),
        ],
        fields: vec![
            (name("to"), Said::Seat(seat("agent", "bo"))),
            (name("set"), Said::Waits(Waits::Set(id("s1")))),
        ],
        budgets: vec![Budget {
            meter: Meter(name("money")),
            amount: Amount(12),
            drawn_on: Some(id("t0")),
        }],
    }
}

/// An envelope in which every field holds a value other than its default, and every list two.
fn envelope() -> Envelope {
    Envelope {
        kind: Kind::Task(Some(name("review"))),
        source: source(),
        parties: vec![
            (Label::Creditor, Party::Seat(seat("agent", "ana"))),
            (Label::Debtor, Party::Seat(seat("agent", "bo"))),
            (
                Label::Witness,
                Party::Selection(Selection {
                    seats: vec![seat("agent", "cy"), seat("agent", "di")],
                    digest: Digest("sel".to_owned()),
                }),
            ),
            (Label::Subject, Party::Plane(Plane)),
        ],
        scope: Scope::Compartment(Compartment {
            space: space(),
            name: name("desk"),
        }),
        about: Some(About {
            fact: id("t0"),
            generation: Some(Generation(6)),
            digest: Some(Digest("about".to_owned())),
        }),
        audience: Audience {
            parties: vec![Party::Scope(Scope::Enactment(Enactment {
                space: space(),
                protocol: name("p"),
                key: name("k"),
            }))],
            grade: Grade::Envelope,
            timing: Timing::Frozen(Revision(7)),
        },
        lifetime: Lifetime {
            started: Time(5),
            generation: Generation(8),
            ends: vec![
                End::Deadline(Time(100)),
                End::Lease(Lease {
                    silence: Time(30),
                    breaks: Breaks::Work,
                }),
                End::Term(Time(90)),
                End::Source(id("h1")),
                End::Condition(name("done")),
            ],
        },
        declared: declared(),
        observed: vec![
            Recorded::Witnessed {
                by: Party::Seat(seat("agent", "cy")),
                over: Digest("w".to_owned()),
            },
            Recorded::Unverified,
            Recorded::Breached {
                norm: name("n"),
                by: id("e1"),
            },
            Recorded::Superseded { by: id("t2") },
        ],
        evidence: vec![id("e1"), id("e2")],
        serves: Some(id("t0")),
    }
}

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
        pause: super::fourth::pause(),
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
            owed: Some(Owed {
                to: seat("agent", "bo"),
                calls: 2,
                next: Some(Time(21)),
            }),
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
/// next call set; taken, answered, owed no more; at work, owed and waiting for a door, never
/// called, beside the wake a message that joined it owed at its sender's seat, called once.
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
            owed: Some(Owed {
                to: seat("agent", "ana"),
                calls: 1,
                next: Some(Time(30)),
            }),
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
            history: with(vec![sent(granted(None))]),
        }),
        Task::Working(Working {
            id: id("t1"),
            envelope,
            message: id("m1"),
            to,
            custody: custody(),
            taken_on: Time(17),
            history: with(vec![
                sent(granted(Some(Owed {
                    to: seat("agent", "bo"),
                    calls: 0,
                    next: None,
                }))),
                joined,
            ]),
        }),
    ]
}

/// bo's agent's hold of `review/space`, live, in every field other than its default.
fn live() -> Live {
    Live {
        id: id("h2"),
        holder: Holder::Seat(seat("agent", "bo")),
        region: Region::Prefix {
            space: space(),
            role: name("review"),
            prefix: name("sp"),
        },
        units: 2,
        limit: Some(3),
        generation: Generation(4),
        token: Token {
            generation: Generation(5),
            revision: Some(Revision(6)),
        },
        began: Time(7),
        taken: Revision(8),
        renewed: Time(9),
        source: Some(id("h1")),
    }
}

/// The live hold, and the same ended by each ending.
pub fn holds() -> Vec<Hold> {
    let Live {
        id,
        holder,
        region,
        units,
        limit: _,
        generation,
        token: _,
        began: _,
        taken: _,
        renewed: _,
        source: _,
    } = live();
    let ended = |ending: Ending| {
        Hold::Ended(Ended {
            id: id.clone(),
            holder: holder.clone(),
            region: region.clone(),
            units,
            generation,
            ended: Time(10),
            ending,
        })
    };
    vec![
        Hold::Live(live()),
        ended(Ending::Release),
        ended(Ending::Hand(Holder::Principal(principal("cy")))),
        ended(Ending::Lapse(Lapse::Lease)),
        ended(Ending::Lapse(Lapse::Term)),
        ended(Ending::Lapse(Lapse::Revoke)),
        ended(Ending::Lapse(Lapse::Source)),
        ended(Ending::Lapse(Lapse::Restore)),
    ]
}

/// A role in which every field holds a value other than its default.
pub fn role() -> Role {
    Role {
        name: name("review"),
        declarer: principal("owner"),
        keys: true,
        eligible: Eligible::Principals(vec![principal("ana"), principal("bo")]),
        carries: vec![name("member"), name("lead")],
        places: Places {
            lower: 1,
            upper: Some(2),
        },
        matching: Match::Interval,
        keepalive: true,
        on_full: OnFull::Gate,
        lands: Lands::Appoint(Party::Seat(seat("agent", "ana"))),
        lease: Some(Lease {
            silence: Time(30),
            breaks: Breaks::Presence,
        }),
        term: Some(Time(40)),
        delay: Some(Time(50)),
        cooloff: Some(Time(60)),
    }
}

/// A message in which every field holds a value other than its default.
pub fn message() -> Message {
    Message {
        id: id("m1"),
        envelope: envelope(),
        to: Party::Seat(seat("agent", "bo")),
        thread: name("thread"),
        synopsis: Some(Synopsis {
            question: "q".to_owned(),
            summary: "s".to_owned(),
            guidance: "g".to_owned(),
            entities: vec![name("e1"), name("e2")],
        }),
        content: Digest("x".to_owned()),
    }
}

/// An entry by ana with a chain, one by the owner and one of the plane, each naming two facts.
pub fn entries() -> Vec<Entry> {
    let entry = |author: Author, act: Act, outcome: Outcome| Entry {
        generation: Generation(1),
        revision: Revision(9),
        time: Time(10),
        author,
        act,
        declared: envelope().declared,
        id: id("a1"),
        digest: Digest("a1's".to_owned()),
        outcome,
        effects: vec![Effect { fact: id("t1") }, Effect { fact: id("m1") }],
    };
    vec![
        entry(ana(), Act::Send, Outcome::Gated),
        entry(
            Author::Owner(principal("owner")),
            Act::Rule,
            Outcome::Admitted,
        ),
        entry(
            Author::Plane(Plane),
            Act::Reaction(Reaction::End),
            Outcome::Applied { due: Time(11) },
        ),
    ]
}
