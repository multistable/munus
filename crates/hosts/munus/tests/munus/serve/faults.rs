// SPDX-License-Identifier: Apache-2.0
//! A door journey under faults, through the built program: `munus serve` in development on the
//! embedded store with its clock held, a runtime's registration of a prefix over many keys, and a
//! scripted door on `127.0.0.1` ([`door`]) that answers each bell as a seeded plan says ([`plan`]):
//! held past the wait, a 500, a body that is no reply, one past the cap, a slow `taken`, `taken`
//! with the runtime reporting at once or later, `refused`, `gone`; and that goes away, its port
//! refusing every call, and comes back at the same address. Senders cancel and deadlines come
//! mid-run. The journey moves the held clock to each time anything is due, and the second before
//! each key's next attempt, and meets each bell the door sees against what the specification says
//! the plane rings then ([`model`]), so that a bell early, late, doubled, out of order or after its
//! task's end fails where it comes. The one bell that may come after its time is of a hand made
//! while the door was away ([`met_late`]). The plane reads its clock as it starts to ring, and
//! nothing reads it again before it calls the door; it promises that a reply after a hand's time
//! counts for nothing, not that its bell comes before that time: a ring it started before the
//! journey moved the clock past the hand's time,
//! whose thread the system keeps from running for a few milliseconds, reaches the door once it is
//! back. The door refuses that bell as stale, as a door does. At checkpoints and at its end the
//! journey reads every task and the registration's seat back through the plane.

mod door;
mod model;
mod plan;
mod properties;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use client::Client;
use wire::{Item, MadeAs, Open, Read, Seen, Signal, Text, Thing};

use self::door::{Bell, Door, Event};
use self::model::{End, Hand, Model, State};
use self::plan::{HORIZON, Outcome, Plan, WAIT};
use super::held::moved;
use super::running::{RULE, Running, WITHIN, act, dev, registration};

/// The owner's rule of `review`: any principal eligible, no lease, matched by prefix, a key's.
const REVIEW: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["review",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// The time after which the retries are past the hour they double to, read at a checkpoint.
const CAPPED: u64 = 8_000;

/// The senders, each sending every third task, so that none sends past the burst's line (§6.7).
const SENDERS: [&str; 3] = ["ana", "bo", "cy"];

/// A journey under way.
struct Journey {
    /// The program.
    running: Running,
    /// The door.
    door: Door,
    /// What the plane is to do.
    model: Model,
    /// The time the clock held at the start, which the model's times count from.
    base: u64,
    /// Each task's id, in the plan's order.
    ids: Vec<String>,
    /// Each hand's id, by its task and attempt.
    hands: BTreeMap<(usize, u64), String>,
    /// Every bell the door saw, in order.
    seen: Vec<Bell>,
    /// The senders, as [`SENDERS`] names them.
    senders: Vec<Client>,
    /// The runtime.
    runtime: Client,
    /// How many acts each made.
    acts: usize,
}

/// The seat of the key `key`.
fn seat(key: usize) -> String {
    format!("review/cases/k{key}")
}

/// Whether the late bell `bell` is of a hand that `model` made while the door was away and whose
/// time has passed, by its task, attempt, time and address, and is no bell of `seen`, the journey
/// having begun at the store's second `base`: the one bell that may come after its time. The plane
/// read its clock before the journey moved it past that time, and the bell reached the door only
/// once it was back.
fn met_late(model: &Model, base: u64, seen: &[Bell], bell: &Bell) -> bool {
    let away = (model.made.iter()).any(|hand| {
        hand.outcome.is_none()
            && hand.counts_until < model.now
            && hand.task == bell.index
            && hand.attempt == bell.attempt
            && base + hand.counts_until == bell.counts_until
            && bell.address == seat(hand.key)
    });
    away && !seen.iter().any(|was| was.hand == bell.hand)
}

/// Runs the journey of the seed `seed` to its end, every bell met as expected, and returns it.
fn journey(seed: u64) -> Journey {
    let plan = Plan::new(seed);
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.client("owner").act(&dev(), &act(REVIEW)).unwrap();
    let senders: Vec<Client> = (SENDERS.iter())
        .map(|who| {
            let sender = running.client(who);
            sender.act(&dev(), &registration(who)).unwrap();
            sender
        })
        .collect();
    let runtime = running.client("runtime");
    let take =
        r#"{"id":"r1","act":"take","as":{"seat":"review/cases"},"declared":["review/cases"]}"#;
    let hold = runtime.act(&dev(), &act(take)).unwrap().opened[0]
        .fact
        .as_str()
        .to_owned();
    let (status, now) = moved(&running, 0);
    assert_eq!(status, 200);
    let base = now.unwrap();
    let reporter = Mutex::new(running.client("runtime"));
    let keys: Vec<usize> = plan.tasks.iter().map(|planned| planned.key).collect();
    let door = Door::open(plan.clone(), move |task, place| {
        let report = format!(
            r#"{{"id":"now-{task}","act":"report","as":{{"seat":"{}"}},"declared":["completion",["task","{task}"]]}}"#,
            seat(keys[place])
        );
        let client = reporter
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        client.act(&dev(), &act(&report)).unwrap();
    });
    let opening = format!(
        r#"{{"door":{{"registration":"{hold}","url":"{}","wait":"{WAIT}","at_once":"{}"}}}}"#,
        door.url(),
        plan::AT_ONCE
    );
    let signal: Signal = serde_json::from_str(&opening).unwrap();
    runtime.signal(&dev(), &signal).unwrap();
    let mut journey = Journey {
        running,
        door,
        model: Model::new(plan),
        base,
        ids: Vec::new(),
        hands: BTreeMap::new(),
        seen: Vec::new(),
        senders,
        runtime,
        acts: 0,
    };
    journey.run();
    journey
}

impl Journey {
    /// Sends every task, then moves the clock to each time anything is due, to the last.
    fn run(&mut self) {
        for task in 0..self.model.plan.tasks.len() {
            self.send(task);
        }
        self.settle();
        let mut capped = false;
        while let Some(at) = self.model.next() {
            self.step(at);
            if self.model.back == Some(at) || (!capped && at >= CAPPED) {
                capped |= at >= CAPPED;
                self.checkpoint();
            }
            if at >= HORIZON {
                break;
            }
        }
        let stray = self.door.next(Duration::from_millis(200));
        assert_eq!(
            stray, None,
            "seed {}: a bell after the end",
            self.model.plan.seed
        );
    }

    /// The sender of the plan's task `task`, and its name.
    fn sender(&self, task: usize) -> (&Client, &'static str) {
        let at = task % SENDERS.len();
        (&self.senders[at], SENDERS[at])
    }

    /// Sends the plan's task `task`.
    fn send(&mut self, task: usize) {
        let planned = &self.model.plan.tasks[task];
        let (sender, who) = self.sender(task);
        let send = format!(
            r#"{{"id":"s{task}","act":"send","as":{{"seat":"agent/{who}"}},"declared":["{}",["deadline","{}"]],"content":"work {task}"}}"#,
            seat(planned.key),
            self.base + planned.deadline
        );
        let receipt = sender.act(&dev(), &act(&send)).unwrap();
        let id = receipt.opened[0].fact.as_str().to_owned();
        self.door.known(&id, task);
        self.ids.push(id);
        self.model.send(task);
    }

    /// Moves the clock to `at`, and does what is due there.
    fn step(&mut self, at: u64) {
        self.door.moved(self.base + at);
        if at == self.model.plan.away.0 {
            self.door.away();
        }
        if self.model.may_come_back(at) {
            self.door.back();
            self.model.back = Some(at);
        }
        let (status, now) = moved(&self.running, self.base + at);
        assert_eq!((status, now), (200, Some(self.base + at)));
        let ran = self.model.advance(at);
        self.settle();
        let held: Vec<String> = (ran.iter())
            .filter(|hand| hand.outcome == Some(Outcome::Silent))
            .filter_map(|hand| self.hands.get(&(hand.task, hand.attempt)).cloned())
            .collect();
        for hand in &held {
            self.door.release(hand);
        }
        self.answered(&held);
        let reports: Vec<usize> = (self.model.reports.iter())
            .filter(|(when, _)| *when == at)
            .map(|(_, task)| *task)
            .collect();
        for task in reports {
            if self.model.tasks[task].state == State::Taken {
                self.acts += 1;
                let report = format!(
                    r#"{{"id":"later-{}","act":"report","as":{{"seat":"{}"}},"declared":["completion",["task","{}"]]}}"#,
                    self.acts,
                    seat(self.model.plan.tasks[task].key),
                    self.ids[task]
                );
                self.runtime.act(&dev(), &act(&report)).unwrap();
                self.model.report(task);
                self.settle();
            }
        }
        if self.model.plan.cancels.contains(&at)
            && let Some(task) = self.model.to_cancel()
        {
            self.acts += 1;
            let (sender, who) = self.sender(task);
            let cancel = format!(
                r#"{{"id":"c{}","act":"cancel","as":{{"seat":"agent/{who}"}},"declared":[["task","{}"]]}}"#,
                self.acts, self.ids[task]
            );
            sender.act(&dev(), &act(&cancel)).unwrap();
            self.model.cancel(task);
            self.settle();
        }
    }

    /// Meets every bell the model expects the door to see, and none other, each answered, and
    /// waits until the plane has taken each reply it counts.
    fn settle(&mut self) {
        let mut expected = std::mem::take(&mut self.model.expected);
        let mut answering: Vec<String> = Vec::new();
        let mut counted: Vec<usize> = Vec::new();
        while !expected.is_empty() || !answering.is_empty() {
            let Some(event) = self.door.next(WITHIN) else {
                panic!(
                    "seed {} at {}: the bells {expected:?} did not come, or their answers {answering:?}",
                    self.model.plan.seed, self.model.now
                );
            };
            match event {
                Event::Rung(bell) => {
                    let met = self.met(&expected, &bell);
                    let Some(at) = met else {
                        panic!(
                            "seed {} at {}: a bell not expected, {bell:?}, where {expected:?} were",
                            self.model.plan.seed, self.model.now
                        );
                    };
                    let hand = expected.remove(at);
                    self.hands
                        .insert((hand.task, hand.attempt), bell.hand.clone());
                    if bell.outcome != Outcome::Silent {
                        answering.push(bell.hand.clone());
                    }
                    if bell.outcome.counts() {
                        counted.push(hand.task);
                    }
                    self.seen.push(bell);
                }
                Event::Late(bell) => self.late(bell),
                Event::Answered(hand) => answering.retain(|was| *was != hand),
            }
        }
        for task in counted {
            self.taken_up(task);
        }
    }

    /// Meets the late bell `bell`, which must be the one bell that may come after its time
    /// ([`met_late`]).
    fn late(&mut self, bell: Bell) {
        assert!(
            met_late(&self.model, self.base, &self.seen, &bell),
            "seed {} at {}: a late bell of no hand made while the door was away, or one rung twice, {bell:?}",
            self.model.plan.seed,
            self.model.now
        );
        self.seen.push(bell);
    }

    /// The place among `expected` of the hand `bell` rings, where it is one of them.
    fn met(&self, expected: &[Hand], bell: &Bell) -> Option<usize> {
        expected.iter().position(|hand| {
            hand.task == bell.index
                && hand.attempt == bell.attempt
                && self.base + hand.counts_until == bell.counts_until
                && hand.outcome == Some(bell.outcome)
                && bell.address == seat(hand.key)
        })
    }

    /// Waits until each held call of `hands` was answered.
    fn answered(&mut self, hands: &[String]) {
        let mut answering = hands.to_vec();
        while !answering.is_empty() {
            match self.door.next(WITHIN) {
                Some(Event::Answered(hand)) => answering.retain(|was| *was != hand),
                Some(Event::Late(bell)) => self.late(bell),
                other => panic!(
                    "seed {} at {}: {other:?} while the held calls {answering:?} were answered",
                    self.model.plan.seed, self.model.now
                ),
            }
        }
    }

    /// Waits until the plane reads `task` as the model has it.
    fn taken_up(&self, task: usize) {
        let wanted = view(self.model.tasks[task].state);
        let (_tell, pace) = std::sync::mpsc::channel::<()>();
        for _ in 0..1_500 {
            if self.read(task) == wanted {
                return;
            }
            let _paced = pace.recv_timeout(Duration::from_millis(2));
        }
        panic!(
            "seed {} at {}: task {task} reads {}, where {wanted} was due",
            self.model.plan.seed,
            self.model.now,
            self.read(task)
        );
    }

    /// The task `task`, as its sender reads it.
    fn read(&self, task: usize) -> String {
        let (sender, who) = self.sender(task);
        let read = Read::new(
            MadeAs::Seat(Text::new(&format!("agent/{who}")).unwrap()),
            Thing::Task(Text::new(&self.ids[task]).unwrap()),
        );
        let seen = serde_json::to_value(sender.read(&dev(), &read).unwrap()).unwrap();
        let word = |key: &str| seen["task"][key].as_str().unwrap_or("-").to_owned();
        format!("{} {} {}", word("position"), word("ending"), word("detail"))
    }

    /// How often the registration's seat was told its door is unreached.
    fn told(&self) -> usize {
        let read = Read::new(
            MadeAs::Seat(Text::new("review/cases").unwrap()),
            Thing::Head(Text::new("review/cases").unwrap()),
        );
        let seen = self.runtime.read(&dev(), &read).unwrap();
        let Seen::Head(head) = seen else {
            panic!("the head read as {seen:?}");
        };
        (head.items.iter())
            .filter(|item| item.word == Open::Known(Item::Unreached))
            .count()
    }

    /// Reads every task sent, and the registration's seat, as the model has them.
    fn checkpoint(&self) {
        for task in 0..self.ids.len() {
            assert_eq!(
                self.read(task),
                view(self.model.tasks[task].state),
                "seed {} at {}: task {task}",
                self.model.plan.seed,
                self.model.now
            );
        }
        assert_eq!(
            self.told(),
            self.model.told,
            "seed {} at {}: unreached",
            self.model.plan.seed,
            self.model.now
        );
    }
}

/// What a read of a task in `state` shows: its position, ending and detail.
fn view(state: State) -> String {
    match state {
        State::Unsent => "- - -",
        State::Waiting => "waiting - -",
        State::Taken => "taken - -",
        State::Ended(End::Completed, _) => "closed completed report",
        State::Ended(End::Declined, _) => "closed refused declined",
        State::Ended(End::Gone, _) => "closed refused gone",
        State::Ended(End::Canceled, _) => "closed canceled -",
        State::Ended(End::Expired, _) => "closed expired -",
    }
    .to_owned()
}

/// A door journey under faults of the seed 1 holds throughout and at its end.
///
/// Scenario: the built program in memory with its clock held, the owner's `agent` and `review`,
/// whose seats match by prefix and whose holds have no lease; ana, bo and cy registered; the
/// runtime's registration of `review/cases`, its door on `127.0.0.1`, a wait of 30 seconds and two
/// hands at once. They send eighteen tasks in turn, three to each of six keys under it, each with
/// a deadline; the door answers each bell as the plan of the seed 1 says, the first task at the
/// first key unanswered thirteen times; the door goes away and comes back; a sender cancels twice;
/// the clock is moved to each time anything is due, and the second before each key's next
/// attempt, to eleven hours on (§8.2, steps 4, 8 and 10; §8.4, rules 1 to 4, 8 and 9).
///
/// Expected behavior:
/// - each bell the door sees is the one the specification says the plane rings then, and no
///   other; every call to the plane is answered, none with a 500;
/// - at the door's return, past the hour the retries double to, and at the end, every task reads
///   as expected, and the registration's seat has been told `unreached` once each time the door
///   went unreached from present;
/// - every task ends once, as planned, none rung after its end; each key's tasks are rung in the
///   order sent; each key is tried again a minute after a run-out, doubling to an hour; no hand
///   is rung twice; nothing is left outstanding.
#[test]
fn a_door_journey_under_the_faults_of_seed_one_holds_throughout() {
    let journey = journey(1);

    assert_eq!(properties::broken(&journey), Vec::<String>::new());
}

/// The same under the faults of the seed 2.
///
/// Scenario: as above, the door answering as the plan of the seed 2 says.
///
/// Expected behavior:
/// - as above.
#[test]
fn a_door_journey_under_the_faults_of_seed_two_holds_throughout() {
    let journey = journey(2);

    assert_eq!(properties::broken(&journey), Vec::<String>::new());
}

/// The same under the faults of the seed 3.
///
/// Scenario: as above, the door answering as the plan of the seed 3 says.
///
/// Expected behavior:
/// - as above.
#[test]
fn a_door_journey_under_the_faults_of_seed_three_holds_throughout() {
    let journey = journey(3);

    assert_eq!(properties::broken(&journey), Vec::<String>::new());
}

/// A late bell is met only as the bell of a hand made while the door was away whose time has
/// passed, and only once.
///
/// Scenario: the model of the seed 3 at 1083, the journey having begun at the store's second
/// 1000; it made the hand of task 0, key 0, attempt 5, at 1020 while the door was away, its time
/// 1050; the hand of task 1, key 1, attempt 2, at 1053 while the door was away, its time 1083, the
/// model's own, which has not passed; and the hand of task 3, key 3, attempt 1, at 500 while the
/// door was there, its time 530. Bells as the door tells a late one: the first away hand's; the
/// present hand's; the first away hand's with another attempt, another time, another address,
/// and another task; the bell of the hand whose time has not passed; and the first away hand's
/// once already seen.
///
/// Expected behavior:
/// - the first away hand's bell is met;
/// - none of the others is.
#[test]
fn a_late_bell_is_met_only_as_one_of_a_hand_made_while_the_door_was_away_and_only_once() {
    let base = 1_000;
    let mut model = Model::new(Plan::new(3));
    let hand = |task, key, attempt, at, outcome| Hand {
        task,
        key,
        attempt,
        at,
        counts_until: at + WAIT,
        outcome,
    };
    let (away, due, present) = (
        hand(0, 0, 5, 1_020, None),
        hand(1, 1, 2, 1_053, None),
        hand(3, 3, 1, 500, Some(Outcome::Silent)),
    );
    model.now = 1_083;
    model.made = vec![present, away, due];
    let bell = |hand: Hand| Bell {
        hand: format!("hand:{}:{}", hand.task, hand.attempt),
        task: format!("task-{}", hand.task),
        index: hand.task,
        address: seat(hand.key),
        attempt: hand.attempt,
        counts_until: base + hand.counts_until,
        outcome: Outcome::Stale,
    };
    let others = [
        bell(present),
        Bell {
            attempt: 6,
            ..bell(away)
        },
        Bell {
            counts_until: base + 1_080,
            ..bell(away)
        },
        Bell {
            address: seat(1),
            ..bell(away)
        },
        Bell {
            hand: "hand:2:5".to_owned(),
            task: "task-2".to_owned(),
            index: 2,
            ..bell(away)
        },
        bell(due),
    ];

    let first = met_late(&model, base, &[], &bell(away));
    let met: Vec<bool> = (others.iter())
        .map(|other| met_late(&model, base, &[], other))
        .collect();
    let again = met_late(&model, base, &[bell(away)], &bell(away));

    assert!(first);
    assert_eq!(met, [false; 6]);
    assert!(!again);
}
