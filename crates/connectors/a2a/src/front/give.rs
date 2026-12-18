// SPDX-License-Identifier: Apache-2.0
//! What a stopping front gives back to munus: which tasks it still holds, chosen by how it stops,
//! each release answered before the next, within a time in all, and what it could not give back
//! named in the log.

use std::collections::BTreeSet;
use std::time::Duration;

use cli::serve::Failure;
use wire::ActName;

use super::Fronted;
use super::carry::Carried;
use super::munus::task_pair;
use super::state;

/// How long a stop gives back what it holds: past it, munus gives back each task not reached when
/// the seat's hold ends, and the log names them.
pub(super) const RELEASE_WITHIN: Duration = Duration::from_secs(3);

/// Leaves `task` among `held` as its carry came out, `carried`: a task munus has its end of, or
/// no longer holds here, leaves; one whose carry ended the front stays, so that the stop that
/// follows gives it back. The carry's end is set before the stop is sent, and this runs after it,
/// so no order of the two loses the task.
pub(super) fn carried_out(held: &mut BTreeSet<String>, task: &str, carried: Carried) {
    match carried {
        Carried::Ended | Carried::Gone | Carried::Lost | Carried::Left => {
            held.remove(task);
        }
        Carried::FrontEnds => {}
    }
}

/// Returns the tasks among `held` a stop gives back, as `given` says: those `kept`, the state
/// file, does not name, taken and never sent on to the agent, so that another runtime may take
/// them; every one, where the front ends on what no wait mends, so that none sits at it to its
/// deadline; or none, where the seat is no longer its own.
pub(super) fn chosen(held: &BTreeSet<String>, kept: &state::Kept, given: Given) -> Vec<String> {
    (held.iter())
        .filter(|task| match given {
            Given::Every => true,
            Given::Unsent => !kept.tasks.contains_key(*task),
            Given::Nothing => false,
        })
        .cloned()
        .collect()
}

/// Gives back `tasks` to munus, each release answered before the next, within [`RELEASE_WITHIN`] in all.
/// One sent on to the agent stays in the state file, so that a later start that takes it again goes
/// on with the same task there. One munus refuses or leaves unanswered, and each not reached in
/// time, is named in the log: munus gives it back when the seat's hold ends.
pub(super) async fn give_back(front: &Fronted, tasks: Vec<String>) {
    let released = |task: String| async move {
        let id = front.decided(&task, "release");
        let made = (front.munus)
            .act((ActName::Release, &id), vec![task_pair(&task)], None)
            .await;
        made.is_ok()
    };
    let (refused, unreached) = released_within(tasks, released).await;
    for task in refused {
        front.fail(
            Failure::Unsure,
            &format!("{task}: not given back; munus gives it back when the seat's hold ends"),
        );
    }
    if !unreached.is_empty() {
        front.fail(
            Failure::Unsure,
            &format!(
                "not given back before the release time ran out: {}; munus gives each back when \
                 the seat's hold ends",
                unreached.join(", ")
            ),
        );
    }
}

/// Releases `tasks` one after another by `release`, which says whether munus took the release,
/// within [`RELEASE_WITHIN`] in all. Returns those whose release munus did not take, and those not reached
/// in time, in their order.
async fn released_within<F: Future<Output = bool>>(
    tasks: Vec<String>,
    release: impl Fn(String) -> F,
) -> (Vec<String>, Vec<String>) {
    let mut refused = Vec::new();
    let mut left = std::collections::VecDeque::from(tasks);
    let releasing = async {
        while let Some(task) = left.front().cloned() {
            if !release(task.clone()).await {
                refused.push(task);
            }
            left.pop_front();
        }
    };
    let _in_time = tokio::time::timeout(RELEASE_WITHIN, releasing).await;
    (refused, left.into_iter().collect())
}

/// What a stop gives back of the tasks the front holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Given {
    /// Those never sent on to the agent: a signal's stop.
    Unsent,
    /// Every one: an end on what no wait mends.
    Every,
    /// None: an end since the seat is no longer the front's, which munus gave back with it.
    Nothing,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::time::Duration;

    use super::super::carry::Carried;
    use super::super::state::{Kept, Sent};
    use super::{Given, RELEASE_WITHIN, carried_out, chosen, released_within};

    /// The tasks `names` names.
    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    /// A task whose carry ended the front stays among those held, so that the stop gives it back,
    /// however the carry's return and the stop fall; one munus has its end of, or no longer holds,
    /// leaves.
    ///
    /// Scenario: `t1`, `t2`, `t3` and `t4` held; `t1`'s carry comes out ending the front, `t2`'s
    /// ended at munus, `t3`'s with its end munus's own, `t4`'s no longer held there.
    ///
    /// Expected behavior:
    /// - `t1` alone is held after.
    #[test]
    fn a_task_whose_carry_ends_the_front_stays_to_be_given_back() {
        let mut held = set(&["t1", "t2", "t3", "t4"]);

        carried_out(&mut held, "t1", Carried::FrontEnds);
        carried_out(&mut held, "t2", Carried::Ended);
        carried_out(&mut held, "t3", Carried::Gone);
        carried_out(&mut held, "t4", Carried::Lost);

        assert_eq!(held, set(&["t1"]));
    }

    /// An end on what no wait mends gives back every task held, those sent on to the agent among
    /// them; a signal's stop gives back those never sent on; a seat lost, none.
    ///
    /// Scenario: `t1` and `t2` held, `t1` sent on to the agent and kept in the state file.
    ///
    /// Expected behavior:
    /// - an end gives back `t1` and `t2`; a signal's stop `t2` alone; a seat lost nothing.
    #[test]
    fn an_end_gives_back_every_task_and_a_signal_those_never_sent() {
        let held = set(&["t1", "t2"]);
        let mut kept = Kept::default();
        kept.tasks.insert("t1".to_owned(), Sent::default());

        let ended = chosen(&held, &kept, Given::Every);
        let signalled = chosen(&held, &kept, Given::Unsent);
        let lost = chosen(&held, &kept, Given::Nothing);

        assert_eq!(ended, ["t1", "t2"]);
        assert_eq!(signalled, ["t2"]);
        assert!(lost.is_empty(), "{lost:?}");
    }

    /// Releases are given a time in all: those munus refused, and those not reached in it, are
    /// named, and a release that never answers holds the stop no longer than the time.
    ///
    /// Scenario: `t1`, `t2` and `t3` to give back; munus refuses `t1`'s release, and never answers
    /// `t2`'s.
    ///
    /// Expected behavior:
    /// - the call returns within half a second past the release time, `t1` refused, `t2` and `t3`
    ///   not reached.
    #[tokio::test]
    async fn releases_end_at_their_time_naming_what_they_did_not_reach() {
        let tasks = vec!["t1".to_owned(), "t2".to_owned(), "t3".to_owned()];
        let release = |task: String| async move {
            if task == "t2" {
                std::future::pending::<()>().await;
            }
            task != "t1"
        };

        let came = tokio::time::timeout(
            RELEASE_WITHIN + Duration::from_millis(500),
            released_within(tasks, release),
        )
        .await;

        let (refused, unreached) = came.expect("the releases outlasted their time");
        assert_eq!(refused, ["t1"]);
        assert_eq!(unreached, ["t2", "t3"]);
    }
}
