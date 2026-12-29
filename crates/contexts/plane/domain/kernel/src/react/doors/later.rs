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
use crate::shape::task::{Granted, Task, Wake};

/// A wake a store kept on its task: the task, what names it and its grant.
pub(in crate::react) type Older = (Task, Id, Granted);

impl Rung {
    /// Puts what is owed of wakes at an address off until its next time, where a door or a card had
    /// `brought` it, with the tasks of `older`, what a store kept there on its tasks, each no later
    /// than its own clock says.
    pub(in crate::react) fn put_off(&mut self, mut wakes: Wakes, brought: u32, older: &[Older]) {
        for (found, of, _) in older {
            self.sleep(found, of, wakes.next);
        }
        if !older.is_empty() {
            self.older.push((wakes.clone(), older.to_vec()));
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

    /// Returns what the pass holds where it records anything: what it put off that a store kept on its
    /// tasks is kept by its address from then on, since a task it moved no longer says when to look.
    pub(in crate::react) fn kept(mut self) -> Self {
        for (wakes, older) in core::mem::take(&mut self.older) {
            self.handed_over(&older);
            self.put_wakes(wakes);
        }
        self
    }

    /// Ends each of `older` on its task: its address keeps what is owed there from then on.
    pub(in crate::react) fn handed_over(&mut self, older: &[Older]) {
        for (found, of, _) in older {
            let mut found = self.task(task::id(found)).unwrap_or(found).clone();
            ended(&mut found, of);
            self.moved(found);
        }
    }

    /// Puts the wake `of`, asked at `asked`, that a store kept on `found`, a task gated at a cap, off until
    /// the task starts, or a day has passed since.
    pub(in crate::react) fn sleeps(&mut self, found: &Task, of: &Id, asked: Time) {
        let day = Time(asked.0.saturating_add(DAY.0));
        let next = if day > self.now { day } else { door::AWAITED };
        self.sleep(found, of, next);
    }

    /// Puts the wake `of` that a store kept on `found` off until `next`.
    fn sleep(&mut self, found: &Task, of: &Id, next: Time) {
        let id = task::id(found).clone();
        let (own, soonest) = self.asleep.entry(id).or_insert((found.clone(), next));
        ended(own, of);
        *soonest = next.min(*soonest);
    }

    /// Returns what a pass that records nothing puts off, with when each is looked at next: a task once,
    /// at the soonest of what was put off of it and its own clock without that, and not at all where that
    /// has come, since the task stays due as it was.
    #[must_use]
    pub fn later(&self) -> Vec<(Id, Looked)> {
        let tasks = (self.asleep.iter()).map(|(id, (own, next))| {
            let looked = Looked {
                brought: 0,
                over: Revision(0),
                next: keys::due(own).map_or(*next, |due| due.min(*next)),
            };
            (id.clone(), looked)
        });
        (self.later.iter().cloned())
            .chain(tasks.filter(|(_, looked)| looked.next > self.now))
            .collect()
    }
}

/// Ends on `found` the wake `of` that a store kept there.
fn ended(found: &mut Task, of: &Id) {
    for arrival in &mut task::parts_mut(found).1.wakes {
        if arrival.of == *of {
            arrival.wake = Wake::Ended;
        }
    }
}
