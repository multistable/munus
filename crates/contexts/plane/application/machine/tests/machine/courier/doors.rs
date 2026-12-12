// SPDX-License-Identifier: Apache-2.0
//! The courier at a door that rings a bell (§8.2, steps 8 and 10; §8.4), simulated: two replicas
//! of the machine over one embedded store, a clock that only the schedule moves, and a door the
//! test scripts, which answers each bell rung at it as the schedule says, or never. Each schedule
//! is drawn from strategies, so that a failure shrinks to the shortest schedule that breaks a
//! property. The properties are the courier's four at a door:
//! - **no reaction lost:** once the door answers every bell `taken`, every task is taken, but at a
//!   key where the door said `gone`;
//! - **none twice:** no hand is rung twice, and each bell rung is a hand its ledger holds;
//! - **one hand at a key:** no bell is rung at a key whose last bell has not ended, by a reply
//!   that counted or the run-out of its wait, and no more are outstanding than the door has at
//!   once;
//! - **late by at most the wait:** after each pass, no hand is outstanding past the time by which
//!   a reply to it counts.
//!
//! Beside them it holds what each reply does: a reply past that time counts for nothing; a key's
//! next attempt waits a minute after its wait ran out, doubling to an hour; and no hand is rung at
//! a key after `gone` there. Nothing a door does moves a task's lines.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use kernel::acts::Stated;
use kernel::acts::Taking;
use kernel::acts::rule::Rule;
use kernel::doors::open::Open;
use kernel::project::{Seen, Thing};
use kernel::saying::task::Position;
use kernel::seats::declare::Declaration;
use kernel::seats::door::{LONGEST, Opening, RETRY, Replying};
use kernel::seats::take::Take;
use kernel::shape::hand::{Carries, Outstanding, Reply};
use kernel::shape::ledger::{Id, Name, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Eligible, Match, Seat};
use munus_machine::{Admission, Failed, Pass};
use proptest::prelude::*;
use proptest::test_runner::Config;

use crate::moving::Point;
use crate::space::{World, answered, lines, name, principal, send, space};

/// The keys the schedule sends to, under the runtime's registration.
const KEYS: u64 = 3;

/// How many hands the door has outstanding at once.
const AT_ONCE: u32 = 2;

/// The wait the door opens with.
const WAIT: u64 = 30;

/// One move of a schedule.
#[derive(Clone, Debug)]
enum Move {
    /// ana sends a task to a key.
    Send(u64),
    /// The first replica passes, or the second.
    Pass(bool),
    /// The second replica passes between the first's read and its commit.
    Race,
    /// The clock moves on by some seconds.
    Advance(u64),
    /// The door answers one of the bells outstanding at it.
    Answer(usize, Answer),
}

/// What the scripted door answers a bell.
#[derive(Clone, Copy, Debug)]
enum Answer {
    /// One of the three replies.
    Says(Reply),
    /// Something that is none of them.
    Garbage,
    /// `taken`, once the time by which a reply counts has passed.
    Late,
}

/// The strategy of one move.
fn one() -> impl Strategy<Value = Move> {
    let answer = prop_oneof![
        3 => Just(Answer::Says(Reply::Taken)),
        1 => Just(Answer::Says(Reply::Refused)),
        1 => Just(Answer::Says(Reply::Gone)),
        1 => Just(Answer::Garbage),
        1 => Just(Answer::Late),
    ];
    prop_oneof![
        3 => (0..KEYS).prop_map(Move::Send),
        4 => any::<bool>().prop_map(Move::Pass),
        1 => Just(Move::Race),
        3 => (1_u64..=200).prop_map(Move::Advance),
        3 => (0_usize..4, answer).prop_map(|(at, answer)| Move::Answer(at, answer)),
    ]
}

/// A bell the door was rung with, and whether its hand has ended.
#[derive(Clone, Debug)]
struct Rung {
    hand: Outstanding,
    ended: bool,
}

/// The simulated world: the machine's two replicas over one store, and what the door saw.
struct Simulated {
    world: World,
    registration: Id,
    tasks: Vec<(Id, Seat)>,
    rung: Vec<Rung>,
    /// The last run-out at each key: its attempt and the time by which its reply counted.
    unanswered: BTreeMap<Seat, (u32, Time)>,
    gone: BTreeSet<Seat>,
    now: u64,
    /// The passes the second replica made between a commit's read and the commit, which landed
    /// first, as they came.
    raced: Arc<Mutex<Vec<Result<Pass, Failed>>>>,
}

impl Simulated {
    /// A space with the role `agent` matched by prefix, its store in memory named `doors`, which
    /// one schedule's world holds at a time, ana at `agent/ana`, and the runtime's
    /// registration at `agent/run`, with a door that has [`AT_ONCE`] hands at once.
    fn new() -> Self {
        let mut world = World::new("doors", lines());
        world.act("owner", None, declared()).unwrap();
        world.act("ana", None, register("ana")).unwrap();
        let registration = match world.act("runtime", None, register("run")) {
            Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
                Some(Referred::One(id)) => id,
                other => panic!("the registration referred to {other:?}"),
            },
            other => panic!("the registration did not land: {other:?}"),
        };
        let opening = Opening {
            credential: Credential("runtime".to_owned()),
            registration: registration.clone(),
            address: name("http://127.0.0.1/door"),
            carries: Carries::Bell,
            wait: Some(Time(WAIT)),
            at_once: Some(AT_ONCE),
        };
        let heard = answered(
            world
                .machine
                .signal::<Open>(&principal("runtime"), &opening),
        );
        assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
        Self {
            world,
            registration,
            tasks: Vec::new(),
            rung: Vec::new(),
            unanswered: BTreeMap::new(),
            gone: BTreeSet::new(),
            now: 0,
            raced: Arc::default(),
        }
    }

    /// Plays one move.
    fn play(&mut self, played: &Move) {
        match played {
            Move::Send(key) => self.send(*key),
            Move::Pass(first) => {
                let pass = if *first {
                    answered(self.world.machine.react())
                } else {
                    answered(self.world.another().react())
                };
                self.raced();
                self.passed(pass);
            }
            Move::Race => {
                let other = self.world.another();
                let into = Arc::clone(&self.raced);
                self.world.machine.store().arm(Point::Commit, move || {
                    into.lock().unwrap().push(answered(other.react()));
                });
                let first = answered(self.world.machine.react());
                self.raced();
                self.passed(first);
            }
            Move::Advance(by) => {
                self.now += by;
                self.world.at(self.now);
            }
            Move::Answer(at, answer) => self.answer(*at, *answer),
        }
    }

    /// ana sends a task to the key `key`.
    fn send(&mut self, key: u64) {
        let to = keyed(key);
        let content = format!("work {}", self.tasks.len());
        let sent = self
            .world
            .act("ana", Some(at("ana")), send(to.clone(), &content));
        self.raced();
        let Ok(Admission::Landed { verdict, .. }) = sent else {
            panic!("the send did not land: {sent:?}");
        };
        if let Some(Referred::One(task)) = verdict.receipt.map(|got| got.refers) {
            self.tasks.push((task, to));
        }
    }

    /// Takes each pass the second replica made at the first's commit point, which landed before
    /// whatever the first then committed.
    fn raced(&mut self) {
        let raced: Vec<_> = self.raced.lock().unwrap().drain(..).collect();
        for pass in raced {
            self.passed(pass);
        }
    }

    /// Takes what a pass came to: its run-outs end their bells, and the door is rung with each
    /// bell it leaves, each held to the properties as it is rung.
    fn passed(&mut self, pass: Result<Pass, Failed>) {
        let pass = pass.unwrap();
        if let Pass::Landed { reacted, .. } = &pass {
            for ended in &reacted.ended {
                if ended.reply.is_none() {
                    self.end(&ended.id);
                    self.unanswered
                        .insert(ended.key.clone(), (ended.attempt, ended.ended));
                }
            }
        }
        let ledger: BTreeSet<Id> = self
            .world
            .ledger()
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        for hand in pass.bells() {
            assert!(
                ledger.contains(&hand.id),
                "a bell rung for a hand the ledger does not hold"
            );
            assert!(
                self.rung.iter().all(|rung| rung.hand.id != hand.id),
                "a hand rung twice: {hand:?}"
            );
            assert!(
                (self.rung.iter()).all(|rung| rung.ended || rung.hand.key != hand.key),
                "two hands outstanding at one key: {hand:?}"
            );
            assert!(!self.gone.contains(&hand.key), "a hand at a key gone there");
            if let Some((attempt, ran_out)) = self.unanswered.get(&hand.key) {
                let doubled = (RETRY.0 << (attempt - 1).min(16)).min(LONGEST.0);
                assert!(
                    self.now >= ran_out.0 + doubled,
                    "a key tried again at {} before its attempt {} was due",
                    self.now,
                    attempt + 1
                );
            }
            self.rung.push(Rung { hand, ended: false });
            let outstanding = self.rung.iter().filter(|rung| !rung.ended).count();
            assert!(
                outstanding <= AT_ONCE as usize,
                "more hands outstanding than at once"
            );
        }
        for rung in self.rung.iter().filter(|rung| !rung.ended) {
            assert!(
                rung.hand.counts_until.0 > self.now,
                "a hand outstanding past its wait after a pass: {rung:?}"
            );
        }
    }

    /// Marks the bell of the hand `id` ended.
    fn end(&mut self, id: &Id) {
        for rung in self.rung.iter_mut().filter(|rung| rung.hand.id == *id) {
            rung.ended = true;
        }
    }

    /// The door answers the `at`-th bell outstanding at it, as `answer` says.
    fn answer(&mut self, at: usize, answer: Answer) {
        let open: Vec<Rung> = self
            .rung
            .iter()
            .filter(|rung| !rung.ended)
            .cloned()
            .collect();
        let Some(rung) = open.get(at % open.len().max(1)).cloned() else {
            return;
        };
        let reply = match answer {
            Answer::Says(reply) => Some(reply),
            Answer::Garbage => None,
            Answer::Late => {
                self.now = self.now.max(rung.hand.counts_until.0 + 1);
                self.world.at(self.now);
                Some(Reply::Taken)
            }
        };
        let replying = Replying {
            door: self.registration.clone(),
            task: rung.hand.task.clone(),
            answer: reply,
        };
        let replied = answered(self.world.machine.reply(&replying)).unwrap();
        self.raced();
        let counts = reply.is_some() && self.now <= rung.hand.counts_until.0;
        if !counts {
            assert!(
                replied.entries.is_empty(),
                "a reply that counts for nothing recorded"
            );
            return;
        }
        if replied.refused.is_some() {
            return;
        }
        assert!(replied.ended.is_some(), "a reply that counts ended no hand");
        self.end(&rung.hand.id);
        self.unanswered.remove(&rung.hand.key);
        if reply == Some(Reply::Gone) {
            self.gone.insert(rung.hand.key.clone());
        }
    }

    /// Answers every bell `taken` and passes, the clock moving on, until nothing is rung: then
    /// every task is taken but at a key gone at the door, and none moved a line.
    fn drained(&mut self) {
        for _ in 0..64 {
            self.now += 3_601;
            self.world.at(self.now);
            let pass = answered(self.world.machine.react());
            self.raced();
            self.passed(pass);
            let open: Vec<Rung> = self
                .rung
                .iter()
                .filter(|rung| !rung.ended)
                .cloned()
                .collect();
            for _ in &open {
                self.answer(0, Answer::Says(Reply::Taken));
            }
        }
        for (task, key) in &self.tasks {
            let seen = self.world.read("ana", at("ana"), Thing::Task(task.clone()));
            let Ok(Seen::Task {
                task: found,
                position,
                ..
            }) = seen
            else {
                panic!("ana does not see {task:?}: {seen:?}");
            };
            let waits = matches!(position, Position::Waiting);
            assert!(
                !waits || self.gone.contains(key),
                "a task still waits at a key a door serves: {task:?}"
            );
            let history = kernel::saying::task::history(&found);
            assert_eq!((history.releases, history.redrives), (0, 0));
        }
    }
}

/// The owner's declaration of the role `agent`, whose seats are matched by prefix.
fn declared() -> Stated {
    Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: Declaration {
            keys: Some(true),
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: Some(Match::Prefix),
            keepalive: None,
        },
    })
}

/// A registration at `agent/<point>`, in its taker's own name.
fn register(point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: at(point),
        incarnation: None,
    }))
}

/// The seat `agent/<point>`.
fn at(point: &str) -> Seat {
    Seat {
        space: space(),
        role: name("agent"),
        point: Name(point.to_owned()),
    }
}

/// The key `agent/run/k<key>`.
fn keyed(key: u64) -> Seat {
    at(&format!("run/k{key}"))
}

proptest! {
    #![proptest_config(Config {
        cases: 48,
        failure_persistence: None,
        ..Config::default()
    })]

    /// Every schedule of sends, passes by two replicas, races between them, moves of the clock and
    /// a door's answers keeps the courier's four properties at a door, and what each reply does.
    ///
    /// Scenario: a space whose role `agent` is matched by prefix, ana at `agent/ana`, the runtime
    /// registered at `agent/run` with a door that rings a bell, waits 30 seconds and has two hands
    /// at once; each schedule of up to 40 moves, then the door answering every bell `taken` while
    /// the clock moves on an hour at a time (§8.2, §8.4).
    ///
    /// Expected behavior:
    /// - no hand is rung twice, and each bell rung is a hand the ledger holds;
    /// - no bell is rung at a key whose last has not ended, nor past two at once;
    /// - after each pass no hand is outstanding past its wait;
    /// - a reply past its time records nothing, a key's next attempt waits a minute after its run
    ///   out, doubling to an hour, and nothing is rung at a key after `gone`;
    /// - at the end every task is taken, but at a key gone at the door, and none was released.
    #[test]
    fn every_schedule_keeps_the_courier_s_properties_at_a_door(
        schedule in proptest::collection::vec(one(), 1..40),
    ) {
        let mut simulated = Simulated::new();
        for played in &schedule {
            simulated.play(played);
        }
        simulated.drained();
    }
}
