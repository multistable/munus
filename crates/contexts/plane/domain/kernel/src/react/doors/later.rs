// SPDX-License-Identifier: Apache-2.0
//! What a pass puts off where it records nothing of it (§8.4, rule 7): each address it looked at and
//! called for nothing, and each task on which an older store kept a wake, with when each is looked at
//! next.

use alloc::vec::Vec;

use super::Rung;
use crate::ledger::keys;
use crate::rules::wakes::DAY;
use crate::saying::task;
use crate::seats::door;
use crate::shape::ledger::{Id, Revision, Time};
use crate::shape::seats::wakes::{Looked, Wakes};
use crate::shape::task::{Granted, Task};

impl Rung {
    /// Puts what is owed of wakes at an address off until its next time, where a door or a card had
    /// `brought` it, with the tasks of `older`, what a store kept there on its tasks, each no later
    /// than its own clock says.
    pub(in crate::react) fn put_off(
        &mut self,
        mut wakes: Wakes,
        brought: u32,
        older: &[(Task, Id, Granted)],
    ) {
        for (found, _, _) in older {
            self.sleep(found, wakes.next);
        }
        (wakes.requests).retain(|request| older.iter().all(|(_, of, _)| *of != request.of));
        wakes.called.take_if(|called| called.id == called.of);
        if older.is_empty() || !wakes.requests.is_empty() {
            let looked = Looked {
                brought,
                over: wakes.moved,
                next: wakes.next,
            };
            self.later.push((wakes.id.clone(), looked));
            self.put_wakes(wakes);
        }
    }

    /// Puts `found`, a task gated at a cap that a store kept a wake asked at `asked` on, off until it
    /// starts, or a day has passed since.
    pub(in crate::react) fn sleeps(&mut self, found: &Task, asked: Time) {
        let day = Time(asked.0.saturating_add(DAY.0));
        let next = if day > self.now { day } else { door::AWAITED };
        self.sleep(found, next);
    }

    /// Puts `found` off until `next`, or its own clock where that comes sooner.
    fn sleep(&mut self, found: &Task, next: Time) {
        let mut own = found.clone();
        task::parts_mut(&mut own).1.wakes.clear();
        let looked = Looked {
            brought: 0,
            over: Revision(0),
            next: keys::due(&own).map_or(next, |due| due.min(next)),
        };
        self.later.push((task::id(found).clone(), looked));
    }

    /// Returns what a pass that records nothing puts off, with when each is looked at next.
    #[must_use]
    pub fn later(&self) -> Vec<(Id, Looked)> {
        self.later.clone()
    }
}
