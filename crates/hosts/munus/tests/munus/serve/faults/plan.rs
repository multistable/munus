// SPDX-License-Identifier: Apache-2.0
//! The plan of a door journey under faults, made from a seed, so that a failure replays: the tasks
//! sent, in order, each with its key and its deadline, and what the door does at each bell for it
//! that it sees; when the sender cancels; and when the door goes away and comes back. Every fault
//! a door can give is planned at least once, whatever the seed.

/// How many keys under the registration's seat the tasks are sent to.
pub const KEYS: usize = 6;

/// How many tasks are sent to each key, one round of keys after another.
pub const PER_KEY: usize = 3;

/// The seconds a hand waits for a reply, as the door states it.
pub const WAIT: u64 = 30;

/// How many hands the door has outstanding at once.
pub const AT_ONCE: usize = 2;

/// The seconds from the start by which every task has ended, the journey's last time.
pub const HORIZON: u64 = 40_000;

/// How many bells the door leaves unanswered for the first task at the first key, past the
/// hour the retries double to and past the line of releases, before it takes it.
pub const DEAD: usize = 13;

/// What the door does at a bell it sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It holds the call, and answers `taken` only once the hand has run out: past the wait.
    Silent,
    /// It answers with the status 500.
    Status,
    /// It answers with the status 200 and a body that is no reply.
    Garbled,
    /// It answers with the status 200 and a body past the cap.
    Oversized,
    /// It answers `taken`, slowly but in time, and the runtime reports later.
    Slow,
    /// It answers `taken`, and the runtime reports as it says.
    Taken(Report),
    /// It answers `refused`.
    Refused,
    /// It answers `gone`.
    Gone,
    /// It answers with the status 409, as a door refuses a bell whose time has passed: the plan
    /// never gives it, and the door gives it to a late bell alone.
    Stale,
}

impl Outcome {
    /// Whether the plane counts what the door does as its reply.
    pub const fn counts(self) -> bool {
        match self {
            Self::Slow | Self::Taken(_) | Self::Refused | Self::Gone => true,
            Self::Silent | Self::Status | Self::Garbled | Self::Oversized | Self::Stale => false,
        }
    }
}

/// When the runtime reports a task its door took complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    /// At once, before the door answers `taken`, so that the report lands the take.
    AtOnce,
    /// These seconds after.
    After(u64),
}

/// The faults a door gives that the plane does not count as a reply.
const FAULTS: [Outcome; 4] = [
    Outcome::Silent,
    Outcome::Status,
    Outcome::Garbled,
    Outcome::Oversized,
];

/// The ends a door gives, but `gone`.
const ENDS: [Outcome; 4] = [
    Outcome::Taken(Report::AtOnce),
    Outcome::Taken(Report::After(45)),
    Outcome::Slow,
    Outcome::Refused,
];

/// A task of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    /// The key it is sent to.
    pub key: usize,
    /// Its deadline, in seconds from the start.
    pub deadline: u64,
    /// What the door does at each bell for it that it sees, in order.
    pub bells: Vec<Outcome>,
    /// What the door does at every bell for it past those.
    pub then: Outcome,
}

impl Planned {
    /// What the door does at the bell for it it sees after `seen` others.
    pub fn at(&self, seen: usize) -> Outcome {
        self.bells.get(seen).copied().unwrap_or(self.then)
    }
}

/// A door journey's plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The seed it is made from.
    pub seed: u64,
    /// The tasks, in the order sent.
    pub tasks: Vec<Planned>,
    /// When the sender cancels a task, in seconds from the start: the youngest one that waits
    /// with no hand outstanding then.
    pub cancels: Vec<u64>,
    /// When the door goes away, and the earliest it comes back, in seconds from the start: it comes
    /// back once every hand made while it was away has run out.
    pub away: (u64, u64),
}

/// A generator of numbers from a seed (`SplitMix64`).
struct Mixer(u64);

impl Mixer {
    /// The next number.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number below `bound`.
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }

    /// An index below `bound`.
    fn index(&mut self, bound: usize) -> usize {
        usize::try_from(self.below(u64::try_from(bound).unwrap_or(u64::MAX))).unwrap_or(0)
    }

    /// `items`, shuffled.
    fn shuffled<T: Copy>(&mut self, items: &[T]) -> Vec<T> {
        let mut out = items.to_vec();
        for at in (1..out.len()).rev() {
            out.swap(at, self.index(at + 1));
        }
        out
    }
}

impl Plan {
    /// The plan of the seed `seed`: the first task at the first key unanswered [`DEAD`] times,
    /// then taken; the first task at another key given `gone`, the tasks behind it expiring;
    /// two of the third round expiring unanswered; each fault given once by the first tasks at
    /// the other keys, and each end once by the second round; and faults and ends of the seed's
    /// choosing for the rest.
    pub fn new(seed: u64) -> Self {
        let mut mixer = Mixer(seed);
        let gone = 1 + mixer.index(KEYS - 1);
        let faults = mixer.shuffled(&FAULTS);
        let ends = mixer.shuffled(&ENDS);
        let mut others: Vec<usize> = (2 * KEYS..KEYS * PER_KEY)
            .filter(|task| task % KEYS != gone && task % KEYS != 0)
            .collect();
        let first = others.remove(mixer.index(others.len()));
        let expiring = [first, others[mixer.index(others.len())]];
        let mut tasks = Vec::new();
        let (mut fault, mut end) = (0, 0);
        for task in 0..KEYS * PER_KEY {
            let key = task % KEYS;
            let mut planned = Planned {
                key,
                deadline: HORIZON - 1_000,
                bells: Vec::new(),
                then: Outcome::Status,
            };
            if task == 0 {
                planned.bells = vec![Outcome::Silent; DEAD];
                planned.then = Outcome::Taken(Report::AtOnce);
            } else if task == gone {
                planned.bells = (0..mixer.below(2))
                    .map(|_| FAULTS[mixer.index(4)])
                    .collect();
                planned.then = Outcome::Gone;
            } else if key == gone || expiring.contains(&task) {
                planned.deadline = 300 + mixer.below(3_000);
                planned.then = FAULTS[mixer.index(4)];
            } else if task < KEYS && fault < faults.len() {
                planned.bells = vec![faults[fault]];
                planned.then = ENDS[mixer.index(4)];
                fault += 1;
            } else if task < 2 * KEYS && end < ends.len() {
                planned.then = ends[end];
                end += 1;
            } else {
                planned.bells = (0..mixer.below(3))
                    .map(|_| FAULTS[mixer.index(4)])
                    .collect();
                planned.then = ENDS[mixer.index(4)];
            }
            tasks.push(planned);
        }
        let away_at = 500 + mixer.below(200);
        Self {
            seed,
            tasks,
            cancels: vec![100 + mixer.below(200), 3_000 + mixer.below(2_000)],
            away: (away_at, away_at + 400 + mixer.below(400)),
        }
    }
}
