// SPDX-License-Identifier: Apache-2.0
//! The keys of the details of a refusal about a store's anchor at a start: `anchor_unmatched`'s,
//! `anchor_behind`'s and `era_behind`'s.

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

/// The keys that `anchor_behind` declares: the space, the store's head and what the anchor holds.
pub(super) const ANCHOR_BEHIND: &[(&str, &str)] = &[
    (
        "space",
        "The space whose head is past what the anchor holds.",
    ),
    (
        "head_generation",
        "The generation of the space's head in the store, as a whole number.",
    ),
    (
        "head_revision",
        "The revision of the space's head in the store, as a whole number.",
    ),
    (
        "anchor_generation",
        "The space's generation that the anchor holds, as a whole number.",
    ),
    (
        "anchor_issued",
        "The space's highest revision issued that the anchor holds, as a whole number; 0 where it holds none.",
    ),
];

/// The keys that `era_behind` declares: the store's era and the anchor's.
pub(super) const ERA_BEHIND: &[(&str, &str)] = &[
    ("store", "The store's era, as a whole number."),
    (
        "anchor",
        "The era the anchor holds, the store's at the last restore a start recorded, as a whole number.",
    ),
];
