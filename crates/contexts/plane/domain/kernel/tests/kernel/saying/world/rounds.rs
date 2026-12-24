// SPDX-License-Identifier: Apache-2.0
//! What admission asks of the world, round by round, for an act it does not fold, and what a read
//! asks: what a test of a decider's first half holds.

use std::collections::BTreeMap;

use munus_kernel::acts::{Made, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::shape::ask::{Answers, Asked, NotBuilt, Question, decide};
use munus_kernel::shape::ledger::{Digest, Id};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::Seat;

use super::{ROUNDS, World};
use crate::talk::space;

impl World {
    /// Returns the questions of each round admission asks of `who`'s act as `seat`, stating
    /// `stated`, under the next id, until it decides; the act is not folded.
    pub fn rounds(&self, who: &str, seat: Option<Seat>, stated: Stated) -> Vec<Vec<Question>> {
        let next = self.acts + 1;
        let made = Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            under: None,
            id: Id(format!("act-{next}")),
            digest: Digest(format!("act-{next}'s")),
            stated,
        };
        self.rounds_of(&made)
    }

    /// Returns the questions of each round `made` is decided in at the world's time; nothing is
    /// folded.
    pub fn rounds_of(&self, made: &Made) -> Vec<Vec<Question>> {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        let mut rounds = Vec::new();
        for _ in 0..ROUNDS {
            match decide::<Admit>(made, self.now, &known).expect("answers that fit") {
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                    rounds.push(questions);
                }
                Asked::Output(_) | Asked::NotBuilt(_) | Asked::Missed(_) => return rounds,
            }
        }
        panic!("no verdict in {ROUNDS} rounds")
    }

    /// Returns what `who`, reading as `at`, sees of `thing`, decided by projection over the state,
    /// or the read not built; and the questions of each round it asked.
    pub fn read_rounds(
        &self,
        who: &str,
        at: &Seat,
        thing: Thing,
    ) -> (Result<Seen, NotBuilt>, Vec<Vec<Question>>) {
        let read = Read {
            reader: Reader {
                credential: Credential(who.to_owned()),
                seat: at.clone(),
                capacity: None,
            },
            of: thing,
        };
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        let mut rounds = Vec::new();
        for _ in 0..ROUNDS {
            match decide::<Project>(&read, self.now, &known).expect("answers that fit") {
                Asked::Output(seen) => return (Ok(seen), rounds),
                Asked::NotBuilt(what) => return (Err(what), rounds),
                Asked::Missed(missed) => return (Err(missed.stop), rounds),
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                    rounds.push(questions);
                }
            }
        }
        panic!("no read in {ROUNDS} rounds")
    }
}
