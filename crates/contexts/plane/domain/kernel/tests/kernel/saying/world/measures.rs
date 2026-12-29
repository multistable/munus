// SPDX-License-Identifier: Apache-2.0
//! The measures over live facts the world counts from its own state, as a store keeps them: each
//! fact under the keys the kernel gives it (`ledger::keys::of`), and one group of a measure counted
//! over those keys by the kernel's own count, every fact counting whatever its age but where the
//! world's lines set the repeats guard's, whose length is the window the repeats guard is counted
//! in, as a store keeps it. The world states no predicate of its own.

use munus_kernel::ledger::keys::{self, With};
use munus_kernel::ledger::measure;
use munus_kernel::rules::guards::{self, Guard};
use munus_kernel::saying::task;
use munus_kernel::seats::{read, region};
use munus_kernel::shape::ledger::{Fact, Grouped, Id, Keys, Measure, Time, Window};
use munus_kernel::shape::rules::Bound;
use munus_kernel::shape::seats::Hold;

use super::World;
use super::facts::as_message;

impl World {
    /// Counts the group `group` of `measure` at `now` over the world's facts by their keys, what
    /// the fact `without` counts left out.
    pub fn counted(
        &self,
        measure: &Measure,
        group: &[Grouped],
        now: Time,
        without: Option<&Id>,
    ) -> i64 {
        let keyed: Vec<(&Id, Keys)> = self
            .state
            .facts
            .iter()
            .map(|(id, fact)| {
                let role = held(fact)
                    .and_then(|hold| self.state.roles.get(region::of(read::held(hold).1).1));
                let message = task::of(fact).and_then(|found| {
                    self.state
                        .facts
                        .get(task::message(found))
                        .and_then(as_message)
                });
                (id, keys::of(fact, &With { role, message }))
            })
            .collect();
        let counted = measure::counted(
            keyed.iter().map(|(id, keys)| (*id, keys)),
            (measure, group),
            self.window(measure),
            now,
            without,
        );
        i64::try_from(counted).unwrap_or(i64::MAX)
    }
}

impl World {
    /// The window `measure` is counted in: the length of the repeats guard's line among the world's
    /// lines, where they set one, for the repeats guard; none for any other measure.
    fn window(&self, measure: &Measure) -> Option<Window> {
        let line = guards::line(&self.lines, Guard::Repeats).ok().flatten();
        match (line.map(|line| &line.bound), *measure == guards::repeats()) {
            (Some(Bound::Length(length)), true) => Some(Window::Rolling(*length)),
            (Some(_) | None, _) => None,
        }
    }
}

/// Returns the hold a fact is, where it is one.
const fn held(fact: &Fact) -> Option<&Hold> {
    match fact {
        Fact::Hold(hold) => Some(hold),
        Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }
}
