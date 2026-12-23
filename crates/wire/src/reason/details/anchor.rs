// SPDX-License-Identifier: Apache-2.0
//! The keys of the details of a refusal about a store's anchor at a start: `anchor_unmatched`'s.

/// The keys that `anchor_unmatched` declares: the space and the data directory.
pub(super) const ANCHOR_UNMATCHED: &[(&str, &str)] = &[
    (
        "space",
        "The space that the store has served and the anchor holds nothing of.",
    ),
    (
        "data",
        "The data directory that keeps the anchor, as `store.data` names it.",
    ),
];
