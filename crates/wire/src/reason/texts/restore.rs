// SPDX-License-Identifier: Apache-2.0
//! The texts of the reasons `munus restore` gives where it puts back no copy, each named for its
//! reason, so that [`super::causes`] keeps one line for each.

/// What `restore_moved` says.
pub(super) const RESTORE_MOVED_MESSAGE: &str = "The store or the copy is no longer as the plan that `--apply` names read it, and nothing was restored.";
/// The usual causes of `restore_moved`.
pub(super) const RESTORE_MOVED: &str = "Since the plan: the store took an act or a restore, `--from` names another file or one written again, or the settings name another store; or another writer moved the anchor past what the restore raises.";
/// What `restore_moved` asks.
pub(super) const RESTORE_MOVED_FIX: &str = "Plan again and apply the digest it prints.";
/// What `copy_unfit` says.
pub(super) const COPY_UNFIT_MESSAGE: &str =
    "The file that `--from` names is no backup this store can put back, and nothing was restored.";
/// The usual causes of `copy_unfit`.
pub(super) const COPY_UNFIT: &str = "By `why`: `other_kind`, it is no backup of this store's kind: the other adapter's, an export or another file; `other_release`, on a directory's store, an image at another schema version than this release reads, as `holds` and `reads` say; `time_ahead`, its time is past this machine's clock, and a restore keeps the later time.";
/// What `copy_unfit` asks.
pub(super) const COPY_UNFIT_FIX: &str = "By `why`: `other_kind`, name a copy `munus backup` took of this kind of store; `other_release`, restore it with the release that reads `holds`; `time_ahead`, set this clock right, or wait until the copy's time, or name an older copy.";
/// What `store_unrestored` says.
pub(super) const STORE_UNRESTORED_MESSAGE: &str = "The restore could not read or write the store or the anchor that `--data` names, and nothing was restored.";
/// The usual causes of `store_unrestored`.
pub(super) const STORE_UNRESTORED: &str = "By `why`: `behind`, the store is at a version this release does not open; `locked`, a start of this store holds the directory's lock; `unreadable` or `unwritten`, this user cannot open, read or write them; `full`, the volume has no room.";
/// What `store_unrestored` asks.
pub(super) const STORE_UNRESTORED_FIX: &str = "By `why`: `behind`, move `ledger`, `ledger-wal` and `ledger-shm` out of `--data`, keeping them, and plan again; `locked`, wait for that start; `unreadable` or `unwritten`, run as the directory's owner; `full`, free room.";
