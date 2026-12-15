// SPDX-License-Identifier: Apache-2.0
//! The journey `a-question-shown-and-answered`: a sender asks a recipient a question with a
//! fifteen-minute deadline; the recipient's runtime takes the task and pulls it into a turn, which
//! shows it; nothing has ended while it is shown; the recipient answers, and the sender is served
//! the ending, completed by the answer, once, and reads what the answer says.
//!
//! Under a fault, the fault is armed for the pull's keep, and armed again for the answer's
//! commit, and the runtime makes each again. A pull made again finds the turn its lost keep kept,
//! or keeps it now, and the turn has fetched the task once either way. An answer made again under
//! its id is answered as done: where its answer was lost after the write, the sender has been
//! served the ending already, and where the write failed, nothing has ended until it is made
//! again; either way the sender is served the ending once. Only the implementation can answer the
//! read in between. A second answer to a task that has ended is recorded as late and serves the
//! sender nothing, so no read here tells an answer made again under its id from one made under a
//! new id: the journey holds no invariant of ids.

use crate::driver::{Agent, Completion, Driver, Ending, Fault, Shown, Task};
use crate::invariant::Invariant;
use crate::journey::{ANSWERED_OVER, Came, Journey, Under, done, fell, held, sent, served, shown};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-question-shown-and-answered",
    says: "A sender asks a recipient with a fifteen-minute deadline; the recipient's runtime takes the task and pulls it into a turn, which shows it once; nothing has ended while it is shown; the recipient answers, and the sender is served the ending, completed by the answer, once, and reads what it says. Under a fault, the pull's keep and then the answer's commit meet it, and each is made again, the answer under its id.",
    holds: &[
        Invariant::ShownBeforeDone,
        Invariant::EndingsReachTheSender,
        Invariant::NothingLost,
    ],
    under: &[
        Under::Nothing,
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ],
    restarts: false,
    run,
};

/// How long the question may stay open, in seconds: fifteen minutes.
const WITHIN: u64 = 900;

/// What the sender asks.
const ASKS: &str = "which branch?";

/// The recipient's turn.
const TURN: &str = "work";

/// The id the recipient's client makes for its answer.
const ANSWER: &str = "bo-1";

/// What the recipient answers.
const SAYS: &str = "on main";

/// Runs the journey through `driver`, under `under`.
fn run(driver: &mut dyn Driver, under: Under) -> Came {
    held(asked(driver, under))
}

/// The question asked, shown and answered: each `?` ends the run where a step did not come as
/// expected.
fn asked(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let (ana, bo, task) = sent(driver, ASKS, WITHIN)?;
    done("take", driver.take(&bo, &task))?;
    pulled(driver, &bo, &task, under)?;
    served("read while shown", driver.endings(&ana, &task), &[])?;
    answered(driver, (&ana, &bo), &task, under)?;
    served(
        "read after the answer",
        driver.endings(&ana, &task),
        &[Ending::Completed(Completion::Answer)],
    )?;
    let step = "read what the answer says";
    let said = done(step, driver.answer_read(&ana, &task))?;
    if said.as_deref() == Some(SAYS) {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("the sender read {said:?} where {SAYS:?} was due"),
        })
    }
}

/// Pulls the task into the recipient's turn, under `under`, and holds that the turn shows it alone,
/// once, with what the sender asked: at once where no fault is armed, and after the pull is made again where the
/// armed fault met its keep.
fn pulled(driver: &mut dyn Driver, bo: &Agent, task: &Task, under: Under) -> Result<(), Came> {
    let fetch = core::slice::from_ref(task);
    let due = [Shown::saying(task, ASKS)];
    match under {
        Under::Nothing => shown("pull", driver.pull(bo, TURN, fetch), &due),
        Under::Fault(fault) => {
            done("arm the fault for the pull", driver.arm(fault))?;
            let pull = driver.pull(bo, TURN, fetch);
            fell(
                "pull under the fault",
                pull,
                || Ok(ANSWERED_OVER.to_owned()),
            )?;
            shown("pull again", driver.pull(bo, TURN, fetch), &due)
        }
    }
}

/// Answers the task as the recipient, under `under`: at once where no fault is armed; else made
/// under the armed fault, the sender's read in between holding the ending where the write landed
/// and none where it failed, then made again under its id.
fn answered(
    driver: &mut dyn Driver,
    (ana, bo): (&Agent, &Agent),
    task: &Task,
    under: Under,
) -> Result<(), Came> {
    match under {
        Under::Nothing => done("answer", driver.answer(bo, task, ANSWER, SAYS)),
        Under::Fault(fault) => {
            done("arm the fault for the answer", driver.arm(fault))?;
            let answer = driver.answer(bo, task, ANSWER, SAYS);
            fell("answer under the fault", answer, || {
                Ok(ANSWERED_OVER.to_owned())
            })?;
            let landed: &[Ending] = match fault {
                Fault::LoseTheNextAnswer => &[Ending::Completed(Completion::Answer)],
                Fault::FailTheNextCommit => &[],
            };
            served(
                "read after the answer under the fault",
                driver.endings(ana, task),
                landed,
            )?;
            done("answer again", driver.answer(bo, task, ANSWER, SAYS))
        }
    }
}
