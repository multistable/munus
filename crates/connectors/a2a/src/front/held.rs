// SPDX-License-Identifier: Apache-2.0
//! The tasks the front holds at the agent, each with its carry: counted against the front's bound,
//! given back by a stop, and, where a seat pass took one again at munus while its carry stopped as
//! lost, carried again, so that no task the seat holds is left with nobody on it.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

use super::carry::Carried;
use super::give::carried_out;

/// The tasks the front holds at the agent, and what is told as one leaves them.
#[derive(Clone, Default)]
pub(super) struct Held {
    /// The tasks.
    pub(super) tasks: Arc<Mutex<Tasks>>,
    /// Told as one leaves.
    pub(super) room: Arc<Notify>,
}

/// The tasks held, and those a seat pass took again at munus since their carry began.
#[derive(Default)]
pub(super) struct Tasks {
    /// The tasks.
    pub(super) held: BTreeSet<String>,
    /// Those of them a seat pass took again.
    retaken: BTreeSet<String>,
}

impl Held {
    /// Whether `task` is among them.
    pub(super) fn has(&self, task: &str) -> bool {
        self.tasks
            .lock()
            .is_ok_and(|tasks| tasks.held.contains(task))
    }

    /// Whether they are as many as `at_once`, or more.
    pub(super) fn full(&self, at_once: u16) -> bool {
        self.tasks.lock().map_or_default(|tasks| tasks.held.len()) >= usize::from(at_once)
    }

    /// Adds `task`.
    pub(super) fn add(&self, task: &str) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.held.insert(task.to_owned());
        }
    }

    /// Takes `task` out.
    pub(super) fn remove(&self, task: &str) {
        if let Ok(mut tasks) = self.tasks.lock() {
            tasks.held.remove(task);
        }
    }

    /// Notes that a seat pass took `task` again at munus, and returns whether its carry still
    /// holds it, as [`Tasks::retook`] says.
    pub(super) fn retook(&self, task: &str) -> bool {
        self.tasks.lock().is_ok_and(|mut tasks| tasks.retook(task))
    }

    /// Leaves `task` among them as its carry came out, `carried`, and returns whether it is carried
    /// again, as [`Tasks::out`] says.
    pub(super) fn out(&self, task: &str, carried: Carried) -> bool {
        self.tasks
            .lock()
            .is_ok_and(|mut tasks| tasks.out(task, carried))
    }
}

impl Tasks {
    /// Notes that a seat pass took `task` again at munus, and returns whether a carry still holds
    /// it: one that goes on with it, or, where it stops as lost, is followed by another
    /// ([`Tasks::out`]). Where none does, its carry having left as the take was made, the pass
    /// carries it.
    fn retook(&mut self, task: &str) -> bool {
        let held = self.held.contains(task);
        if held {
            // Never cleared early: one carry too many costs a read, one too few loses the task.
            self.retaken.insert(task.to_owned());
        }
        held
    }

    /// Leaves `task` among them as its carry came out, `carried`, and returns whether it is carried
    /// again: where the carry stopped as lost after a seat pass took the task again, which it would
    /// then leave held at munus by nobody.
    fn out(&mut self, task: &str, carried: Carried) -> bool {
        let retaken = self.retaken.remove(task);
        if retaken && carried == Carried::Lost {
            return true;
        }
        carried_out(&mut self.held, task, carried);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::carry::Carried;
    use super::Tasks;

    /// Returns the tasks `names` names, held, none taken again.
    fn held(names: &[&str]) -> Tasks {
        let mut tasks = Tasks::default();
        tasks
            .held
            .extend(names.iter().map(|name| (*name).to_owned()));
        tasks
    }

    /// A task a seat pass took again while its carry ran is carried again where that carry stops as
    /// lost, once; and leaves where its carry ends otherwise.
    ///
    /// Scenario: `t1` and `t2` held, each taken again by a pass; `t1`'s carry stops as lost, then
    /// its next stops as lost too; `t2`'s ends.
    ///
    /// Expected behavior:
    /// - each take finds a carry that holds the task;
    /// - `t1` is carried again after its first carry, not after its second; `t2` is not;
    /// - nothing is held after.
    #[test]
    fn a_task_taken_again_as_its_carry_stops_as_lost_is_carried_again() {
        let mut tasks = held(&["t1", "t2"]);

        let took = [tasks.retook("t1"), tasks.retook("t2")];
        let first = tasks.out("t1", Carried::Lost);
        let ended = tasks.out("t2", Carried::Ended);
        let second = tasks.out("t1", Carried::Lost);

        assert_eq!(took, [true, true]);
        assert_eq!([first, ended, second], [true, false, false]);
        assert!(tasks.held.is_empty(), "{:?}", tasks.held);
    }

    /// A take that comes once the task's carry has left finds no carry: the pass carries it.
    ///
    /// Scenario: `t1` held; its carry stops as lost, no pass having taken it again; then a pass takes
    /// it again.
    ///
    /// Expected behavior:
    /// - the carry is not followed by another, and `t1` leaves;
    /// - the take finds no carry that holds it.
    #[test]
    fn a_take_after_the_carry_left_finds_none() {
        let mut tasks = held(&["t1"]);

        let again = tasks.out("t1", Carried::Lost);
        let took = tasks.retook("t1");

        assert!(!again);
        assert!(!took);
        assert!(tasks.held.is_empty(), "{:?}", tasks.held);
    }
}
