// SPDX-License-Identifier: Apache-2.0
//! The test world's turns (§4.6): a signal heard through its own decider and folded by the
//! kernel's `ledger::heard`, and a turn or a cursor put by hand, as a pull or a cursor would.

use std::collections::BTreeMap;

use munus_kernel::saying::turn;
use munus_kernel::shape::ask::{Answers, Asked, Decider, Heard, NotBuilt, decide};
use munus_kernel::shape::ledger::Id;
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::turn::{Fetched, Open, Turn};

use super::{ROUNDS, World};
use crate::talk::{name, principal};

impl World {
    /// Sends a signal through its decider `D`, and folds what was heard by the kernel's own
    /// `ledger::heard`: what was heard, or the check not built it met.
    pub fn signal<D>(&mut self, happened: &D::Happened) -> Result<Heard, NotBuilt>
    where
        D: Decider<Output = Heard>,
    {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..ROUNDS {
            match decide::<D>(happened, self.now, &known).expect("answers that fit") {
                Asked::Output(heard) => {
                    self.state =
                        munus_kernel::ledger::heard(std::mem::take(&mut self.state), &heard);
                    return Ok(heard);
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
        panic!("nothing heard in {ROUNDS} rounds")
    }

    /// Opens `who`'s turn `name` at `seat`, fetching `tasks`, as a pull would: kept beside the
    /// ledger, at the revision it saw.
    pub fn pull(&mut self, who: &str, at: &Seat, named: &str, tasks: &[&Id]) {
        let registration = self
            .registration(&principal(who), at)
            .expect("a registration")
            .clone();
        let revision = self.head().revision;
        let fetched = tasks
            .iter()
            .map(|task| Fetched {
                task: (*task).clone(),
                revision,
                time: Some(self.now),
            })
            .collect();
        let opened = Turn::Open(Open {
            name: name(named),
            registration: registration.id.clone(),
            incarnation: registration.generation,
            opened: self.now,
            fetched,
        });
        self.state.turns.insert(turn::key(&opened), opened);
    }

    /// Reports `who`'s cursor at `seat` as shown through the whole of its head.
    pub fn shown_through(&mut self, who: &str, at: &Seat) {
        let registration = self
            .registration(&principal(who), at)
            .expect("a registration")
            .id
            .clone();
        let through = self.state.heads.get(at).map_or(0, Vec::len);
        self.shown.insert(
            (registration, at.clone()),
            u64::try_from(through).unwrap_or(u64::MAX),
        );
    }
}
