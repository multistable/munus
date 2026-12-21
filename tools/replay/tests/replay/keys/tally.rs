// SPDX-License-Identifier: Apache-2.0
//! The questions compared beside the questions asked, by kind: at each take, how many of each kind
//! the keys answered again, beside how many of that kind the decider asked, as the driver counts
//! them where it answers, apart from its transcript (`Transcript::asked`). A question the
//! comparison never saw, or saw twice, makes the two differ, whatever the transcript did with it.

use std::collections::BTreeMap;
use std::mem::{Discriminant, discriminant};

use kernel::shape::ask::Question;
use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::{Region, Seat};
use replay::kernel::answer::{Asked, Questioned};

use super::{Agreeing, Keyed};

/// Where the transcript was taken: after a step, or after a read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    /// After a step.
    Step,
    /// After a read.
    Read,
}

/// Changes nothing that the transcript gave: what the parts compare.
pub const fn as_taken(_: &mut Questioned, _: Took) {}

impl Agreeing {
    /// Takes the transcript, taken where `took` says, puts each question it gave beside the
    /// keys' answer from `keyed`, and adds how many of each kind it compared beside how many the
    /// driver counted asked.
    pub(super) fn take(&mut self, keyed: &Keyed, took: Took) {
        let mut questioned = self.transcript.take();
        (self.alter)(&mut questioned, took);
        let compared = self.agree(keyed, &questioned);
        let asked = self.transcript.take_asked();
        add(&mut self.tallies, &self.variants, &compared, &asked);
    }
}

/// What the comparison came to for one kind: the questions asked and compared, and the takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// How many of the kind the decider asked.
    pub asked: usize,
    /// How many of the kind the keys answered again.
    pub compared: usize,
    /// How many takes there were.
    pub takes: usize,
    /// In how many of them the two differed.
    pub differed: usize,
}

/// The tally of each kind the keys answer again, by its name.
pub type Tallies = BTreeMap<&'static str, Tally>;

/// Each kind the keys answer again, by its name and its variant.
pub type Variants = [(&'static str, Discriminant<Question>); 3];

/// Returns each kind the keys answer again, by its name and its variant: a question of each, made
/// here from a seat of the kernel's own shape, apart from the list the comparison keeps.
pub fn variants() -> Variants {
    let seat = Seat {
        space: Space(Name("space".to_owned())),
        role: Name("role".to_owned()),
        point: Name("point".to_owned()),
    };
    [
        ("Holders", discriminant(&Question::Holders(seat.clone()))),
        ("Held", discriminant(&Question::Held(seat.clone()))),
        (
            "Overlapping",
            discriminant(&Question::Overlapping(Region::Seat(seat))),
        ),
    ]
}

/// Adds one take to `tallies`: how many of each of `variants` were `compared`, by name, and `asked`.
fn add(
    tallies: &mut Tallies,
    variants: &Variants,
    compared: &BTreeMap<&'static str, usize>,
    asked: &Asked,
) {
    for &(name, kind) in variants {
        let asked = asked.get(&kind).copied().unwrap_or_default();
        let compared = compared.get(name).copied().unwrap_or_default();
        let tally = tallies.entry(name).or_default();
        tally.asked += asked;
        tally.compared += compared;
        tally.takes += 1;
        tally.differed += usize::from(asked != compared);
    }
}

/// Each kind whose questions compared were not those asked, in words: the kind, how many were
/// asked, how many compared, and in how many takes the two differed.
pub fn miscounted(tallies: &Tallies) -> Vec<String> {
    (tallies.iter())
        .filter(|(_, tally)| tally.differed > 0)
        .map(|(name, tally)| {
            format!(
                "{name}: {} asked, {} compared, differing in {} of {} takes",
                tally.asked, tally.compared, tally.differed, tally.takes
            )
        })
        .collect()
}
