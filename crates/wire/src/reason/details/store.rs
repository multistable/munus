// SPDX-License-Identifier: Apache-2.0
//! The keys of the details of a refusal about a store's copy or its version: `copy_unwritten`'s,
//! `store_uncopied`'s, `store_ahead`'s, and a restore's `restore_moved`'s, `copy_unfit`'s and
//! `store_unrestored`'s.

/// The key that `copy_unwritten` declares: why the copy was not written where its command names.
pub(super) const COPY_UNWRITTEN: &[(&str, &str)] = &[(
    "why",
    "Why the copy was not written there: `exists`, a file, a directory or a link is at the path; `full`, its volume or this user's quota there has no room left; or `unwritable`, its directory is missing, this user may not write there, or its volume keeps no hard links.",
)];

/// The key that `store_uncopied` declares: why the store could not be read for its copy.
pub(super) const STORE_UNCOPIED: &[(&str, &str)] = &[(
    "why",
    "Why the store could not be read for its copy: `none`, there is no store where the settings name it; `behind`, it is at a version before the one this release reads; `ahead`, a later release wrote it; or `unreadable`, this user may not read it, or it failed as it was read.",
)];

/// The keys that `store_ahead` declares: what is ahead, the version or the spelling it is at, and
/// the newest this release reads.
pub(super) const STORE_AHEAD: &[(&str, &str)] = &[
    (
        "of",
        "What a later release wrote ahead of this one: `schema`, the store's tables; `anchor`, the data directory's anchor; or `spelling`, what the plane wrote in them.",
    ),
    (
        "holds",
        "The version or the spelling the store is at, as a whole number; `unknown` where the store's mark is in a form this release does not read, which only a later one writes.",
    ),
    (
        "reads",
        "The newest version or spelling this release reads, as a whole number.",
    ),
];

/// The keys that `restore_moved` declares: the digest the apply named, and the one a plan made now
/// has.
pub(super) const RESTORE_MOVED: &[(&str, &str)] = &[
    (
        "planned",
        "The digest that `--apply` names, as it was given: the digest of the plan it was printed by.",
    ),
    (
        "now",
        "The digest of the plan the apply made again, of the store and the copy as they are now.",
    ),
];

/// The key that `copy_unfit` declares: why the copy cannot be put back in this store.
pub(super) const COPY_UNFIT: &[(&str, &str)] = &[(
    "why",
    "Why the file cannot be put back: `other_kind`, it is no backup of this store's kind; `other_release`, it is an image at another schema version than this release reads; or `time_ahead`, its time is past this machine's clock.",
)];

/// The key that `store_unrestored` declares: why the restore could not read or write the store.
pub(super) const STORE_UNRESTORED: &[(&str, &str)] = &[(
    "why",
    "Why the store or the anchor could not be read or written: `behind`, the store is at a version before the one this release opens; `locked`, a start holds the directory's lock; `unreadable` or `unwritten`, this user cannot open, read or write them; or `full`, their volume has no room left.",
)];
