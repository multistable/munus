// SPDX-License-Identifier: Apache-2.0
//! The journey `a-session-taken-over`: a sender tells a recipient three things. The recipient's
//! session takes them, pulls them into one turn, which shows each with what was said, reports each
//! shown, and dies before it attends: it makes no more calls. A second
//! session starts at the same address, at once, with no lease to wait out, and finds all three
//! still waiting, and in its hands. It pulls the first and the last into a turn of its own, under
//! the name the first session gave its turn, is shown those two with what was said, and attends:
//! the sender is served the ending of each, completed by attention, once. The middle one, which
//! that turn left out, still waits for a turn that shows it.
//!
//! The rule it holds: whatever an attend ends was shown in the turn it ends. A cursor counts for
//! the task it names while the agent holds it, and outlives the session that reported it: here the
//! first session's cursors are what lets the second's attend end anything. So a pull that leaves
//! out what was reported shown shows the second session nothing, and an attend that ends whatever
//! was reported shown ends the middle one unseen.
//!
//! Under a fault, the fault is armed for the second session's pull, and the runtime pulls again
//! before it attends, as a runtime must: the lost pull may have fetched what its agent was never
//! shown. The pull made again shows the two, once each, whether the lost one was kept or not.

use crate::driver::{Agent, Completion, Driver, Ending, Fault, Said, Shown, Task};
use crate::invariant::Invariant;
use crate::journey::{
    ANSWERED_OVER, Came, Journey, Under, done, fell, held, sent, served, shown, waiting,
};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-session-taken-over",
    says: "A sender tells a recipient three things; the recipient's session takes them, is shown them in one turn, reports each shown, and dies before it attends; a second session starts at the same address and finds all three still waiting; its own turn pulls the first and the last, is shown both with what was said, and is attended, with no cursor of its own: the sender is served the ending of each, completed by attention, once, and the one the turn left out still waits. Under a fault, the second session's pull meets it, and is made again before the attend.",
    holds: &[
        Invariant::NothingLost,
        Invariant::ShownBeforeDone,
        Invariant::EndingsReachTheSender,
    ],
    under: &[
        Under::Nothing,
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ],
    restarts: false,
    run,
};

/// How long each task may stay open, in seconds.
const WITHIN: u64 = 3_600;

/// What the sender tells first.
const FIRST: &str = "the build is green";

/// What it tells next, which the second session's turn leaves out.
const MIDDLE: &str = "the review is in";

/// What it tells last.
const LAST: &str = "the release is out";

/// The name each session gives its turn.
const TURN: &str = "work";

/// Runs the journey through `driver`, under `under`.
fn run(driver: &mut dyn Driver, under: Under) -> Came {
    held(taken_over(driver, under))
}

/// The three told, shown to a session that dies, and two of them shown to the next and seen to:
/// each `?` ends the run where a step did not come as expected.
fn taken_over(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let (ana, bo, told) = tell_three(driver)?;
    let [first, _, last] = &told;
    for tell in &told {
        done("take", driver.take(&bo, &tell.task))?;
    }
    shown(
        "the first session's pull",
        driver.pull(&bo, TURN, &tasks(&told)),
        &told,
    )?;
    for tell in &told {
        done("the first session's cursor", driver.cursor(&bo, &tell.task))?;
    }

    done("the second session's start", driver.register(&bo))?;
    waiting(
        "read what waits at the second session's start",
        driver,
        &bo,
        told.len(),
    )?;
    let due = [first.clone(), last.clone()];
    pulled(driver, &bo, &due, under)?;
    done("the second session's attend", driver.attend(&bo, TURN))?;
    for tell in &due {
        served(
            "read what the attended turn showed",
            driver.endings(&ana, &tell.task),
            &[Ending::Completed(Completion::Attention)],
        )?;
    }
    waiting("read what the attended turn left out", driver, &bo, 1)
}

/// Opens a space and tells the recipient the three; returns the two agents, and each task as a
/// turn that shows it must, in the order told.
fn tell_three(driver: &mut dyn Driver) -> Result<(Agent, Agent, [Shown; 3]), Came> {
    let (ana, bo, first) = sent(driver, FIRST, WITHIN)?;
    let mut tell = |text: &str, id: &str| {
        let said = Said {
            to: bo.clone(),
            text: text.to_owned(),
            within: WITHIN,
            id: id.to_owned(),
        };
        done("send", driver.send(&ana, &said)).map(|sent| Shown::saying(&sent.task, text))
    };
    let told = [
        Shown::saying(&first, FIRST),
        tell(MIDDLE, "ana-2")?,
        tell(LAST, "ana-3")?,
    ];
    Ok((ana, bo, told))
}

/// The task of each of `shown`, in order.
fn tasks(shown: &[Shown]) -> Vec<Task> {
    shown.iter().map(|shown| shown.task.clone()).collect()
}

/// Pulls the tasks of `due` into the second session's turn, under `under`, and holds that the
/// turn shows them alone: at once where no fault is armed, and after the pull is made again where
/// the armed fault met its keep.
fn pulled(driver: &mut dyn Driver, bo: &Agent, due: &[Shown], under: Under) -> Result<(), Came> {
    let fetch = tasks(due);
    let step = match under {
        Under::Nothing => "the second session's pull",
        Under::Fault(fault) => {
            done("arm the fault", driver.arm(fault))?;
            fell(
                "the second session's pull under the fault",
                driver.pull(bo, TURN, &fetch),
                || Ok(ANSWERED_OVER.to_owned()),
            )?;
            "the second session's pull again"
        }
    };
    shown(step, driver.pull(bo, TURN, &fetch), due)
}
