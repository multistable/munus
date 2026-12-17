// SPDX-License-Identifier: Apache-2.0
//! How a carry that stopped short of its end is settled: every way it stops is matched, and comes
//! to one of three ends, munus's end made by the front, the task forgotten as munus no longer holds
//! it, or the front's own end with the task given back; never to silence.

use std::time::Duration;

use cli::serve::Failure;
use serde_json::json;
use wire::ActName;

use super::super::Fronted;
use super::super::munus::{Missed, task_pair};
use super::{Become, Carried, end, forget};

/// Why a carry stopped short of its end, which [`super::carry`] settles as one of [`Carried`].
#[derive(Debug)]
pub(super) enum Halt {
    /// munus says the task is no longer held here.
    Gone,
    /// The front ends: what no wait mends, or a signal.
    FrontEnds,
    /// The agent no longer knows the task: it restarted, or forgot it.
    Forgotten,
    /// munus refused one of the front's acts, for this reason, with what it said.
    Refused(wire::Reason, String),
    /// A failure no other case foresees, in words for the log.
    Unforeseen(String),
}

impl From<String> for Halt {
    fn from(why: String) -> Self {
        Self::Unforeseen(why)
    }
}

/// What the sender is told where the agent no longer knows its task.
const FORGOTTEN: &str = "The agent no longer knows this task, and may have done part of it: send it again if doing it twice is safe.";

/// What the sender is told where the front could not carry its task, for a reason it does not
/// foresee.
const UNFORESEEN: &str = "The front could not carry this task to the agent, which may have done part of it: send it again if doing it twice is safe.";

/// What a carry that stopped short of its end comes to.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// munus no longer holds the task here: it is forgotten.
    Gone,
    /// The front ends, and gives the task back with what it holds.
    FrontEnds,
    /// The task is refused `failed` at munus, its sender told these words; the log told `why`
    /// where there is something to tell.
    Refuse(&'static str, Option<String>),
}

/// Returns what a carry that stopped on `halt` comes to, for `task`: every case matched, and a
/// failure no case foresees refused at munus with words its sender can act on, never silence.
fn next(task: &str, halt: Halt) -> Next {
    match halt {
        Halt::Gone => Next::Gone,
        Halt::FrontEnds => Next::FrontEnds,
        Halt::Refused(reason, _) if no_longer_held(reason) => Next::Gone,
        Halt::Forgotten => Next::Refuse(FORGOTTEN, None),
        Halt::Refused(reason, said) => Next::Refuse(
            UNFORESEEN,
            Some(format!(
                "{task}: munus refused an act: {} {said}",
                super::super::word(reason)
            )),
        ),
        Halt::Unforeseen(why) => Next::Refuse(UNFORESEEN, Some(format!("{task}: {why}"))),
    }
}

/// Settles `task`, whose carry stopped on `halt`, as one of [`Carried`], as [`next`] says. A
/// refusal munus does not take either gives the task back to munus, so that it waits for a holder
/// again rather than sit here with nobody acting on it.
pub(super) async fn settled(front: &Fronted, task: String, halt: Halt) -> Carried {
    let words = match next(&task, halt) {
        Next::Gone => return gone(front, &task),
        Next::FrontEnds => return Carried::FrontEnds(task),
        Next::Refuse(words, why) => {
            if let Some(why) = why {
                front.fail(Failure::Fault, &why);
            }
            words
        }
    };
    if let Some(sent) = front.state.kept().tasks.get(&task) {
        front.agent.cancel(&sent.task).await.ok();
    }
    let refusal = Become::Refuses("failed", Some(json!(words)));
    let refused = match end(front, &task, refusal).await {
        Ok(()) => return Carried::Ended,
        Err(halt) => next(&task, halt),
    };
    match refused {
        Next::Gone => gone(front, &task),
        Next::FrontEnds => Carried::FrontEnds(task),
        Next::Refuse(..) => given_back(front, task).await,
    }
}

/// Gives `task` back to munus, which took not its refusal: the release is made until munus takes
/// it, says the task is no longer held here, or the front ends, which gives it back with what it
/// holds; between, a pause from a second to thirty, as for anything out of reach, said once.
async fn given_back(front: &Fronted, task: String) -> Carried {
    front.fail(
        Failure::Fault,
        &format!("{task}: munus took not its refusal; the front gives it back"),
    );
    let id = front.decided(&task, "release");
    let mut pause = Duration::from_secs(1);
    loop {
        let made = (front.munus)
            .act((ActName::Release, &id), vec![task_pair(&task)], None)
            .await;
        match released(&made) {
            Release::Taken => {
                front.given(&task);
                return gone(front, &task);
            }
            Release::Gone => return gone(front, &task),
            Release::Ends => {
                if let Err(Missed::Ended(refusal)) = made {
                    front.end(refusal);
                }
                return Carried::FrontEnds(task);
            }
            Release::Again => {
                if front.paused(pause).await.is_err() {
                    return Carried::FrontEnds(task);
                }
                pause = (pause * 2).min(Duration::from_secs(30));
            }
        }
    }
}

/// What a release came to.
#[derive(Debug, PartialEq, Eq)]
enum Release {
    /// munus took it: the task waits for a holder again.
    Taken,
    /// munus no longer holds the task here.
    Gone,
    /// What no wait mends: the front ends, and gives the task back with what it holds.
    Ends,
    /// Anything else: out of reach, or a refusal no case foresees; made again after a pause, so
    /// that the task is never left with nobody acting on it.
    Again,
}

/// Returns what the release `made` came to.
fn released<T>(made: &Result<T, Missed>) -> Release {
    match made {
        Ok(_) => Release::Taken,
        Err(Missed::Refused(reason, _)) if no_longer_held(*reason) => Release::Gone,
        Err(Missed::Ended(_)) => Release::Ends,
        Err(Missed::Refused(..) | Missed::Later(_) | Missed::Unmade(_)) => Release::Again,
    }
}

/// Forgets `task`, which munus no longer holds here.
fn gone(front: &Fronted, task: &str) -> Carried {
    let _forgotten = forget(front, task);
    Carried::Gone
}

/// Whether munus refusing an act for `reason` says the task is no longer held here: it ended, or
/// another holds it, or it is no more.
pub(super) const fn no_longer_held(reason: wire::Reason) -> bool {
    matches!(
        reason,
        wire::Reason::Closed
            | wire::Reason::NotHolder
            | wire::Reason::NotCustodian
            | wire::Reason::NoSuchFact
    )
}

#[cfg(test)]
mod tests {
    use wire::Reason;

    use super::{FORGOTTEN, Halt, Next, UNFORESEEN, next};

    /// Every way a carry stops short comes to one of three ends, and none to silence: what munus
    /// no longer holds is forgotten; what ends the front goes back with it; what the agent forgot,
    /// an act munus refuses for another reason, and a failure no case foresees are refused at
    /// munus with words the sender can act on.
    ///
    /// Scenario: `t1` stopped on each of: gone; the front ending; munus refusing an act `closed`,
    /// `not_holder`, then `malformed`; the agent forgetting it; and a failure in words.
    ///
    /// Expected behavior:
    /// - gone, `closed` and `not_holder` are forgotten; the front's end goes back;
    /// - the agent's forgetting is refused with the words that say so, nothing to log;
    /// - `malformed` and the failure are refused with the words for what no case foresees, each
    ///   with a line for the log naming `t1`.
    #[test]
    fn every_stop_short_of_an_end_comes_to_one_of_three_ends() {
        let refused = |reason| Halt::Refused(reason, String::new());

        let gone = [
            next("t1", Halt::Gone),
            next("t1", refused(Reason::Closed)),
            next("t1", refused(Reason::NotHolder)),
        ];
        let ends = next("t1", Halt::FrontEnds);
        let forgotten = next("t1", Halt::Forgotten);
        let unforeseen = [
            next("t1", refused(Reason::Malformed)),
            next(
                "t1",
                Halt::Unforeseen("its message could not be read".to_owned()),
            ),
        ];

        assert_eq!(gone, [Next::Gone, Next::Gone, Next::Gone]);
        assert_eq!(ends, Next::FrontEnds);
        assert_eq!(forgotten, Next::Refuse(FORGOTTEN, None));
        for refusal in unforeseen {
            let Next::Refuse(words, Some(why)) = refusal else {
                panic!("{refusal:?}");
            };
            assert_eq!(words, UNFORESEEN);
            assert!(why.starts_with("t1: "), "{why}");
        }
    }

    /// A release munus refuses for a reason that does not say the task is gone is made again,
    /// never taken as the task's end: no refusal of munus's leaves a task with nobody on it.
    ///
    /// Scenario: a release taken; refused `not_holder`; refused `malformed`; out of reach; and
    /// what ends the front.
    ///
    /// Expected behavior:
    /// - taken, gone, again, again, ends.
    #[test]
    fn a_release_munus_refuses_for_another_reason_is_made_again() {
        use super::super::super::munus::Missed;
        use super::{Release, released};

        let came = [
            released(&Ok::<(), Missed>(())),
            released::<()>(&Err(Missed::Refused(Reason::NotHolder, String::new()))),
            released::<()>(&Err(Missed::Refused(Reason::Malformed, String::new()))),
            released::<()>(&Err(Missed::Later(std::time::Duration::ZERO))),
            released::<()>(&Err(Missed::Ended(Box::new(
                wire::Refusal::unauthenticated(),
            )))),
        ];

        assert_eq!(
            came,
            [
                Release::Taken,
                Release::Gone,
                Release::Again,
                Release::Again,
                Release::Ends
            ]
        );
    }
}
