// SPDX-License-Identifier: Apache-2.0
//! The statements the test of the plans does not judge, each with the group of the suite whose
//! run records it and why, and the tables of one row, which any statement reads whole.

use store_suite::Group;

/// The tables of one row, which a statement reads whole by reading it: the era and the clock.
pub(super) const ONE_ROW: [&str; 2] = ["era", "clock"];

/// The statements the test cannot prepare on the store it plans on, each by the schema they name,
/// the group whose run records it, which holds that it still does, and why: a restore's, and its
/// check's, read the image attached as `incoming`, which that store does not hold.
pub(super) const UNPLANNED: [(Group, &str, &str); 1] = [(
    Group::Operator,
    "incoming.",
    "a restore's or its check's, of the image a restore attaches as `incoming`",
)];

/// The statements, but an export's, that read a table whole by what they are, each with the group
/// whose run records it, which holds that it still does, and why.
pub(super) const WHOLE: [(Group, &str, &str); 2] = [
    (
        Group::Operator,
        "SELECT EXISTS (SELECT 1 FROM head)",
        "an import asks whether the store holds any ledger, and stops at its first head",
    ),
    (
        Group::Beside,
        "SELECT code, count FROM refusal WHERE space = ?1",
        "a space's counts of refusals, read back by code: the read sums every row of the space",
    ),
];
