// SPDX-License-Identifier: Apache-2.0
//! The courier's pass over the world: decided by the kernel's `React` over the state at the
//! world's time, and folded by the kernel's own `ledger::reacted`; and the questions of each of
//! its rounds, for a test of its first half; and the entries under an id, which order its tasks.

use std::collections::BTreeMap;

use munus_kernel::ledger::reacted;
use munus_kernel::react::React;
use munus_kernel::shape::ask::{Answers, Asked, NotBuilt, Question, Reacted, decide};
use munus_kernel::shape::ledger::{Entry, Id};

use super::{ROUNDS, World};
use crate::talk::space;

impl World {
    /// The entries recorded under `id`, of whichever author, in the order of the ledger.
    pub fn under(&self, id: &Id) -> Vec<Entry> {
        (self.state.entries.iter())
            .filter(|entry| entry.id == *id)
            .cloned()
            .collect()
    }

    /// Makes one pass of the courier at the world's time, and folds what it records; a reaction
    /// not built folds nothing.
    pub fn react(&mut self) -> Result<Reacted, NotBuilt> {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..ROUNDS {
            match decide::<React>(&space(), self.now, &known).expect("answers that fit") {
                Asked::Output(done) => {
                    self.state = reacted(std::mem::take(&mut self.state), &done);
                    return Ok(done);
                }
                Asked::NotBuilt(what) => return Err(what),
                Asked::Missed(missed) => return Err(missed.stop),
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                }
            }
        }
        panic!("no pass in {ROUNDS} rounds")
    }

    /// Returns the questions of each round of one pass of the courier at the world's time, until
    /// it decides; nothing is folded.
    pub fn passes(&self) -> Vec<Vec<Question>> {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        let mut rounds = Vec::new();
        for _ in 0..ROUNDS {
            match decide::<React>(&space(), self.now, &known).expect("answers that fit") {
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                    rounds.push(questions);
                }
                Asked::Output(_) | Asked::NotBuilt(_) | Asked::Missed(_) => return rounds,
            }
        }
        panic!("no pass in {ROUNDS} rounds")
    }
}
