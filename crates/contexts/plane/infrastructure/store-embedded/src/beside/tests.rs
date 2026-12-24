// SPDX-License-Identifier: Apache-2.0
//! The sum of a space's counts of refusals, which the store makes in the program.

use kernel::shape::ledger::Name;

use super::summed;

/// The counts of refusals read back are summed by code, in the order of the codes' bytes, and a
/// sum past what a `u64` holds is held at its most.
///
/// Scenario: the rows of one space's counts as the store reads them back for `refusals`, each a
/// code's count by one rule and one author, in no order: three of `full`, which sum past
/// `u64::MAX`; one of `not_found`; and two of `burst`.
///
/// Expected behavior:
/// - `burst` sums to 3 and `full` to `u64::MAX`, and `not_found` is 1;
/// - the codes come in the order of their bytes: `burst`, `full`, `not_found`;
/// - no counts sum to none.
#[test]
fn the_counts_of_refusals_are_summed_by_code_and_a_sum_past_a_u64_is_held_at_its_most() {
    let read = [
        ("not_found", 1),
        ("full", 7),
        ("burst", 1),
        ("full", u64::MAX - 3),
        ("burst", 2),
        ("full", 4),
    ];

    let sums = summed(read.map(|(code, count)| (code.to_owned(), count)));

    let code = |name: &str, count: u64| (Name(name.to_owned()), count);
    assert_eq!(
        sums,
        [
            code("burst", 3),
            code("full", u64::MAX),
            code("not_found", 1)
        ]
    );
    assert_eq!(summed([]), []);
}
