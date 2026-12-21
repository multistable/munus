// SPDX-License-Identifier: Apache-2.0
//! What the plane does at a door, as the specification says it, kept beside the journey so that
//! each bell the door sees is the one expected: at each time, the deadlines that come close their
//! tasks (§8.2, step 4); the hands whose wait ran out end `unknown`, the door going `unreached`
//! (step 8; §8.4, rules 2 and 8); and the door hands, oldest first by when each task was sent, the
//! first task waiting at each key whose next attempt is due and which no hand holds, as many as it
//! has hands at once (step 10; rules 1 and 4), a key's next attempt coming a minute after the
//! run-out, doubling to an hour (rule 9). A reply the plane counts ends its hand at once, and the
//! door hands on; `gone` stops its key. Times are seconds from the journey's start.

use super::plan::{AT_ONCE, KEYS, Outcome, Plan, Report, WAIT};

/// How a task ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Its runtime reported it complete.
    Completed,
    /// The door refused it.
    Declined,
    /// The door said its key is gone.
    Gone,
    /// Its sender canceled it.
    Canceled,
    /// Its deadline came.
    Expired,
}

/// Where a task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Not sent yet.
    Unsent,
    /// Waiting at its key.
    Waiting,
    /// Taken by its runtime, not yet reported.
    Taken,
    /// Ended, and when.
    Ended(End, u64),
}

/// A task as the model keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    /// Where it stands.
    pub state: State,
    /// Whether a hand for it is outstanding.
    pub handed: bool,
    /// How many bells for it the door has seen.
    pub seen: usize,
}

/// A hand the door made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand {
    /// The task's place in the plan.
    pub task: usize,
    /// Its key.
    pub key: usize,
    /// The attempt at the key.
    pub attempt: u64,
    /// When it was made and rung.
    pub at: u64,
    /// The time by which a reply counts.
    pub counts_until: u64,
    /// What the door did, where it saw the bell; none while it was away.
    pub outcome: Option<Outcome>,
}

/// The last hand ended at a key: its attempt, when, and whether a reply the plane counted ended it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Last {
    /// The attempt.
    attempt: u64,
    /// When it ended.
    ended: u64,
    /// Whether a counted reply ended it.
    counted: bool,
}

/// The model.
#[derive(Clone, Debug)]
pub struct Model {
    /// The plan.
    pub plan: Plan,
    /// The time.
    pub now: u64,
    /// Each task, in the plan's order.
    pub tasks: Vec<Task>,
    /// The last hand ended at each key, and whether the key is gone.
    keys: Vec<(Option<Last>, bool)>,
    /// The hands outstanding, in the order made.
    pub hands: Vec<Hand>,
    /// Every hand made, in order.
    pub made: Vec<Hand>,
    /// Whether the door is unreached.
    pub unreached: bool,
    /// How often the door went unreached, each told to its registration's seat.
    pub told: usize,
    /// The bells the door is to see that the journey has not yet met.
    pub expected: Vec<Hand>,
    /// The reports the runtime makes later: when, and the task.
    pub reports: Vec<(u64, usize)>,
    /// When the door came back, once it has.
    pub back: Option<u64>,
}

/// The seconds after a run-out at which a key whose hand `attempt` ran out is tried again: a
/// minute, doubling at each attempt, to an hour (§8.4, rule 9).
pub fn backoff(attempt: u64) -> u64 {
    let doubled = 1_u64
        .checked_shl(u32::try_from(attempt.saturating_sub(1)).unwrap_or(u32::MAX))
        .unwrap_or(u64::MAX);
    60_u64.saturating_mul(doubled).min(3_600)
}

impl Model {
    /// The model of `plan`, at its start, nothing sent.
    pub fn new(plan: Plan) -> Self {
        let tasks = vec![
            Task {
                state: State::Unsent,
                handed: false,
                seen: 0,
            };
            plan.tasks.len()
        ];
        Self {
            plan,
            now: 0,
            tasks,
            keys: vec![(None, false); KEYS],
            hands: Vec::new(),
            made: Vec::new(),
            unreached: false,
            told: 0,
            expected: Vec::new(),
            reports: Vec::new(),
            back: None,
        }
    }

    /// Whether the door listens now: before it went away, and once it came back.
    fn present(&self) -> bool {
        self.now < self.plan.away.0 || self.back.is_some_and(|back| self.now >= back)
    }

    /// Whether the door may come back before the time `at`: it is away, `at` is not before the
    /// plan says, and every hand made while it was away ran out by now, so that a bell of one that
    /// the plane started to ring before the clock passed its time, and that reaches the door only
    /// once it is back, comes late, and is met as one ([`super::met_late`]).
    pub fn may_come_back(&self, at: u64) -> bool {
        self.back.is_none()
            && at >= self.plan.away.1
            && (self.made.iter())
                .all(|hand| hand.outcome.is_some() || hand.counts_until <= self.now)
    }

    /// The task first at `key`: the first sent that waits there with no hand outstanding.
    fn first(&self, key: usize) -> Option<usize> {
        (0..self.tasks.len()).find(|&task| {
            self.plan.tasks[task].key == key
                && self.tasks[task].state == State::Waiting
                && !self.tasks[task].handed
        })
    }

    /// The attempt the door's next hand at `key` makes, where it may make one now.
    fn attempt(&self, key: usize) -> Option<u64> {
        let (last, gone) = self.keys[key];
        if gone || self.hands.iter().any(|hand| hand.key == key) {
            return None;
        }
        match last {
            None => Some(1),
            Some(last) if last.counted => Some(1),
            Some(last) => {
                (self.now >= last.ended + backoff(last.attempt)).then_some(last.attempt + 1)
            }
        }
    }

    /// Sends the plan's task `task`.
    pub fn send(&mut self, task: usize) {
        self.tasks[task].state = State::Waiting;
        self.hand_on();
    }

    /// The door hands what it may, oldest first, each reply it counts taken at once.
    fn hand_on(&mut self) {
        while self.hands.len() < AT_ONCE {
            let next = (0..KEYS)
                .filter_map(|key| Some((self.first(key)?, key, self.attempt(key)?)))
                .min();
            let Some((task, key, attempt)) = next else {
                return;
            };
            let outcome = self.present().then(|| {
                let at = self.plan.tasks[task].at(self.tasks[task].seen);
                self.tasks[task].seen += 1;
                at
            });
            let hand = Hand {
                task,
                key,
                attempt,
                at: self.now,
                counts_until: self.now + WAIT,
                outcome,
            };
            self.tasks[task].handed = true;
            self.hands.push(hand);
            self.made.push(hand);
            if let Some(outcome) = outcome {
                self.expected.push(hand);
                if outcome.counts() {
                    self.replied(hand, outcome);
                }
            }
        }
    }

    /// The door's reply `outcome` to `hand`, which the plane counts.
    fn replied(&mut self, hand: Hand, outcome: Outcome) {
        self.hands.retain(|outstanding| *outstanding != hand);
        self.tasks[hand.task].handed = false;
        self.keys[hand.key].0 = Some(Last {
            attempt: hand.attempt,
            ended: self.now,
            counted: true,
        });
        if outcome != Outcome::Taken(Report::AtOnce) {
            self.unreached = false;
        }
        let now = self.now;
        let state = &mut self.tasks[hand.task].state;
        match outcome {
            Outcome::Taken(Report::AtOnce) => *state = State::Ended(End::Completed, now),
            Outcome::Taken(Report::After(after)) => {
                *state = State::Taken;
                self.reports.push((now + after, hand.task));
            }
            Outcome::Slow => {
                *state = State::Taken;
                self.reports.push((now + WAIT, hand.task));
            }
            Outcome::Refused => *state = State::Ended(End::Declined, now),
            Outcome::Gone => {
                *state = State::Ended(End::Gone, now);
                self.keys[hand.key].1 = true;
            }
            Outcome::Silent
            | Outcome::Status
            | Outcome::Garbled
            | Outcome::Oversized
            | Outcome::Stale => {}
        }
    }

    /// Moves to `now`: the deadlines that came close their tasks, the hands whose wait ran out end
    /// `unknown`, and the door hands on. Returns the hands that ran out.
    pub fn advance(&mut self, now: u64) -> Vec<Hand> {
        self.now = now;
        for (task, planned) in self.tasks.iter_mut().zip(&self.plan.tasks) {
            if matches!(task.state, State::Waiting | State::Taken) && planned.deadline <= now {
                task.state = State::Ended(End::Expired, now);
            }
        }
        let ran: Vec<Hand> = (self.hands.iter())
            .filter(|hand| hand.counts_until <= now)
            .copied()
            .collect();
        for hand in &ran {
            self.hands.retain(|outstanding| outstanding != hand);
            self.tasks[hand.task].handed = false;
            self.keys[hand.key].0 = Some(Last {
                attempt: hand.attempt,
                ended: hand.counts_until,
                counted: false,
            });
            if !self.unreached {
                self.unreached = true;
                self.told += 1;
            }
        }
        self.hand_on();
        ran
    }

    /// The runtime reports `task` complete.
    pub fn report(&mut self, task: usize) {
        if self.tasks[task].state == State::Taken {
            self.tasks[task].state = State::Ended(End::Completed, self.now);
        }
        self.hand_on();
    }

    /// The task a sender's cancel now names: the youngest that waits with no hand outstanding.
    pub fn to_cancel(&self) -> Option<usize> {
        (0..self.tasks.len())
            .rev()
            .find(|&task| self.tasks[task].state == State::Waiting && !self.tasks[task].handed)
    }

    /// The sender cancels `task`.
    pub fn cancel(&mut self, task: usize) {
        self.tasks[task].state = State::Ended(End::Canceled, self.now);
        self.hand_on();
    }

    /// The next time anything is due: a hand's wait running out, a key's next attempt and the
    /// second before it, a deadline, a report, a cancel, the door going away or coming back, or
    /// the journey's last time.
    pub fn next(&self) -> Option<u64> {
        let mut times: Vec<u64> = self.hands.iter().map(|hand| hand.counts_until).collect();
        for key in 0..KEYS {
            if let ((Some(last), false), Some(_)) = (self.keys[key], self.first(key))
                && !last.counted
            {
                let due = last.ended + backoff(last.attempt);
                times.extend([due - 1, due]);
            }
        }
        for (task, planned) in self.tasks.iter().zip(&self.plan.tasks) {
            if matches!(task.state, State::Waiting | State::Taken) {
                times.push(planned.deadline);
            }
        }
        times.extend(self.reports.iter().map(|(at, _)| *at));
        times.extend(&self.plan.cancels);
        times.extend([self.plan.away.0, self.plan.away.1, super::plan::HORIZON]);
        times.into_iter().filter(|at| *at > self.now).min()
    }
}
