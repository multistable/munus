// SPDX-License-Identifier: Apache-2.0
//! The counts of made ids that a backup's ids give, as every store reads them
//! (`kept::made::counted`): the highest of each kind in each space, and no count an anchor could
//! not hold.

use kernel::shape::ledger::Id;
use munus_store::Error;
use munus_store::kept::made::counted;

use crate::{count, space};

/// Returns the ids given, each in the space named.
fn ids(given: &[(&str, &str)]) -> Vec<(kernel::shape::ledger::Space, Id)> {
    given
        .iter()
        .map(|(name, id)| (space(name), Id((*id).to_owned())))
        .collect()
}

/// Each count is the highest id of its kind in its space, whatever order the ids come in.
///
/// Scenario: in space `a`, `task-66` comes before `task-9` and after `task-1`, as a store's order
/// of ids as text gives them, beside `hold-2` and the fact `steps`; in space `b`, `task-3`.
///
/// Expected behavior:
/// - `a` counts `task` 66 and `hold` 2, and `b` `task` 3, by space and in the kernel's order of
///   its words.
#[test]
fn each_count_is_the_highest_id_of_its_kind_whatever_the_order_of_the_ids() {
    let given = ids(&[
        ("a", "task-1"),
        ("a", "task-66"),
        ("a", "task-9"),
        ("a", "hold-2"),
        ("a", "steps"),
        ("b", "task-3"),
    ]);

    let counts = counted(given);

    assert_eq!(
        counts,
        Ok(vec![
            count("a", "task", 66),
            count("a", "hold", 2),
            count("b", "task", 3)
        ])
    );
}

/// An id whose count is not below 2^63 is no id the plane made, and the ids that hold one are
/// refused whole.
///
/// Scenario: in space `a`, `task-1` beside `task-9223372036854775807`, the largest count below
/// 2^63; then beside `task-9223372036854775808`, which is 2^63.
///
/// Expected behavior:
/// - the first counts `task` 9223372036854775807;
/// - the second is refused as unreadable.
#[test]
fn a_count_that_is_not_below_2_63_is_refused_as_unreadable() {
    let below = ids(&[("a", "task-1"), ("a", "task-9223372036854775807")]);
    let at = ids(&[("a", "task-1"), ("a", "task-9223372036854775808")]);

    let answers = [counted(below), counted(at)];

    assert_eq!(
        answers,
        [
            Ok(vec![count("a", "task", i64::MAX.unsigned_abs())]),
            Err(Error::Unreadable)
        ]
    );
}
