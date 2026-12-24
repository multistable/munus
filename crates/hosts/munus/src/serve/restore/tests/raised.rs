// SPDX-License-Identifier: Apache-2.0
//! The raise of the anchor's values before and after the port's restore: bounded where the anchor
//! refuses every raise as behind it.

use std::sync::Mutex;

use cli::serve::Head;
use cli::{Error, Unrestored};
use store::{Advance, Anchor, Anchored, Capability, Checkpoint, MemoryAnchor, Store};

use super::super::needs::{Needs, Values};
use super::runtime;

/// An anchor that answers every raise as behind it, as one that another writer always raised
/// first would, and counts its reads.
#[derive(Debug, Default)]
struct Overtaken {
    /// The anchor it reads.
    anchor: MemoryAnchor,
    /// How many times it was read.
    reads: Mutex<usize>,
}

impl Anchor for Overtaken {
    fn read(&self) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        *self.reads.lock().unwrap() += 1;
        self.anchor.read()
    }

    fn advance(&self, _: Advance) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        std::future::ready(Err(store::Error::AdvanceBehind))
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        self.anchor.record(checkpoint)
    }
}

impl Store for Overtaken {
    fn lacks(&self) -> &[Capability] {
        self.anchor.lacks()
    }
}

/// A raise the anchor refuses as behind it every time is tried a bounded number of times, then
/// refused `store_unrestored` `unwritten`: it never runs without end.
///
/// Scenario: a copy whose space `dev` is at the generation 2 and the revision 9, and an anchor
/// that holds nothing of it and answers every raise as behind it. Every value is raised.
///
/// Expected behavior:
/// - the raise is refused [`Unrestored::Unwritten`];
/// - the anchor was read 64 times, once before each raise.
#[test]
fn a_raise_the_anchor_refuses_each_time_is_refused_unwritten_after_a_bounded_number_of_tries() {
    let needs = Needs {
        heads: vec![Head {
            space: "dev".to_owned(),
            generation: 2,
            revision: 9,
        }],
        counts: Vec::new(),
    };
    let anchor = Overtaken::default();

    let raised = runtime().block_on(needs.raised(&anchor, Values::All));

    assert_eq!(raised, Err(Error::Unrestored(Some(Unrestored::Unwritten))));
    assert_eq!(*anchor.reads.lock().unwrap(), 64);
}
