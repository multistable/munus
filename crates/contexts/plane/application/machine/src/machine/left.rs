// SPDX-License-Identifier: Apache-2.0
//! What a courier's pass that met the cap of a conversation's rounds leaves for the next call: what
//! was tried one due thing at a time, and what is still to be said (`react.rs`).

use kernel::react::apart::Part;
use kernel::shape::ask::Held;
use kernel::shape::ledger::Bookmark;

use super::Pass;

/// What the last pass that met the cap of a conversation's rounds left for the next.
#[derive(Debug)]
pub(crate) struct Left {
    /// The pass over one due thing at a time that landed nothing, which is not made again while it
    /// would find the same.
    pub(crate) tried: Option<Tried>,
    /// What says the due things passed over before the one that landed, for the next call to
    /// answer.
    pub(crate) unsaid: Option<String>,
}

impl Left {
    /// Nothing left.
    pub(crate) const NOTHING: Self = Self {
        tried: None,
        unsaid: None,
    };
}

/// A pass over one due thing at a time that landed nothing.
#[derive(Clone, Debug)]
pub(crate) struct Tried {
    /// The space's head.
    pub(crate) at: Bookmark,
    /// What was due.
    pub(crate) due: Vec<Part>,
    /// What of it was passed over, and said.
    pub(crate) over: Vec<Part>,
    /// What the passes held.
    pub(crate) held: Vec<Held>,
}

impl Tried {
    /// The pass it comes to beside what it says: what it held, or quiet.
    pub(crate) fn pass(&self) -> Pass {
        if self.held.is_empty() {
            Pass::Quiet
        } else {
            Pass::Held(self.held.clone())
        }
    }
}
