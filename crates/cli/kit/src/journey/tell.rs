// SPDX-License-Identifier: Apache-2.0
//! The journey `a-tell-attended`: a sender tells a recipient something that asks for nothing.
//! The recipient's runtime takes it and pulls it into a first turn, which it attends with no
//! cursor for it: its agent was never shown it, so nothing ends, and the turn, ended,
//! takes no more pulls. Its next turn pulls it, the runtime reports the cursor for it,
//! which ends nothing by itself, and attends: the task ends completed by attention, with nothing
//! said back, and the sender is served that ending once.

use crate::driver::{Completion, Driver, Ending, Shown};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, done, held, refused, sent, served, shown};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-tell-attended",
    says: "A sender tells a recipient something that asks for nothing; the recipient's runtime takes it and pulls it into a turn that shows it to no one and is attended: nothing ends, and the ended turn takes no more pulls; its next turn pulls it, reports the cursor shown through it and is attended: the task ends completed by attention, nothing said back, and the sender is served that ending once.",
    holds: &[
        Invariant::TellsAreFree,
        Invariant::ShownBeforeDone,
        Invariant::EndingsReachTheSender,
    ],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// What the sender tells.
const TELLS: &str = "the build is green";

/// The turn that shows the task to no one.
const FIRST: &str = "first";

/// The turn that shows it.
const SECOND: &str = "second";

/// The code that refuses a pull into a turn that has ended, as §8.1 lists it.
const ENDED: &str = "turn_ended";

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(told(driver))
}

/// The tell made, shown in the second turn and attended: each `?` ends the run where a step did
/// not come as expected.
fn told(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task) = sent(driver, TELLS, 3_600)?;
    let fetch = core::slice::from_ref(&task);
    let due = [Shown::saying(&task, TELLS)];
    done("take", driver.take(&bo, &task))?;
    shown(
        "pull into the first turn",
        driver.pull(&bo, FIRST, fetch),
        &due,
    )?;
    done("attend the first turn", driver.attend(&bo, FIRST))?;
    served(
        "read after a turn that showed it to no one",
        driver.endings(&ana, &task),
        &[],
    )?;
    refused(
        "pull into the ended turn",
        driver.pull(&bo, FIRST, fetch),
        |refusal| refusal.code == ENDED,
        "`turn_ended`",
    )?;
    shown(
        "pull into the second turn",
        driver.pull(&bo, SECOND, fetch),
        &due,
    )?;
    done("the cursor", driver.cursor(&bo, &task))?;
    served("read after the cursor", driver.endings(&ana, &task), &[])?;
    done("attend the second turn", driver.attend(&bo, SECOND))?;
    served(
        "read after the attend",
        driver.endings(&ana, &task),
        &[Ending::Completed(Completion::Attention)],
    )
}
