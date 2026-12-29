// SPDX-License-Identifier: Apache-2.0
//! What the feed and the time of a moving store answer a follower.

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

/// What the feed and the time answer: the pages asked for, the most entries a page gives where
/// not none, the next pages to answer too old, the page to fail, and the next calls of the time to
/// fail.
#[derive(Default)]
pub(super) struct Feeding {
    /// The pages of the feed asked for.
    pub(super) pages: AtomicUsize,
    /// The most entries a page gives, where not none.
    pub(super) short: AtomicUsize,
    /// The next pages to answer that the place is too old.
    pub(super) too_old: AtomicUsize,
    /// Which page from here on to fail, unavailable, where not none.
    pub(super) unfed: AtomicUsize,
    /// The next calls of the time to fail, unavailable.
    pub(super) failing: Arc<AtomicUsize>,
}
