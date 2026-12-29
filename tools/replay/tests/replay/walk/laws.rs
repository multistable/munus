// SPDX-License-Identifier: Apache-2.0
//! The ledger's laws, as the kernel's own tests state them, held by a walk after each step.
//!
//! This file includes the kernel's tests' `ledger/properties.rs` by its path, and is the one
//! place that names it: a law is stated once, beside the kernel it is a law of, and the walk calls
//! the same functions. That file names the kernel's crate `munus_kernel`, as the kernel's tests
//! do, which the root of this test binary binds. No change to it is seen by the tool's scan of
//! what a change reaches, which follows `include!` and not a module's path.

#[expect(
    dead_code,
    reason = "each measure's law is held over its own cases by the kernel's tests; no act the kernel builds appends to a measure over a window, so a walk has none to hold it over"
)]
#[path = "../../../../../crates/contexts/plane/domain/kernel/tests/kernel/ledger/properties.rs"]
mod properties;

use kernel::ledger::State;
use kernel::shape::ledger::{Amount, Budget, Carried, Fact, Generation, Id};
use kernel::shape::seats::Hold;
use replay::driver::{Built, Driver, Fault, Observation};
use replay::form::Query;
use replay::kernel::{Kernel, KernelDriver};
use replay::replay::Replayed;
use replay::walk::checked::Laws;
use serde_json::{Map, Value};

use crate::walk::recorded;

/// Every law of the ledger over the state a step leaves, and clause 7 over a signal's two states.
pub fn all() -> Laws {
    Laws {
        after: vec![properties::p8, properties::p10, p19, tree],
        signal: vec![properties::signal_moves_no_revision],
    }
}

/// P19 with the costs recorded: none, since no act that records a cost is built.
fn p19(state: &State) -> Result<(), String> {
    properties::p19(state, &[])
}

/// The law of the tree with the costs recorded: none, as for P19.
fn tree(state: &State) -> Result<(), String> {
    properties::kept_is_the_tree(state, &[])
}

/// The kernel's driver, keeping the state its last step left.
#[derive(Debug, Default)]
struct Last(Option<Kernel>);

impl Driver for Last {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        KernelDriver.new(settings)
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        let taken = KernelDriver.step(space, input)?;
        if let Built::Answered((after, _)) = &taken {
            self.0 = Some(after.clone());
        }
        Ok(taken)
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        KernelDriver.read(space, query)
    }
}

/// What the first law of [`all`] that `state` breaks says.
fn broken(state: &State) -> Option<String> {
    all().after.iter().find_map(|law| law(state).err())
}

/// Each law of the ledger that a walk holds is read of the state, and each breaks on a state that
/// breaks it.
///
/// Scenario: the state the walk recorded with the seed 2 leaves after its 60 steps, which holds
/// its entries, its holds and the budgets its sends gave; then that state changed four ways: its
/// last two entries in each other's place (P8); a live hold showing a token of the generation 0
/// (P10); a budget drawn on the first budget with more than it, and no overrun recorded (P19);
/// and the first budget keeping 1 allotted that the tree does not give (§1.5). What varies is the
/// change.
///
/// Expected behavior:
/// - the walk passes, and its state breaks no law;
/// - each changed state breaks its law first: P8, P10, P19 and the law of the tree.
#[test]
fn each_law_of_the_ledger_is_read_and_breaks_on_a_state_that_breaks_it() {
    let mut last = Last::default();
    let walked = replay::replay::vector(&mut last, &recorded(2));
    let state = last.0.map_or_else(State::default, |space| space.state);
    let mut reordered = state.clone();
    let count = reordered.entries.len();
    reordered.entries.swap(count - 1, count - 2);
    let mut older = state.clone();
    if let Some(live) = older.facts.values_mut().find_map(|fact| match fact {
        Fact::Hold(Hold::Live(live)) => Some(live),
        Fact::Hold(Hold::Ended(_))
        | Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    }) {
        live.token.generation = Generation(0);
    }
    let mut overdrawn = state.clone();
    let first = overdrawn.budgets.values().next().cloned().unwrap();
    let drawn = Carried {
        carrier: Id("drawn".to_owned()),
        budget: Budget {
            meter: first.budget.meter.clone(),
            amount: Amount(first.budget.amount.0 + 1),
            drawn_on: Some(first.carrier.clone()),
        },
        open: true,
        allotted: Amount(0),
        used: Amount(0),
        overrun: false,
    };
    overdrawn
        .budgets
        .insert((drawn.carrier.clone(), drawn.budget.meter.clone()), drawn);
    let mut kept = state.clone();
    if let Some(carried) = kept.budgets.values_mut().next() {
        carried.allotted = Amount(1);
    }

    assert_eq!(walked, Replayed::Passed { steps: 60 });
    assert_eq!(broken(&state), None);
    let first_words =
        |state: &State| broken(state).and_then(|why| why.split(':').next().map(str::to_owned));
    assert_eq!(
        [&reordered, &older, &overdrawn, &kept].map(first_words),
        [
            Some("P8".to_owned()),
            Some("P10".to_owned()),
            Some("P19".to_owned()),
            Some("the tree".to_owned())
        ]
    );
}
