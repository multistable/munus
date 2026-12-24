// SPDX-License-Identifier: Apache-2.0
//! The walk of the reference model and the kernel: walks recorded from the model with fresh
//! seeds, replayed against the kernel's driver with every standing read and, after every step,
//! the fold of the verdicts and the ledger's laws; faults planted in the kernel's state and in
//! its answers, each found at its step; what reads the kernel's state holds; the walk with a
//! model that answers from a script; a read whose name only another read binds; the model as a
//! child process; a run of walks, its command line, its exit, its judge and what it says; and the
//! round trips of a seat's words.

mod bound;
mod child;
mod laws;
mod live;
mod plants;
mod recorded;
mod run;
mod said;
mod state;
mod words;

use kernel::admit::Admit;
use replay::driver::{Built, Driver, Fault, Observation};
use replay::form::{self, Query, Vector};
use replay::kernel::{self as driver, Kernel, KernelDriver, Seeing};
use replay::replay::Replayed;
use replay::walk::checked::{Checked, Laws, judged};
use serde_json::{Map, Value};

/// The walks recorded from the model, each by its seed, with its text: 60 steps each, under no
/// guard but repeats.
pub const WALKS: [(u64, &str); 9] = [
    (2, include_str!("vectors/walk-2.jsonl")),
    (10, include_str!("vectors/walk-10.jsonl")),
    (15, include_str!("vectors/walk-15.jsonl")),
    (19, include_str!("vectors/walk-19.jsonl")),
    (33, include_str!("vectors/walk-33.jsonl")),
    (34, include_str!("vectors/walk-34.jsonl")),
    (90, include_str!("vectors/walk-90.jsonl")),
    (766, include_str!("vectors/walk-766.jsonl")),
    (801, include_str!("vectors/walk-801.jsonl")),
];

/// The recorded walk of `seed`, read.
pub fn recorded(seed: u64) -> Vector {
    let text = WALKS
        .iter()
        .find(|(walked, _)| *walked == seed)
        .map_or("", |(_, text)| *text);
    form::read(text).unwrap_or_else(|refused| panic!("walk {seed}: {refused:?}"))
}

/// Replays `vector` through `inner`, its state read after every step against the fold and `laws`.
pub fn judge<D: Driver<State = Kernel>>(inner: D, laws: Laws, vector: &Vector) -> Replayed {
    judged(&mut Checked::<D, Admit>::new(inner, laws, 1), vector)
}

/// A change made to a space by a test.
pub type Change = fn(&mut Kernel);

/// The kernel's driver with a fault planted at one step: in the answers its decider is given at
/// that step, which come from the space as `answers` changes it, or in the state the step
/// leaves, as `state` changes it.
#[derive(Clone, Copy, Debug)]
pub struct Planted {
    /// The step, from 1.
    pub at: u64,
    /// What the answers at that step are read from.
    pub answers: Option<Change>,
    /// What the state that step leaves becomes.
    pub state: Option<Change>,
    /// The steps taken.
    pub taken: u64,
}

impl Planted {
    /// The driver with the state the step `at` leaves changed by `change`.
    pub const fn state(at: u64, change: Change) -> Self {
        Self {
            at,
            answers: None,
            state: Some(change),
            taken: 0,
        }
    }

    /// The driver with the answers at the step `at` read from the space as `change` leaves it.
    pub const fn answers(at: u64, change: Change) -> Self {
        Self {
            at,
            answers: Some(change),
            state: None,
            taken: 0,
        }
    }
}

impl Driver for Planted {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        self.taken = 0;
        driver::new(settings)
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let here = self.taken.saturating_add(1) == self.at;
        let asked = match (here, self.answers) {
            (true, Some(change)) => {
                let mut seen = space.clone();
                change(&mut seen);
                seen
            }
            (true | false, _) => space.clone(),
        };
        let taken = KernelDriver.step(asked, input)?;
        let Built::Answered((mut after, observed)) = taken else {
            return Ok(taken);
        };
        self.taken = self.taken.saturating_add(1);
        if here && self.answers.is_some() {
            for (id, fact) in &space.state.facts {
                after
                    .state
                    .facts
                    .entry(id.clone())
                    .or_insert_with(|| fact.clone());
            }
        }
        if let (true, Some(change)) = (here, self.state) {
            change(&mut after);
        }
        Ok(Built::Answered((after, observed)))
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        driver::read(&Seeing::<kernel::project::Project>::new(space), query)
    }
}

/// The kernel's own driver, for the walks that plant nothing.
pub const fn kernel_driver() -> KernelDriver {
    KernelDriver
}
