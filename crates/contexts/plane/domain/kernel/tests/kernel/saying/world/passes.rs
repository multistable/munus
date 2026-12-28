// SPDX-License-Identifier: Apache-2.0
//! The courier's pass over the world: decided by the kernel's `React` over the state at the
//! world's time, and folded by the kernel's own `ledger::reacted`; and the questions of each of
//! its rounds, for a test of its first half; what a door said, decided by its own decider and folded
//! by `ledger::replied`; and the entries under an id, which order its tasks.

use std::collections::BTreeMap;

use munus_kernel::ledger::{reacted, replied};
use munus_kernel::react::React;
use munus_kernel::shape::ask::{
    Answers, Asked, Decider, NotBuilt, Question, Reacted, Replied, decide,
};
use munus_kernel::shape::ledger::{Entry, Id};

use super::{ROUNDS, World};
use crate::talk::space;

/// The most rounds that what a door said is given.
const SAID: usize = 8;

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

    /// Takes what a door said through its decider `D` at the world's time, a reply to a hand or an
    /// `ok` to a wake, folds what it records, and returns that.
    pub fn replied<D>(&mut self, said: &D::Happened) -> Replied
    where
        D: Decider<Output = Replied>,
    {
        let done = self.heard::<D>(said).expect("what is built");
        self.state = replied(std::mem::take(&mut self.state), &done);
        done
    }

    /// Returns what the decider `D` decides of what a door said at the world's time, or where it
    /// stops as not built; nothing is folded.
    pub fn heard<D>(&self, said: &D::Happened) -> Result<Replied, NotBuilt>
    where
        D: Decider<Output = Replied>,
    {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..SAID {
            match decide::<D>(said, self.now, &known).expect("answers that fit") {
                Asked::Output(done) => return Ok(done),
                Asked::NotBuilt(what) => return Err(what),
                Asked::Missed(missed) => panic!("missed: {missed:?}"),
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                }
            }
        }
        panic!("nothing decided in {SAID} rounds")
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
