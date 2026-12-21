// SPDX-License-Identifier: Apache-2.0
//! A take of a task at the seat, asked again under its one id until munus says, so that a take
//! munus made and could not answer is never left with nobody on it.

use std::time::Duration;

use wire::ActName;

use super::Fronted;
use super::munus::{Away, Missed, task_pair};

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
                let (asked, why) = match made {
                    Err(Missed::Later(pause, why)) => (pause, why),
                    _ => (Duration::from_secs(1), Away::Unreached),
                };
                if let Some(backed) = paced(tries)
                    && front.away(asked, backed, why).await.is_err()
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
        Err(Missed::Later(..) | Missed::Unmade(_) | Missed::Ended(_)) => Took::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::munus::{Away, Missed};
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
            taking::<()>(&Err(Missed::Later(Duration::ZERO, Away::Unreached))),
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
