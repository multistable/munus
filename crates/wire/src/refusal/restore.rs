// SPDX-License-Identifier: Apache-2.0
//! The constructors of the refusals that `munus restore` gives where it puts back no copy: a plan
//! that no longer holds, a copy the store cannot take, and a store the restore could not read or
//! write.
//!
//! `restore_moved` declares the digest the apply named and the one a plan made now has, and
//! carries the store as that plan reads it; `copy_unfit` declares why, and carries the two
//! versions or the two times its cause compares; `store_unrestored` declares why, each cause
//! cleared by a change of its own.

use serde_json::Value;

use crate::{Natural, Reason, Refusal, Text};

impl Refusal {
    /// Returns the refusal of an apply whose plan, made again of the store and the copy as they
    /// are now, has the digest `now`, not `planned`, the one it names; it declares both, and
    /// carries `store`, the store as that plan reads it, which [`RestorePlan::store`](crate::RestorePlan::store)
    /// gives in the digest's own form.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, RestorePlace, RestorePlan, Refusal, Text};
    ///
    /// let now = RestorePlan::new(RestorePlace::Directory(Text::new("/var/lib/munus")?), [0; 32]);
    /// let (planned, digest) = (format!("sha256:{}", "0".repeat(64)), now.digest()?);
    /// let refusal = Refusal::restore_moved(&Text::new(&planned)?, &Text::new(digest.as_str())?, now.store()?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["now"], digest.as_str());
    /// assert_eq!(refusal.details()["store"], serde_json::json!({ "stands": false }));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn restore_moved(planned: &Text, now: &Text, store: Value) -> Self {
        let mut refusal = Self::new(Reason::RestoreMoved, &[planned, now]);
        refusal.details.insert("store".to_owned(), store);
        refusal
    }

    /// Returns the refusal of a restore whose `--from` names no backup of this store's kind; it
    /// declares `why`, `other_kind`.
    ///
    /// # Examples
    ///
    /// ```
    /// let refusal = munus_wire::Refusal::copy_unfit_of_another_kind();
    /// assert_eq!(refusal.details()["why"], "other_kind");
    /// ```
    #[must_use]
    pub fn copy_unfit_of_another_kind() -> Self {
        Self::new(Reason::CopyUnfit, &[&Text::registered("other_kind")])
    }

    /// Returns the refusal of a restore whose copy is an image at the schema version `holds`,
    /// where this release reads `reads`; it declares `why`, `other_release`, and carries both.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Refusal};
    ///
    /// let refusal = Refusal::copy_unfit_of_another_release(&Natural::from(12), &Natural::from(13));
    /// assert_eq!(refusal.details()["why"], "other_release");
    /// assert_eq!((&refusal.details()["holds"], &refusal.details()["reads"]), (&"12".into(), &"13".into()));
    /// ```
    #[must_use]
    pub fn copy_unfit_of_another_release(holds: &Natural, reads: &Natural) -> Self {
        Self::new(Reason::CopyUnfit, &[&Text::registered("other_release")])
            .carrying("holds", holds.as_str())
            .carrying("reads", reads.as_str())
    }

    /// Returns the refusal of a restore whose copy's time, `copy`, is past this machine's clock,
    /// `now`, both in seconds; it declares `why`, `time_ahead`, and carries both.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Natural, Refusal};
    ///
    /// let refusal = Refusal::copy_unfit_ahead_of_the_clock(&Natural::from(1_798_761_600), &Natural::from(1_798_700_000));
    /// assert_eq!(refusal.details()["why"], "time_ahead");
    /// assert_eq!(refusal.details()["copy"], "1798761600");
    /// ```
    #[must_use]
    pub fn copy_unfit_ahead_of_the_clock(copy: &Natural, now: &Natural) -> Self {
        Self::new(Reason::CopyUnfit, &[&Text::registered("time_ahead")])
            .carrying("copy", copy.as_str())
            .carrying("now", now.as_str())
    }

    /// Returns the refusal of a restore that could not read or write the store or the anchor that
    /// `--data` names; it declares `why`: `behind`, `locked`, `unreadable`, `unwritten` or `full`.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::store_unrestored(&Text::new("locked")?);
    /// assert_eq!(refusal.code(), Code::Generic);
    /// assert_eq!(refusal.details()["why"], "locked");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn store_unrestored(why: &Text) -> Self {
        Self::new(Reason::StoreUnrestored, &[why])
    }
}
