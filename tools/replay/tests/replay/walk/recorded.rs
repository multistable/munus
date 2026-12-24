// SPDX-License-Identifier: Apache-2.0
//! The walks recorded from the model, replayed against the kernel's driver with every standing
//! read and, after every step, the fold of the verdicts and the ledger's laws: two or three walks
//! a test, so that each keeps well inside a test's time.

use replay::replay::Replayed;

use crate::walk::{judge, kernel_driver, laws, recorded};

/// Replays the recorded walk of each of `seeds` with every law, and returns each result.
fn walked<const N: usize>(seeds: [u64; N]) -> Vec<(u64, Replayed)> {
    seeds
        .into_iter()
        .map(|seed| (seed, judge(kernel_driver(), laws::all(), &recorded(seed))))
        .collect()
}

/// Each result passed after its 60 steps.
fn passed<const N: usize>(seeds: [u64; N]) -> Vec<(u64, Replayed)> {
    seeds
        .into_iter()
        .map(|seed| (seed, Replayed::Passed { steps: 60 }))
        .collect()
}

/// The walks of the seeds 2 and 10 pass against the kernel's driver, its state the fold of its
/// verdicts and every law of the ledger holding after every step.
///
/// Scenario: two walks recorded from the reference model, of 60 steps each under no guard but
/// repeats: roles declared, seats taken in their takers' own names and bound as agents' seats,
/// sends with budgets and deadlines, backups, and the refusals of each, every step one the kernel
/// decided when the walk was recorded; every read stated stands after every later step (§13).
/// What varies is the walk.
///
/// Expected behavior:
/// - each passes after its 60 steps, with no difference in an observation, a standing read or
///   the kernel's state.
#[test]
fn the_walks_of_the_seeds_2_and_10_pass_with_every_standing_read_and_law() {
    assert_eq!(walked([2, 10]), passed([2, 10]));
}

/// The walks of the seeds 15 and 19 pass against the kernel's driver, its state the fold of its
/// verdicts and every law of the ledger holding after every step.
///
/// Scenario: two walks recorded from the reference model as above, the first with one send
/// refused `repeat` (§6.7, §13). What varies is the walk.
///
/// Expected behavior:
/// - each passes after its 60 steps, with no difference in an observation, a standing read or
///   the kernel's state.
#[test]
fn the_walks_of_the_seeds_15_and_19_pass_with_every_standing_read_and_law() {
    assert_eq!(walked([15, 19]), passed([15, 19]));
}

/// The walks of the seeds 33 and 34 pass against the kernel's driver, its state the fold of its
/// verdicts and every law of the ledger holding after every step.
///
/// Scenario: two walks recorded from the reference model as above, with the fewest sends of the
/// six admitted, 2 and 1, the second with the one restore of the six (§9, §13). What varies is
/// the walk.
///
/// Expected behavior:
/// - each passes after its 60 steps, with no difference in an observation, a standing read or
///   the kernel's state.
#[test]
fn the_walks_of_the_seeds_33_and_34_pass_with_every_standing_read_and_law() {
    assert_eq!(walked([33, 34]), passed([33, 34]));
}

/// The walks of the seeds 90, 766 and 801 pass against the kernel's driver, its state the fold of
/// its verdicts and every law of the ledger holding after every step.
///
/// Scenario: three walks recorded from the reference model as above, the three of the seeds 0 to
/// 999 that admit the most sends with a capacity, the more admitted sends and then the lower seed
/// first where two admit as many: 3, 3 and 2 sends with a capacity among 6, 5 and 10 admitted;
/// the first two with restores, 2 and 4, each before a send with a capacity (§3.4, §9, §13). What
/// varies is the walk.
///
/// Expected behavior:
/// - each passes after its 60 steps, with no difference in an observation, a standing read or
///   the kernel's state.
#[test]
fn the_walks_of_the_seeds_90_766_and_801_pass_with_every_standing_read_and_law() {
    assert_eq!(walked([90, 766, 801]), passed([90, 766, 801]));
}
