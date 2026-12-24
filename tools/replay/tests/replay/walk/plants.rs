// SPDX-License-Identifier: Apache-2.0
//! Faults planted in a recorded walk: in the answers the kernel's decider is given at one step,
//! and in the state one step leaves, each found at the step it is made.

use kernel::shape::envelope::{End, Envelope};
use kernel::shape::ledger::{Fact, Name, Time};
use kernel::shape::task::Task;
use replay::names::Mismatch;
use replay::replay::Replayed;
use serde_json::Value;

use crate::walk::{Planted, judge, laws, recorded};

/// Hides every task from the space, as a store that forgot them would answer.
fn forget_tasks(space: &mut replay::kernel::Kernel) {
    space
        .state
        .facts
        .retain(|_, fact| !matches!(fact, Fact::Task(_)));
}

/// Makes the role `agent` one whose seats are not keys.
fn agent_not_keys(space: &mut replay::kernel::Kernel) {
    if let Some(role) = space.state.roles.get_mut(&Name("agent".to_owned())) {
        role.keys = false;
    }
}

/// Moves the deadline of every task on by one second.
fn later_deadline(space: &mut replay::kernel::Kernel) {
    for fact in space.state.facts.values_mut() {
        if let Fact::Task(task) = fact {
            for end in &mut envelope(task).lifetime.ends {
                if let End::Deadline(time) = end {
                    *time = Time(time.0.saturating_add(1));
                }
            }
        }
    }
}

/// A task's envelope, to change.
fn envelope(task: &mut Task) -> &mut Envelope {
    match task {
        Task::Gated(gated) => &mut gated.envelope,
        Task::Waiting(waiting) => &mut waiting.envelope,
        Task::Taken(taken) => &mut taken.envelope,
        Task::Working(working) => &mut working.envelope,
        Task::Closed(closed) => &mut closed.envelope,
    }
}

/// The recorded walk of `seed` cut to its first `steps` steps, each with no read stated: what
/// its answers alone show.
fn answers_only(seed: u64, steps: usize) -> replay::form::Vector {
    let mut vector = recorded(seed);
    vector.steps.truncate(steps);
    for step in &mut vector.steps {
        step.expect
            .insert("reads".to_owned(), Value::Array(Vec::new()));
    }
    vector
}

/// A wrong answer given to the kernel at one step stops the walk at that step, with the
/// observation and both answers.
///
/// Scenario: the walk recorded with the seed 15, whose step 49 is p3's send of `c` to
/// `agent/k1`, which the model refuses `repeat` since p3 sent it at step 17 (§6.7); at that
/// step alone, the kernel is answered from a space that has forgotten every task, as a store
/// that lost them would answer, so the repeats guard counts nothing.
///
/// Expected behavior:
/// - the walk fails at its line 50, step 49's outcome: the model observed `refused`, and the
///   kernel gave `admitted`.
#[test]
fn a_wrong_answer_given_to_the_kernel_stops_the_walk_at_its_step_with_both_answers() {
    assert_eq!(
        judge(
            Planted::answers(49, forget_tasks),
            laws::all(),
            &recorded(15)
        ),
        Replayed::Failed {
            line: 50,
            mismatch: Mismatch {
                at: "step 49 outcome".to_owned(),
                why: "expected \"refused\", got \"admitted\"".to_owned(),
            },
        }
    );
}

/// A fault planted in the kernel's state that no answer and no read shows for six steps is
/// found at the step it is made, by the fold of the verdicts.
///
/// Scenario: the walk recorded with the seed 15, whose step 1 declares `agent`, whose seats are
/// keys, and whose first take of an agent's seat in a principal's own name is step 8; the state
/// step 1 leaves is planted with `agent` as a role whose seats are not keys, which no read of the
/// kit shows (§3.1, §13).
///
/// Expected behavior:
/// - with the kernel's state read after every step, the walk fails at its line 2, step 1's state:
///   its roles are not the fold of its verdicts from the start;
/// - with no read and no state read, the walk's answers first differ at step 8, seven steps
///   later: the model admits the take, and the kernel refuses it.
#[test]
fn a_fault_in_the_state_that_nothing_shows_is_found_at_its_step_by_the_fold() {
    let found = judge(
        Planted::state(1, agent_not_keys),
        laws::all(),
        &recorded(15),
    );
    let shown = replay::replay::vector(
        &mut Planted::state(1, agent_not_keys),
        &answers_only(15, 60),
    );

    assert_eq!(
        found,
        Replayed::Failed {
            line: 2,
            mismatch: Mismatch {
                at: "step 1 state".to_owned(),
                why: "the kernel's state is not the fold of its verdicts from the start: its roles differ".to_owned(),
            },
        }
    );
    assert_eq!(
        shown,
        Replayed::Failed {
            line: 9,
            mismatch: Mismatch {
                at: "step 8 outcome".to_owned(),
                why: "expected \"admitted\", got \"refused\"".to_owned(),
            },
        }
    );
}

/// A fault planted in a task that no answer shows for three steps is found at the step it is
/// made, by the standing read of the task.
///
/// Scenario: the walk recorded with the seed 2, whose step 40 is p3's send to `agent/k1`, which
/// opens `@task1`, the walk's first task, with the deadline of fourteen days, read at that step;
/// the state step 40 leaves is planted with that deadline a second later, and steps 41 to 43 are a
/// backup, a cancel refused and a take that read nothing of it (§4.2, §9, §13).
///
/// Expected behavior:
/// - with the standing reads, the walk fails at its line 41, step 40's read of `@task1`, whose
///   deadline the model gives as 1210331 and the kernel as 1210332;
/// - with no read, the walk's first 43 steps pass.
#[test]
fn a_fault_in_a_task_that_no_answer_shows_is_found_at_its_step_by_its_standing_read() {
    let found = judge(
        Planted::state(40, later_deadline),
        laws::all(),
        &recorded(2),
    );
    let shown = replay::replay::vector(
        &mut Planted::state(40, later_deadline),
        &answers_only(2, 43),
    );

    assert_eq!(
        found,
        Replayed::Failed {
            line: 41,
            mismatch: Mismatch {
                at: "step 40 read {\"task\": \"@task1\"}.deadline".to_owned(),
                why: "expected 1210331, got 1210332".to_owned(),
            },
        }
    );
    assert_eq!(shown, Replayed::Passed { steps: 43 });
}
