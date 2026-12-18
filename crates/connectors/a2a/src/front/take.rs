// SPDX-License-Identifier: Apache-2.0
//! A take of a task at the seat, asked again under its one id until munus says, so that a take
//! munus made and could not answer is never left with nobody on it; and each pass over the tasks
//! that wait there.

use std::sync::Arc;
use std::time::Duration;

use wire::ActName;

use super::held::Held;
use super::munus::{Missed, task_pair};
use super::{Fronted, launch};

/// How long a pass that took nothing waits before the next: the seat's wait is answered at once
/// while a task waits there, one the front may not take among them.
const BETWEEN: Duration = Duration::from_secs(1);

/// What a take came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Took {
    /// munus took it for the seat: the task is the front's to carry.
    Taken,
    /// munus refused it: as ended, as another holder's, or as one the seat holds already, which
    /// munus answers `not_built`, a carry and the seat's wait having asked for it at once.
    NotOurs,
    /// The front stopped before munus said: what the take may have done is given back with the
    /// rest the front holds.
    Unknown,
}

/// Takes each of `tasks`, which wait at the seat, while fewer than the front's bound are `held`, and
/// carries each it took. One it carries already waits at munus again, released there or its hold
/// ended: it is taken again under the carry it has, which goes on with the same task at the agent,
/// or is followed by another where it stopped as lost meanwhile ([`Held::retook`]). A pass that took
/// nothing waits a moment, so that no task it may not take makes it spin.
pub(super) async fn pass(front: &Arc<Fronted>, held: &Held, tasks: Vec<String>) {
    let mut taken = false;
    for task in tasks {
        let carried = held.has(&task);
        // A stop takes nothing more: what it holds is given back as it stands.
        if front.stopping() {
            return;
        }
        if !carried && held.full(front.start.at_once) {
            continue;
        }
        // The task counts against the bound while its take is unknown, so that nothing is taken
        // past it. One carried is counted already, and added again only where its take is unknown.
        if !carried {
            held.add(&task);
        }
        match took(front, &task).await {
            Took::Taken => {
                taken = true;
                // One whose carry left as it was taken has nobody on it: it is carried anew.
                if !(carried && held.retook(&task)) {
                    launch(front, held, task);
                }
            }
            Took::NotOurs if carried => {}
            Took::NotOurs => held.remove(&task),
            // Left among those held: the stop that follows gives it back.
            Took::Unknown => held.add(&task),
        }
    }
    if !taken {
        let _stopped = front.paused(BETWEEN).await;
    }
}

/// Takes `task` at the seat. A take whose answer never came, munus having committed it or not, is
/// asked again under the same id, a pause between as for anything out of reach, until munus
/// says: so a take munus made and could not answer is never left with nobody on it.
pub(super) async fn took(front: &Fronted, task: &str) -> Took {
    let id = front.decided(task, "take");
    let mut tries = 0_u32;
    loop {
        // What a stopping front gives back, no carry still running takes again.
        if front.stopping() {
            return Took::Unknown;
        }
        let made = (front.munus)
            .act((ActName::Take, &id), vec![task_pair(task)], None)
            .await;
        match taking(&made) {
            Took::Taken => return Took::Taken,
            Took::NotOurs => return Took::NotOurs,
            Took::Unknown => {
                if let Err(Missed::Ended(refusal)) = made {
                    front.end(refusal);
                    return Took::Unknown;
                }
                let asked = match made {
                    Err(Missed::Later(pause)) => pause,
                    _ => Duration::from_secs(1),
                };
                if let Some(backed) = paced(tries)
                    && front.away(asked, backed).await.is_err()
                {
                    return Took::Unknown;
                }
                tries = tries.saturating_add(1);
            }
        }
    }
}

/// Returns how the take is asked again after `tries` came to no answer: at once after the first,
/// since its client has already tried for its time on a refused connection; then after the pause
/// of anything out of reach, from a second, twice as long each time, thirty at most, counted from
/// the number this returns.
const fn paced(tries: u32) -> Option<u32> {
    match tries {
        0 => None,
        _ => Some(tries),
    }
}

/// Returns what one attempt of a take, `made`, says: taken, not the front's, or not known yet,
/// which a take that came to no answer, or what ends the front, is.
fn taking<T>(made: &Result<T, Missed>) -> Took {
    match made {
        Ok(_) => Took::Taken,
        Err(Missed::Refused(..)) => Took::NotOurs,
        Err(Missed::Later(_) | Missed::Unmade(_) | Missed::Ended(_)) => Took::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::munus::Missed;
    use super::{Took, paced, taking};

    /// A take with no answer is asked again at once the first time, its client having tried for
    /// its own time already, and then after the pause of anything out of reach, from its first
    /// step.
    ///
    /// Scenario: the pacing after one, two and three tries that came to no answer.
    ///
    /// Expected behavior:
    /// - at once; then the pause's first step; then its second.
    #[test]
    fn a_take_with_no_answer_is_asked_again_at_once_then_after_a_pause() {
        assert_eq!([paced(0), paced(1), paced(2)], [None, Some(1), Some(2)]);
    }

    /// A take is the front's only once munus said so, never the front's where munus refused it,
    /// and not known where no answer came: then it is asked again, never taken as not taken.
    ///
    /// Scenario: a take answered; refused `not_holder`; refused `not_built`, as one the seat holds
    /// already is; with no answer; with the front's session not made; and where munus refused the
    /// front's credential.
    ///
    /// Expected behavior:
    /// - taken; not the front's to launch, twice; unknown, unknown, unknown.
    #[test]
    fn a_take_with_no_answer_is_not_known_and_asked_again() {
        let held = wire::Text::new("a take of a task its taker holds already").unwrap();
        let came = [
            taking(&Ok::<(), Missed>(())),
            taking::<()>(&Err(Missed::Refused(Box::new(wire::Refusal::not_holder())))),
            taking::<()>(&Err(Missed::Refused(Box::new(wire::Refusal::not_built(
                &held,
            ))))),
            taking::<()>(&Err(Missed::Later(Duration::ZERO))),
            taking::<()>(&Err(Missed::Unmade(String::new()))),
            taking::<()>(&Err(Missed::Ended(Box::new(
                wire::Refusal::unauthenticated(),
            )))),
        ];

        assert_eq!(
            came,
            [
                Took::Taken,
                Took::NotOurs,
                Took::NotOurs,
                Took::Unknown,
                Took::Unknown,
                Took::Unknown
            ]
        );
    }
}
