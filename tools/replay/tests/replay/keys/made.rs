// SPDX-License-Identifier: Apache-2.0
//! How the agreeing driver is made, and what it holds at each take and each step: the kinds its
//! transcript keeps, and where a test makes a fault between the driver and the comparison. Each
//! part makes it as [`AS_MADE`] does; the tests of `whole` make it otherwise, each to hold that its
//! fault fails what it replays.

use std::collections::BTreeMap;

use kernel::shape::ask::{Answers, Question};
use replay::driver::{Built, Fault, Observation};
use replay::kernel::Kernel;
use replay::kernel::answer::{Kinds, Questioned};

use super::{Agreeing, Keyed, both, by_keys};
use crate::keys::tally;

/// Where the transcript was taken: after a step, or after a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    /// After a step.
    Step,
    /// After a read.
    Read,
}

/// How the agreeing driver is made: the kinds its transcript keeps, and what a test changes
/// between the driver and the comparison.
#[derive(Clone, Copy, Debug)]
pub struct Made {
    /// The kinds its transcript keeps.
    pub kinds: Kinds,
    /// What changes what a take of the transcript gave, taken where [`Took`] says, before it is
    /// compared, with what it holds back from one take to the next.
    pub alter: fn(&mut Questioned, Took, &mut Questioned),
    /// What changes the space a step handed back, by the step's number in its vector, before the
    /// space is held to the driver's own listener.
    pub handed: fn(&mut Kernel, usize),
}

/// The agreeing driver as each part makes it: listening to the kinds compared, and changing
/// nothing.
pub const AS_MADE: Made = Made {
    kinds: by_keys,
    alter: as_taken,
    handed: as_handed,
};

/// Changes nothing that the transcript gave.
pub const fn as_taken(_: &mut Questioned, _: Took, _: &mut Questioned) {}

/// Changes nothing of the space a step handed back.
pub const fn as_handed(_: &mut Kernel, _: usize) {}

impl Agreeing {
    /// Puts the keys' answer to each question of `asked` beside the driver's, from `keyed`, and
    /// returns how many of each kind it compared.
    fn agree(
        &mut self,
        keyed: &Keyed,
        asked: &[(Question, Answers)],
    ) -> BTreeMap<&'static str, usize> {
        let mut compared = BTreeMap::new();
        for (question, answers) in asked {
            let Some((name, by_keys, by_driver)) = both(keyed, question, answers) else {
                continue;
            };
            *compared.entry(name).or_default() += 1;
            if by_keys != by_driver {
                self.differences.push(format!(
                    "{question:?}: the keys answer {by_keys:?}, the driver {by_driver:?}"
                ));
            }
        }
        compared
    }

    /// Takes the transcript, taken where `took` says, puts each question it gave beside the
    /// keys' answer from `keyed`, and adds how many of each kind it compared beside how many the
    /// driver counted asked.
    pub(super) fn take(&mut self, keyed: &Keyed, took: Took) {
        let mut questioned = self.transcript.take();
        (self.made.alter)(&mut questioned, took, &mut self.held);
        let compared = self.agree(keyed, &questioned);
        let asked = self.transcript.take_asked();
        tally::add(&mut self.tallies, &self.variants, &compared, &asked);
    }

    /// Holds the space that the step `taken` handed back to the driver's own listener, the one
    /// given to the space its vector began with: the count and the transcript share it, so a
    /// space that no longer carries it loses what it is asked after from both alike, and only
    /// this sees it. The first step of a vector after which it is not carried is kept, in words.
    pub(super) fn handed(&mut self, taken: &mut Result<Built<(Kernel, Observation)>, Fault>) {
        self.steps += 1;
        if let Ok(Built::Answered((space, _))) = taken {
            (self.made.handed)(space, self.steps);
            if !self.deaf && !space.transcript.is(&self.transcript) {
                self.deaf = true;
                self.unheard.push(format!(
                    "{}: the space its step {} handed back no longer carries the agreeing driver's listener",
                    self.vector, self.steps
                ));
            }
        }
    }
}
