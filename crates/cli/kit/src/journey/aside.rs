// SPDX-License-Identifier: Apache-2.0
//! The journey `a-task-set-aside`: a sender tells a recipient one thing. Two of the recipient's
//! sessions in a row each pull it, are shown it, mark nothing and die: a session that dies makes
//! no more calls, and the next starts at the same address. A second sender tells a second thing, and a
//! third session takes it, pulls both, is shown both, and dies too. A fourth session pulls both: it
//! is shown the second, with what was said, and the first is set aside in the same step, since
//! three turns in a row showed it and ended unfinished; it is not shown a fourth time. Its sender
//! and the space's owner are each told so once, and the agent is told nothing; the first has not
//! ended, and still waits with the implementation. The second thing comes from a second sender,
//! who is told nothing of the first: so the owner's count of the first, one, and that sender's,
//! none, differ, and a driver that read one for the other is caught.
//!
//! The runtime does what the published words say. Nothing told it that the first was set aside, so
//! the next pull of its turn names both, and is refused `not_held`; it makes the pull again a task
//! at a time, as that refusal's fix says, giving up the first, which is refused, and is shown the
//! second again. It reports the cursor for the second and attends: the sender is served
//! the second's ending, completed by attention, once.
//!
//! Under a fault, the fault is armed for the fourth session's pull. Where its answer was lost, the
//! pull landed, and the next pull, which a runtime must make before it attends, is the one refused.
//! Where its write failed, nothing was kept: the pull made again sets the first aside and shows the
//! second, and the next pull is refused as before.

use core::slice;

use crate::driver::{Address, Agent, Answer, Completion, Driver, Ending, Fault, Refusal, Said};
use crate::driver::{Shown, Task};
use crate::invariant::Invariant;
use crate::journey::{
    ANSWERED_OVER, Came, Journey, Under, asides, done, fell, held, refused, sent, served, shown,
};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-task-set-aside",
    says: "A sender tells a recipient one thing; two of the recipient's sessions in a row pull it, are shown it, mark nothing and die; a second sender tells a second thing, and a third session takes it, is shown both and dies too; a fourth session pulls both, is shown the second alone, with what was said, and the first is set aside: its sender and the space's owner are each told once, the second sender and the agent nothing, and the first still waits, not ended. The runtime's next pull names both and is refused `not_held`; made again a task at a time, it gives the first up and is shown the second; its cursor and its attend end the second, completed by attention, and its sender is served that ending once. Under a fault, the fourth session's pull meets it.",
    holds: &[
        Invariant::ShownBeforeDone,
        Invariant::NothingLost,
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

/// How long each task may stay open, in seconds: an hour, which the journey's clock never reaches.
const WITHIN: u64 = 3_600;

/// What the sender tells first, which the sessions keep dying on.
const FIRST: &str = "the deploy is stuck";

/// What it tells next.
const SECOND: &str = "the review is in";

/// The name each session gives its turn.
const TURN: &str = "work";

/// Runs the journey through `driver`, under `under`.
fn run(driver: &mut dyn Driver, under: Under) -> Came {
    held(set_aside(driver, under))
}

/// The first shown to three sessions that die, set aside at the fourth's pull, and the second seen
/// to: each `?` ends the run where a step did not come as expected.
fn set_aside(driver: &mut dyn Driver, under: Under) -> Result<(), Came> {
    let (ana, bo, task) = sent(driver, FIRST, WITHIN)?;
    let first = Shown::saying(&task, FIRST);
    done("take the first", driver.take(&bo, &task))?;
    let alone = slice::from_ref(&first);
    shown("the first session's pull", pull(driver, &bo, alone), alone)?;
    done("the second session's start", driver.register(&bo))?;
    shown("the second session's pull", pull(driver, &bo, alone), alone)?;
    let (second, cara) = tell_second(driver, &bo)?;
    let both = [first.clone(), second.clone()];
    shown("the third session's pull", pull(driver, &bo, &both), &both)?;
    done("the fourth session's start", driver.register(&bo))?;
    fourth(driver, &bo, (&both, &second), under)?;
    given_up(driver, &bo, &first.task, &second)?;
    done(
        "the fourth session's cursor",
        driver.cursor(&bo, &second.task),
    )?;
    done("the fourth session's attend", driver.attend(&bo, TURN))?;
    told(driver, (&ana, &cara, &bo), &first.task, &second.task)
}

/// Has a second sender register and tell the recipient the second thing, once two of its sessions
/// have died, and has the third session start and take it; returns it as a turn that shows it
/// must, and the second sender.
fn tell_second(driver: &mut dyn Driver, bo: &Agent) -> Result<(Shown, Agent), Came> {
    let cara = Agent::named("cara");
    done("register the second sender", driver.register(&cara))?;
    let said = Said {
        to: bo.clone(),
        text: SECOND.to_owned(),
        within: WITHIN,
        id: "cara-1".to_owned(),
    };
    let task = done("send the second", driver.send(&cara, &said))?.task;
    done("the third session's start", driver.register(bo))?;
    done("take the second", driver.take(bo, &task))?;
    Ok((Shown::saying(&task, SECOND), cara))
}

/// Pulls the tasks of `shown` into the recipient's turn.
fn pull(driver: &mut dyn Driver, bo: &Agent, shown: &[Shown]) -> Answer<Vec<Shown>> {
    let tasks: Vec<Task> = shown.iter().map(|shown| shown.task.clone()).collect();
    driver.pull(bo, TURN, &tasks)
}

/// The fourth session's pull of both, under `under`, which shows the second alone and sets the
/// first aside: at once where no fault is armed. Under a fault the pull meets it; where its answer
/// was lost it landed, and where its write failed the pull made again is the one that shows the
/// second.
fn fourth(
    driver: &mut dyn Driver,
    bo: &Agent,
    (both, second): (&[Shown], &Shown),
    under: Under,
) -> Result<(), Came> {
    let rest = slice::from_ref(second);
    let fault = match under {
        Under::Nothing => {
            return shown("the fourth session's pull", pull(driver, bo, both), rest);
        }
        Under::Fault(fault) => fault,
    };
    done("arm the fault", driver.arm(fault))?;
    fell(
        "the fourth session's pull under the fault",
        pull(driver, bo, both),
        || Ok(ANSWERED_OVER.to_owned()),
    )?;
    match fault {
        Fault::LoseTheNextAnswer => Ok(()),
        Fault::FailTheNextCommit => shown(
            "the fourth session's pull made again",
            pull(driver, bo, both),
            rest,
        ),
    }
}

/// The runtime's next pull of the turn, which names both, since nothing told it that it no longer
/// holds the first: refused `not_held`. Then, as that refusal's fix says, the pull made again a
/// task at a time: the first is refused and given up, and the second is shown again.
fn given_up(driver: &mut dyn Driver, bo: &Agent, first: &Task, second: &Shown) -> Result<(), Came> {
    let both = [first.clone(), second.task.clone()];
    let wanted = "`not_held`";
    let pulled = driver.pull(bo, TURN, &both);
    refused("the next pull, naming both", pulled, not_held, wanted)?;
    let pulled = driver.pull(bo, TURN, slice::from_ref(first));
    refused("the first pulled alone", pulled, not_held, wanted)?;
    let pulled = driver.pull(bo, TURN, slice::from_ref(&second.task));
    shown("the second pulled alone", pulled, slice::from_ref(second))
}

/// Whether `refusal` is the one of a pull that names a task its runtime does not hold.
fn not_held(refusal: &Refusal) -> bool {
    refusal.code == "not_held"
}

/// Holds what each was told once the turn is attended: the second sender is served the second's
/// ending, and the first's sender none of the first's; the first's sender and the owner are each
/// told once that the first was set aside, and the second sender and the agent never; and the
/// first still waits.
fn told(
    driver: &mut dyn Driver,
    (ana, cara, bo): (&Agent, &Agent, &Agent),
    first: &Task,
    second: &Task,
) -> Result<(), Came> {
    served(
        "read the second's endings",
        driver.endings(cara, second),
        &[Ending::Completed(Completion::Attention)],
    )?;
    served("read the first's endings", driver.endings(ana, first), &[])?;
    let sender = Address::Agent(ana.clone());
    asides(
        "read what the sender was told",
        driver.asides(&sender, first),
        1,
    )?;
    let other = Address::Agent(cara.clone());
    asides(
        "read what the second sender was told",
        driver.asides(&other, first),
        0,
    )?;
    let agent = Address::Agent(bo.clone());
    asides(
        "read what the agent was told",
        driver.asides(&agent, first),
        0,
    )?;
    if !done("read whether the first waits", driver.waits(ana, first))? {
        return Err(Came::Broke {
            step: "read whether the first waits",
            what: "the task set aside no longer waits".to_owned(),
        });
    }
    asides(
        "read what the owner was told",
        driver.asides(&Address::Owner, first),
        1,
    )
}
