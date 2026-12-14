// SPDX-License-Identifier: Apache-2.0
//! Vectors the floor holds back that the machine stops as not built, in their own words, so that
//! none of them is ever answered by a machine that has not built what it asks.

use replay::replay::{Replayed, vector};

use super::super::MachineDriver;
use super::kit;

/// A line of wakes that is not whole stops through the machine as not built, at the owner's rule
/// that sets it, before any send is decided against it.
///
/// Scenario: the vector in which the owner sets the line on an address's wakes to 2.5 a day, and
/// senders then ask for wakes against it (§6.2, §6.7), replayed through the machine.
///
/// Expected behavior:
/// - it is out of scope at the rule, which says that the line `wakes` at `2.5` is not built.
#[test]
fn a_line_of_wakes_that_is_not_whole_stops_through_the_machine_as_not_built() {
    let held = kit(
        "test_wakes__test_a_wake_is_counted_with_itself_against_a_line_of_wakes_that_is_not_whole",
    );

    let came = vector(&mut MachineDriver::named("held-wakes"), &held);

    let Replayed::OutOfScope { not_built, .. } = came else {
        panic!("the vector came to {came:?}");
    };
    assert_eq!(not_built, "act rule: the line `wakes` at `2.5`");
}
