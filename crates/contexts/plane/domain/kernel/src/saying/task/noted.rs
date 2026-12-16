// SPDX-License-Identifier: Apache-2.0
//! What a task read as after each step that changed that (§4.5): a step's output notes each task
//! among its facts whose position is not its last note's, at the revision of the step's act, the
//! entry that made what the act says, or, for a step of the plane's alone, of its last entry. A
//! step is read only whole, at its last entry, so each revision of a step tells a read alike; the
//! act's is the one a message the act made is said at, so that a message and the change its step
//! made are told at one revision, never as a state between them that no read sees. A task moved
//! twice in one step is noted once, as the step left it; and the entry that moved a task need not
//! name it, as the end of a hold names the hold alone and returns the tasks held under it (§3.3,
//! rule 5). `shape::ask::decide` notes every output.

use crate::saying::task::{history, parts_mut, position};
use crate::shape::ask::{Fault, Verdict, Written};
use crate::shape::heard::{Heard, Reacted, Replied};
use crate::shape::ledger::{Entry, Fact};
use crate::shape::task::Noted;

/// Notes each task among `facts`, which a step writes: one whose position is not its last note's,
/// at the revision of `at`, the step's act or its last entry. A task that noted none, kept before
/// tasks kept their notes, is noted at the first step that records an entry and writes it.
///
/// # Errors
///
/// The [`Fault`] where a task's position is not its last note's and the step records no entry.
fn noted(facts: &mut [Fact], at: Option<&Entry>) -> Result<(), Fault> {
    let at = at.map(|entry| entry.revision);
    for fact in facts {
        let Fact::Task(found) = fact else {
            continue;
        };
        let now = position(found);
        let last = history(found).positions.last().map(|noted| noted.position);
        match (at, last) {
            (_, Some(last)) if last == now => {}
            (Some(at), _) => parts_mut(found)
                .1
                .positions
                .push(Noted { at, position: now }),
            (None, None) => {}
            (None, Some(_)) => {
                return Err(Fault(
                    "a task's position changed in a step that records no entry",
                ));
            }
        }
    }
    Ok(())
}

impl Written for Verdict {
    fn noted(mut self) -> Result<Self, Fault> {
        let at = (self.act.as_ref().ok())
            .or(self.follows.last())
            .or(self.landed.as_ref())
            .or(self.due.last());
        noted(&mut self.facts, at).map(|()| self)
    }
}

impl Written for Reacted {
    fn noted(mut self) -> Result<Self, Fault> {
        noted(&mut self.facts, self.due.last()).map(|()| self)
    }
}

impl Written for Replied {
    fn noted(mut self) -> Result<Self, Fault> {
        noted(&mut self.facts, self.entries.last()).map(|()| self)
    }
}

impl Written for Heard {
    fn noted(mut self) -> Result<Self, Fault> {
        noted(&mut self.facts, self.due.last()).map(|()| self)
    }
}
