// SPDX-License-Identifier: Apache-2.0
//! The courier at a door that rings a bell (§8.2, steps 8 to 10; §8.4), simulated: two replicas
//! of the machine over one embedded store, a clock that only the schedule moves, and a door the
//! test scripts, which answers each bell rung at it as the schedule says, or never, and a runtime
//! that fetches what the door took, or never. Each schedule is drawn from strategies, so that a
//! failure shrinks to the shortest schedule that breaks a property. What the door saw is held to
//! the courier's four properties at a door, and to what each reply and each line does
//! (`doors/seen.rs`). What a read says of each custody a task has had there, and the line on one never
//! fetched, are in `doors/custodies.rs`.

mod custodies;
mod seen;

use std::sync::{Arc, Mutex};

use kernel::acts::Stated;
use kernel::acts::Taking;
use kernel::acts::rule::Rule;
use kernel::doors::open::Open;
use kernel::seats::declare::Declaration;
use kernel::seats::door::{Opening, Replying};
use kernel::seats::take::Take;
use kernel::shape::hand::{Carries, Reply};
use kernel::shape::ledger::{Id, Name, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Eligible, Match, Seat};
use munus_machine::{Admission, Failed, Pass};
use proptest::prelude::*;
use proptest::test_runner::Config;

use crate::moving::Point;
use crate::space::{World, answered, lines, name, principal, send, space};
use seen::Seen;

/// The keys the schedule sends to, under the runtime's registration.
const KEYS: u64 = 3;

/// How many hands the door has outstanding at once.
pub const AT_ONCE: u32 = 2;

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
    /// The runtime fetches one of the tasks the door took, in a turn of its own.
    Fetch(usize),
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
        2 => Just(Move::Race),
        3 => (1_u64..=200).prop_map(Move::Advance),
        1 => (86_000_u64..=90_000).prop_map(Move::Advance),
        3 => (0_usize..4, answer).prop_map(|(at, answer)| Move::Answer(at, answer)),
        1 => (0_usize..4).prop_map(Move::Fetch),
    ]
}

/// The simulated world: the machine's two replicas over one store, and what the door saw.
struct Simulated {
    world: World,
    registration: Id,
    seen: Seen,
    /// The passes the second replica made between a commit's read and the commit, which landed
    /// first, as they came.
    raced: Arc<Mutex<Vec<Result<Pass, Failed>>>>,
    /// The turns the runtime has pulled.
    turns: u64,
}

impl Simulated {
    /// A space with the role `agent` matched by prefix, its store in memory named `doors`, which
    /// one schedule's world holds at a time; ana at `agent/ana`, and the runtime's registration at
    /// `agent/run`, with a door that has [`AT_ONCE`] hands at once.
    fn new() -> Self {
        let mut world = World::new("doors", lines());
        world.act("owner", None, declared()).unwrap();
        world.act("ana", None, register("ana")).unwrap();
        let registration = registered(world.act("runtime", None, register("run")));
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
            seen: Seen::default(),
            raced: Arc::default(),
            turns: 0,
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
            Move::Advance(by) => self.at(self.seen.now + by),
            Move::Answer(at, answer) => self.answer(*at, *answer),
            Move::Fetch(at) => self.fetch(*at),
        }
    }

    /// Moves the clock to `now`.
    fn at(&mut self, now: u64) {
        self.seen.now = now;
        self.world.at(now);
    }

    /// ana sends a task to the key `key`.
    fn send(&mut self, key: u64) {
        let to = keyed(key);
        let content = format!("work {}", self.seen.sent());
        let sent = self
            .world
            .act("ana", Some(at("ana")), send(to.clone(), &content));
        self.raced();
        let Ok(Admission::Landed { verdict, .. }) = sent else {
            panic!("the send did not land: {sent:?}");
        };
        if let Some(Referred::One(task)) = verdict.receipt.map(|got| got.refers) {
            self.seen.sent_to(task, to);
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

    /// Takes what a pass came to, which the door and the ledger are held to.
    fn passed(&mut self, pass: Result<Pass, Failed>) {
        let pass = pass.unwrap();
        let ledger = self
            .world
            .ledger()
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        self.seen.passed(&pass, &ledger);
    }

    /// The door answers the `at`-th bell outstanding at it, as `answer` says.
    fn answer(&mut self, at: usize, answer: Answer) {
        let Some(rung) = self.seen.open(at) else {
            return;
        };
        let reply = match answer {
            Answer::Says(reply) => Some(reply),
            Answer::Garbage => None,
            Answer::Late => {
                self.at(self.seen.now.max(rung.counts_until.0 + 1));
                Some(Reply::Taken)
            }
        };
        let replying = Replying {
            door: self.registration.clone(),
            hand: rung.id.clone(),
            task: rung.task.clone(),
            answer: reply,
        };
        let replied = answered(self.world.machine.reply(&replying)).unwrap();
        self.raced();
        self.seen.replied(&rung, reply, &replied);
    }

    /// The runtime fetches the `at`-th task the door took and nothing fetched, in a turn of its
    /// own.
    fn fetch(&mut self, at: usize) {
        let Some((task, key)) = self.seen.unfetched(at) else {
            return;
        };
        self.turns += 1;
        let turn = format!("turn-{}", self.turns);
        let heard = self.world.pull("runtime", key, &turn, &[task.0.as_str()]);
        self.raced();
        assert!(
            matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))),
            "the runtime could not fetch {task:?}"
        );
        self.seen.fetched(&task);
    }

    /// Answers every bell `taken` and fetches what the door took, passing as the clock moves on an
    /// hour at a time, until a pass leaves no bell outstanding and nothing waits but at a key gone
    /// at the door; then holds what every task came to.
    fn drained(&mut self) {
        for _ in 0..200 {
            self.at(self.seen.now + 3_601);
            let pass = answered(self.world.machine.react());
            self.raced();
            self.passed(pass);
            while self.seen.open(0).is_some() {
                self.answer(0, Answer::Says(Reply::Taken));
            }
            while self.seen.unfetched(0).is_some() {
                self.fetch(0);
            }
            if self.seen.quiet() {
                break;
            }
        }
        assert!(
            self.seen.quiet(),
            "the door never fell quiet: {:?}",
            self.seen
        );
        self.seen.ended(&self.world);
    }
}

/// The id a registration that landed referred to.
pub fn registered(came: Result<Admission, Failed>) -> Id {
    match came {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
            Some(Referred::One(id)) => id,
            other => panic!("the registration referred to {other:?}"),
        },
        other => panic!("the registration did not land: {other:?}"),
    }
}

/// The owner's declaration of the role `agent`, whose seats are matched by prefix.
pub fn declared() -> Stated {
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
pub fn register(point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: at(point),
        incarnation: None,
    }))
}

/// The seat `agent/<point>`.
pub fn at(point: &str) -> Seat {
    Seat {
        space: space(),
        role: name("agent"),
        point: Name(point.to_owned()),
    }
}

/// The key `agent/run/k<key>`.
pub fn keyed(key: u64) -> Seat {
    at(&format!("run/k{key}"))
}

/// Plays `schedule` at a door, then answers every bell `taken` while the clock moves on, until
/// it falls quiet, holding the courier's four properties throughout (the tests below).
fn kept_at_a_door(schedule: &[Move]) {
    let mut simulated = Simulated::new();
    for played in schedule {
        simulated.play(played);
    }
    simulated.drained();
}

proptest! {
    #![proptest_config(Config {
        cases: 8,
        failure_persistence: None,
        ..Config::default()
    })]

    /// Every schedule of sends, passes by two replicas, races between them, moves of the clock,
    /// a door's answers and a runtime's fetches keeps the courier's four properties at a door,
    /// and what each reply and each line does: the first draw of eight schedules, of four.
    ///
    /// Scenario: a space whose role `agent` is matched by prefix, ana at `agent/ana`, the runtime
    /// registered at `agent/run` with a door that rings a bell, waits 30 seconds and has two hands
    /// at once; each of eight schedules of up to 30 moves, some a day long, then the door
    /// answering every bell `taken` and the runtime fetching it while the clock moves on an hour at
    /// a time, until it falls quiet (§8.2, §8.4).
    ///
    /// Expected behavior:
    /// - no hand is rung twice, and each bell rung is a hand the ledger holds;
    /// - no bell is rung at a key whose last has not ended, nor past two at once;
    /// - after each pass no hand is outstanding past its wait, and every key that may be handed
    ///   at then, with a task waiting, has a hand outstanding;
    /// - a key's attempts are a minute after its run-out, doubling to an hour, neither sooner nor
    ///   later; a reply past its time records nothing; nothing is rung at a key after `gone`;
    /// - a task the door took and nothing fetched is taken back a day on, neither sooner nor
    ///   later, and handed again;
    /// - at the end every task is taken, but at a key gone at the door, and none was released.
    #[test]
    fn every_schedule_keeps_the_courier_s_properties_at_a_door_in_its_first_draw(
        schedule in proptest::collection::vec(one(), 1..30),
    ) {
        kept_at_a_door(&schedule);
    }

    /// Every schedule of sends, passes by two replicas, races between them, moves of the clock,
    /// a door's answers and a runtime's fetches keeps the courier's four properties at a door,
    /// and what each reply and each line does: the second draw of eight schedules, of four.
    ///
    /// Scenario: a space whose role `agent` is matched by prefix, ana at `agent/ana`, the runtime
    /// registered at `agent/run` with a door that rings a bell, waits 30 seconds and has two hands
    /// at once; each of eight schedules of up to 30 moves, some a day long, then the door
    /// answering every bell `taken` and the runtime fetching it while the clock moves on an hour at
    /// a time, until it falls quiet (§8.2, §8.4).
    ///
    /// Expected behavior:
    /// - no hand is rung twice, and each bell rung is a hand the ledger holds;
    /// - no bell is rung at a key whose last has not ended, nor past two at once;
    /// - after each pass no hand is outstanding past its wait, and every key that may be handed
    ///   at then, with a task waiting, has a hand outstanding;
    /// - a key's attempts are a minute after its run-out, doubling to an hour, neither sooner nor
    ///   later; a reply past its time records nothing; nothing is rung at a key after `gone`;
    /// - a task the door took and nothing fetched is taken back a day on, neither sooner nor
    ///   later, and handed again;
    /// - at the end every task is taken, but at a key gone at the door, and none was released.
    #[test]
    fn every_schedule_keeps_the_courier_s_properties_at_a_door_in_its_second_draw(
        schedule in proptest::collection::vec(one(), 1..30),
    ) {
        kept_at_a_door(&schedule);
    }

    /// Every schedule of sends, passes by two replicas, races between them, moves of the clock,
    /// a door's answers and a runtime's fetches keeps the courier's four properties at a door,
    /// and what each reply and each line does: the third draw of eight schedules, of four.
    ///
    /// Scenario: a space whose role `agent` is matched by prefix, ana at `agent/ana`, the runtime
    /// registered at `agent/run` with a door that rings a bell, waits 30 seconds and has two hands
    /// at once; each of eight schedules of up to 30 moves, some a day long, then the door
    /// answering every bell `taken` and the runtime fetching it while the clock moves on an hour at
    /// a time, until it falls quiet (§8.2, §8.4).
    ///
    /// Expected behavior:
    /// - no hand is rung twice, and each bell rung is a hand the ledger holds;
    /// - no bell is rung at a key whose last has not ended, nor past two at once;
    /// - after each pass no hand is outstanding past its wait, and every key that may be handed
    ///   at then, with a task waiting, has a hand outstanding;
    /// - a key's attempts are a minute after its run-out, doubling to an hour, neither sooner nor
    ///   later; a reply past its time records nothing; nothing is rung at a key after `gone`;
    /// - a task the door took and nothing fetched is taken back a day on, neither sooner nor
    ///   later, and handed again;
    /// - at the end every task is taken, but at a key gone at the door, and none was released.
    #[test]
    fn every_schedule_keeps_the_courier_s_properties_at_a_door_in_its_third_draw(
        schedule in proptest::collection::vec(one(), 1..30),
    ) {
        kept_at_a_door(&schedule);
    }

    /// Every schedule of sends, passes by two replicas, races between them, moves of the clock,
    /// a door's answers and a runtime's fetches keeps the courier's four properties at a door,
    /// and what each reply and each line does: the fourth draw of eight schedules, of four.
    ///
    /// Scenario: a space whose role `agent` is matched by prefix, ana at `agent/ana`, the runtime
    /// registered at `agent/run` with a door that rings a bell, waits 30 seconds and has two hands
    /// at once; each of eight schedules of up to 30 moves, some a day long, then the door
    /// answering every bell `taken` and the runtime fetching it while the clock moves on an hour at
    /// a time, until it falls quiet (§8.2, §8.4).
    ///
    /// Expected behavior:
    /// - no hand is rung twice, and each bell rung is a hand the ledger holds;
    /// - no bell is rung at a key whose last has not ended, nor past two at once;
    /// - after each pass no hand is outstanding past its wait, and every key that may be handed
    ///   at then, with a task waiting, has a hand outstanding;
    /// - a key's attempts are a minute after its run-out, doubling to an hour, neither sooner nor
    ///   later; a reply past its time records nothing; nothing is rung at a key after `gone`;
    /// - a task the door took and nothing fetched is taken back a day on, neither sooner nor
    ///   later, and handed again;
    /// - at the end every task is taken, but at a key gone at the door, and none was released.
    #[test]
    fn every_schedule_keeps_the_courier_s_properties_at_a_door_in_its_fourth_draw(
        schedule in proptest::collection::vec(one(), 1..30),
    ) {
        kept_at_a_door(&schedule);
    }
}
