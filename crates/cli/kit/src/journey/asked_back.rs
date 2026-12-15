// SPDX-License-Identifier: Apache-2.0
//! The journey `a-question-back-and-its-reply`: a sender asks a recipient for something, and the
//! recipient's runtime, which takes the task, needs to know one thing first: it asks back on the
//! task. The sender reads that the task waits for its reply, and the question once; it replies on
//! the task; the recipient reads the question and the reply, in order, on a task that waits no more,
//! and answers; and the sender is served the ending, completed by the answer, once. It is one task
//! from start to end.
//!
//! Under a fault, the fault is armed for the question, which the runtime then asks again under its
//! id: where its answer was lost after the write, the question is there already and is asked once;
//! where the write failed, it is there once it is asked again.

use crate::driver::{Agent, Answer, Completion, Driver, Ending, Fault, Remark, Remarks, Task};
use crate::invariant::Invariant;
use crate::journey::{ANSWERED_OVER, Came, Journey, Under, done, fell, held, sent, served};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-question-back-and-its-reply",
    says: "A sender asks a recipient for something; the recipient's runtime takes the task and asks back on it, and the sender reads that the task waits for a reply and the question once; it replies on the task, the recipient reads both in order on a task that waits no more, and answers; the sender is served the ending, completed by the answer, once. Under a fault, the question meets it and is asked again under its id.",
    holds: &[
        Invariant::EndingsReachTheSender,
        Invariant::NothingLost,
        Invariant::OneActPerId,
    ],
    under: &[
        Under::Nothing,
        Under::Fault(Fault::LoseTheNextAnswer),
        Under::Fault(Fault::FailTheNextCommit),
    ],
    restarts: false,
    run,
};

/// How long the task may stay open, in seconds: an hour.
const WITHIN: u64 = 3_600;

/// What the sender asks.
const ASKS: &str = "what is 10+1?";

/// What the recipient asks back.
const QUESTION: &str = "in which base?";

/// How long the question waits for its reply, in seconds: ten minutes.
const WAITS: u64 = 600;

/// What the sender replies.
const REPLY: &str = "ten";

/// What the recipient answers.
const SAYS: &str = "11";

/// Runs the journey through `driver`, under `under`.
fn run(driver: &mut dyn Driver, under: Under) -> Came {
    held(asked(driver, under))
}

/// The question asked back, replied to, and the task answered: each `?` ends the run where a step
/// did not come as expected.
fn asked(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let (ana, bo, task) = sent(driver, ASKS, WITHIN)?;
    done("take", driver.take(&bo, &task))?;
    questioned(driver, (&bo, &ana), &task, under)?;
    read(
        "read after the question",
        driver.remarks(&ana, &task),
        &Remarks {
            waits: true,
            said: vec![QUESTION.to_owned()],
        },
    )?;
    let reply = remark(REPLY, None, "ana-replies");
    done("reply", driver.say(&ana, &task, &bo, &reply))?;
    read(
        "read after the reply",
        driver.remarks(&bo, &task),
        &Remarks {
            waits: false,
            said: vec![QUESTION.to_owned(), REPLY.to_owned()],
        },
    )?;
    done("answer", driver.answer(&bo, &task, "bo-answers", SAYS))?;
    served(
        "read after the answer",
        driver.endings(&ana, &task),
        &[Ending::Completed(Completion::Answer)],
    )
}

/// Asks the question as the recipient `bo`, of the sender `ana`, on `task`, under `under`: at once where no fault is armed; else under the armed fault, then again under its id.
fn questioned(
    driver: &mut dyn Driver,
    (bo, ana): (&Agent, &Agent),
    task: &Task,
    under: Under,
) -> Result<(), Came> {
    let question = remark(QUESTION, Some(WAITS), "bo-asks");
    match under {
        Under::Nothing => done("question", driver.say(bo, task, ana, &question)),
        Under::Fault(fault) => {
            done("arm the fault for the question", driver.arm(fault))?;
            let came = driver.say(bo, task, ana, &question);
            fell("question under the fault", came, || {
                Ok(ANSWERED_OVER.to_owned())
            })?;
            done("question again", driver.say(bo, task, ana, &question))
        }
    }
}

/// The remark `text` under the id `id`, waiting `within` seconds for a reply where it is a question.
fn remark(text: &str, within: Option<u64>, id: &str) -> Remark {
    Remark {
        text: text.to_owned(),
        within,
        id: id.to_owned(),
    }
}

/// Holds that `came`, a read at `step`, reads `due`.
fn read(step: &'static str, came: Answer<Remarks>, due: &Remarks) -> Result<(), Came> {
    let remarks = done(step, came)?;
    if remarks == *due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("the read gave {remarks:?} where {due:?} was due"),
        })
    }
}
