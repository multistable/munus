// SPDX-License-Identifier: Apache-2.0
//! A space in which many things have fallen due, for the tests of a pass that cannot be decided
//! within its rounds: made in memory with a clock the test moves, its role `agent` matched by
//! prefix, ana at `agent/ana` to send, and doors that answer nothing or `taken`, as the test says.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use kernel::acts::rule::{Limited, Rule};
use kernel::acts::{Made, Stated, Taking};
use kernel::doors::open::{Describe, Open};
use kernel::saying::send::{Addressed, Send, Topic};
use kernel::seats::declare::Declaration;
use kernel::seats::door::{Carding, Opening, Replying};
use kernel::seats::take::Take;
use kernel::shape::hand::{Carries, Outstanding, Reply};
use kernel::shape::ledger::{Digest, Id, Name, Space, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::{Credential, Principal};
use kernel::shape::rules::{Bound, Line};
use kernel::shape::seats::{Card, Eligible, Match, Places, Seat, Waking};
use store::MemoryAnchor;
use store_embedded::{Clock, Embedded, Memory};

use crate::machine::{Admission, Failed, Machine, Pass, ROUNDS, Setting, Standing};
use crate::tests::{own, ready};

/// The time by which every bell rung at 0 has run out, and before its key is tried again.
pub(super) const RAN_OUT: u64 = 31;

/// The time by which a task taken at a door at 0 and never fetched is taken back.
pub(super) const DAY_ON: u64 = 86_401;

/// A clock that reads what the test sets it to.
#[derive(Clone, Default)]
pub(super) struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// The space, its machine, and the clock its store reads.
pub(super) struct Due {
    /// The place, which keeps the store in memory while it stands.
    _place: Memory<Hands>,
    /// The clock.
    hands: Hands,
    /// The machine.
    pub(super) machine: Machine<Embedded<Hands>, MemoryAnchor>,
    /// The acts made, for their ids.
    acts: u32,
}

/// What passes at one time came to.
#[derive(Default)]
pub(super) struct Passed {
    /// Those that landed.
    pub(super) landed: Vec<Pass>,
    /// The words of each that failed.
    pub(super) said: Vec<String>,
}

impl Passed {
    /// The bells they left to ring.
    pub(super) fn bells(&self) -> Vec<Outstanding> {
        self.landed.iter().flat_map(Pass::bells).collect()
    }

    /// The tasks they left bells for.
    pub(super) fn rung(&self) -> Vec<Id> {
        (self.bells().into_iter()).map(|bell| bell.task).collect()
    }

    /// How many wakes' calls they left to be made.
    pub(super) fn called(&self) -> usize {
        (self.landed.iter()).map(|pass| pass.calls().len()).sum()
    }
}

/// The name of the space.
fn space() -> Space {
    Space(Name("work".to_owned()))
}

/// The principal `who`.
fn principal(who: &str) -> Principal {
    Principal(Name(who.to_owned()))
}

/// The seat `agent/<point>`.
pub(super) fn at(point: &str) -> Seat {
    Seat {
        space: space(),
        role: Name("agent".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// The setting under which a wake is called again for 900 seconds, and, where `unattended` is given,
/// a seat has at most as many unattended tasks, with a hundred gated behind them.
fn setting(unattended: Option<u32>) -> Setting {
    let caps = unattended.map(|cap| {
        [
            ("unattended", Bound::Count(cap)),
            ("gated", Bound::Count(100)),
        ]
    });
    let wakes = [
        ("wakes", Bound::Count(12)),
        ("fold", Bound::Length(Time(900))),
    ];
    Setting {
        space: space(),
        owner: principal("owner"),
        standing: (wakes.into_iter())
            .chain(caps.into_iter().flatten())
            .map(|(guard, bound)| Standing {
                guard: Name(guard.to_owned()),
                line: Line { bound },
            })
            .collect(),
    }
}

impl Due {
    /// The space at 0, each seat of two places, where a hold ends `term` seconds after its take, where one is given, and a
    /// seat has at most `unattended` unattended tasks, where that is.
    pub(super) fn new(term: Option<u64>, unattended: Option<u32>) -> Self {
        let hands = Hands::default();
        let place = Memory::new(&own("due"), hands.clone()).unwrap();
        let machine = Machine::new(
            place.open().unwrap(),
            MemoryAnchor::default(),
            setting(unattended),
        );
        ready(machine.make()).unwrap();
        let mut due = Self {
            _place: place,
            hands,
            machine,
            acts: 0,
        };
        let role = Rule::Role {
            name: Name("agent".to_owned()),
            declaration: Declaration {
                keys: Some(true),
                eligible: Some(Eligible::Any),
                places: Some(Places {
                    lower: 1,
                    upper: Some(2),
                }),
                carries: Vec::new(),
                lease: None,
                term: term.map(Time),
                delay: None,
                matching: Some(Match::Prefix),
                keepalive: None,
            },
        };
        due.act("owner", None, Stated::Rule(role));
        due.registered("ana");
        due
    }

    /// Sets the clock to `at`.
    pub(super) fn at(&self, at: u64) {
        self.hands.0.store(at, Ordering::SeqCst);
    }

    /// Makes an act by `who`, as `seat`, which must land, and returns the id it referred to.
    pub(super) fn act(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Option<Id> {
        self.acts += 1;
        let id = format!("act-{}", self.acts);
        let made = Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            under: None,
            digest: Digest(format!("{id}'s")),
            id: Id(id),
            stated,
        };
        match ready(self.machine.admit(&principal(who), &made, b"content")) {
            Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
                Some(Referred::One(id)) => Some(id),
                _ => None,
            },
            other => panic!("the act of `{who}` came to {other:?}"),
        }
    }

    /// The registration of `who`, a principal of its own, at `agent/<who>` and all under it.
    pub(super) fn registered(&mut self, who: &str) -> Id {
        let take = Take {
            seat: at(who),
            incarnation: None,
        };
        self.act(who, None, Stated::Take(Taking::Seat(take)))
            .unwrap()
    }

    /// The registration of `who`, its door open, which waits 30 seconds for a reply.
    pub(super) fn doored(&mut self, who: &str) -> Id {
        let registration = self.registered(who);
        let opening = Opening {
            credential: Credential(who.to_owned()),
            registration: registration.clone(),
            address: Name("http://127.0.0.1/door".to_owned()),
            carries: Carries::Bell,
            wait: None,
            at_once: None,
        };
        ready(self.machine.signal::<Open>(&principal(who), &opening))
            .unwrap()
            .kept
            .unwrap();
        registration
    }

    /// Says on the card of `who`'s `registration` that what runs there is woken when asked.
    pub(super) fn wakeable(&self, who: &str, registration: &Id) {
        let carding = Carding {
            credential: Credential(who.to_owned()),
            registration: registration.clone(),
            card: Card {
                repeat_safe: false,
                shared_state: false,
                wait: None,
                waking: Waking::WhenAsked,
            },
        };
        ready(self.machine.signal::<Describe>(&principal(who), &carding))
            .unwrap()
            .kept
            .unwrap();
    }

    /// ana's send to `agent/<to>` with `deadline`, and the task it opened.
    pub(super) fn sent(&mut self, to: &str, deadline: Option<u64>) -> Id {
        self.sends("ana", to, |send| send.deadline = deadline.map(Time))
            .unwrap()
    }

    /// ana's send to `agent/<to>` that asks for a wake, and the task it opened.
    pub(super) fn waking(&mut self, to: &str) -> Id {
        self.sends("ana", to, |send| send.wake = true).unwrap()
    }

    /// `who`'s send to `agent/<to>`, and the task it opened.
    pub(super) fn sent_by(&mut self, who: &str, to: &str) -> Id {
        self.sends(who, to, |_| {}).unwrap()
    }

    /// `who`'s message to `agent/<to>` about its task `about`, asking for a wake.
    pub(super) fn said(&mut self, who: &str, to: &str, about: &Id) {
        self.sends(who, to, |send| {
            send.about = Some(Topic::Task(about.clone()));
            send.wake = true;
        });
    }

    /// `who`'s send to `agent/<to>`, changed by `with`, and the one fact it referred to, where it
    /// did to one.
    fn sends(&mut self, who: &str, to: &str, with: impl FnOnce(&mut Send)) -> Option<Id> {
        let mut send = Send {
            to: Addressed::Seat(at(to)),
            content: Digest(format!("work {}", self.acts)),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        };
        with(&mut send);
        self.act(who, Some(at(who)), Stated::Send(send))
    }

    /// `who`'s take of the task `id` as `agent/<who>`.
    pub(super) fn taken(&mut self, who: &str, id: &Id) {
        self.act(who, Some(at(who)), Stated::Take(Taking::Task(id.clone())));
    }

    /// The door answers `bell` with `taken`.
    pub(super) fn replied(&self, bell: &Outstanding) {
        let replying = Replying {
            door: bell.door.registration.clone(),
            hand: bell.id.clone(),
            task: bell.task.clone(),
            answer: Some(Reply::Taken),
        };
        ready(self.machine.reply(&replying)).unwrap();
    }

    /// The owner's rule that a seat has at most `unattended` unattended tasks from now on.
    pub(super) fn capped_at(&mut self, unattended: u32) {
        let line = Limited::Line {
            name: Name("unattended".to_owned()),
            line: Line {
                bound: Bound::Count(unattended),
            },
        };
        let limit = Rule::Limit { lines: vec![line] };
        self.act("owner", None, Stated::Rule(limit));
    }

    /// Passes at `now` until one lands nothing and says nothing, and returns those that landed and
    /// the words of each that failed.
    pub(super) fn passed(&self, now: u64) -> Passed {
        self.at(now);
        let mut passed = Passed::default();
        for _ in 0..1_024 {
            match ready(self.machine.react()) {
                Ok(pass @ Pass::Landed { .. }) => passed.landed.push(pass),
                Ok(Pass::Quiet | Pass::Held(_)) => return passed,
                Err(Failed::Fault(words)) => passed.said.push(words),
                Err(failed) => panic!("a pass at {now} came to {failed:?}"),
            }
        }
        panic!("no end of the passes at {now}: {:?}", passed.said);
    }

    /// How many rounds the kernel's pass over everything due at `now` takes: the least cap under
    /// which it is decided, or one past four times the machine's where none of those is enough.
    pub(super) fn rounds(&mut self, now: u64) -> usize {
        self.at(now);
        for rounds in 1..=4 * ROUNDS {
            self.machine.rounds = rounds;
            match ready(self.machine.pass(None)) {
                Ok(_) => return rounds,
                Err(crate::converse::Halt::Failed(failed)) if self.machine.capped(&failed) => {}
                Err(halt) => panic!("the pass at {now} came to {halt:?}"),
            }
        }
        4 * ROUNDS + 1
    }
}
