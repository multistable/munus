// SPDX-License-Identifier: Apache-2.0
//! The journeys: each a short scenario of an agent fleet's use with its expected outcome, run
//! through a driver, under nothing or under each fault it is written for, and mapped to the
//! invariants it holds. [`JOURNEYS`] lists every journey written.

mod all_aside;
mod aside;
mod asked_back;
mod count_again;
mod echo;
mod expiry;
mod pulled_earlier;
mod question;
mod released;
mod retry;
mod taken;
mod takeover;
mod tell;
mod two_aside;
mod worked;

use crate::driver::{Address, Agent, Answer, Driver, Ending, Fault, Refusal, Said, Shown, Task};
use crate::invariant::Invariant;

/// A journey: its name, what it says, the invariants it holds, what it runs under, and its steps.
#[derive(Clone, Copy, Debug)]
pub struct Journey {
    /// Its name, as the scoreboard writes it.
    pub word: &'static str,
    /// What happens in it, and what must come of it.
    pub says: &'static str,
    /// The invariants it holds.
    pub holds: &'static [Invariant],
    /// What it runs under: nothing, and each fault it is written for.
    pub under: &'static [Under],
    /// Whether it ends what serves its space and starts it again over the same store
    /// ([`Driver::restart`]), so that a driver which keeps a store only where a start again
    /// cannot find it keeps this journey's where one can.
    pub restarts: bool,
    /// Its steps, through a fresh driver, under one of [`Journey::under`].
    pub run: fn(&mut dyn Driver, Under) -> Came,
}

/// What a run of a journey is made under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Under {
    /// No fault.
    Nothing,
    /// One fault, armed where the journey says.
    Fault(Fault),
}

impl Under {
    /// Returns its name, as the scoreboard writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Fault(fault) => fault.word(),
        }
    }
}

/// What a run of a journey came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    /// Every step came as the journey expects: it holds each invariant it is mapped to.
    Held,
    /// A step came otherwise than the journey expects: it breaks each invariant it is mapped to.
    Broke {
        /// The step, in the journey's words.
        step: &'static str,
        /// What came, and what was due.
        what: String,
    },
    /// The driver cannot make a step, or inject the fault: the run says nothing of the
    /// invariants.
    NotBuilt {
        /// The step, in the journey's words.
        step: &'static str,
        /// What the driver cannot do, in its words.
        what: String,
    },
}

/// Every journey written, in the kit's order.
pub const JOURNEYS: &[Journey] = &[
    expiry::JOURNEY,
    retry::AFTER_A_LOST_ANSWER,
    retry::AFTER_A_RESTART,
    echo::JOURNEY,
    question::JOURNEY,
    asked_back::JOURNEY,
    tell::JOURNEY,
    taken::JOURNEY,
    takeover::JOURNEY,
    aside::JOURNEY,
    two_aside::JOURNEY,
    worked::JOURNEY,
    all_aside::JOURNEY,
    count_again::JOURNEY,
    released::JOURNEY,
    pulled_earlier::JOURNEY,
];

/// Returns what a run came to from its steps: held where each came as expected, else what the
/// first that did not came to.
#[must_use]
pub fn held(steps: Result<(), Came>) -> Came {
    match steps {
        Ok(()) => Came::Held,
        Err(came) => came,
    }
}

/// Opens a space through `driver` and registers `sender`, then `recipient`.
///
/// # Errors
///
/// As [`done`] says, at the first that was not done.
pub fn opened(driver: &mut dyn Driver, sender: &Agent, recipient: &Agent) -> Result<(), Came> {
    done("open", driver.open())?;
    done("register the sender", driver.register(sender))?;
    done("register the recipient", driver.register(recipient))
}

/// Opens a space with the sender `ana` and the recipient `bo` registered, and sends `bo` `text`
/// from `ana`, open for `within` seconds, under the id `ana-1`; returns the two, and the task the
/// send opened.
///
/// # Errors
///
/// As [`done`] says, at the first step that was not done.
pub fn sent(
    driver: &mut dyn Driver,
    text: &str,
    within: u64,
) -> Result<(Agent, Agent, Task), Came> {
    let ana = Agent::named("ana");
    let bo = Agent::named("bo");
    opened(driver, &ana, &bo)?;
    let said = Said {
        to: bo.clone(),
        text: text.to_owned(),
        within,
        id: "ana-1".to_owned(),
    };
    let task = done("send", driver.send(&ana, &said))?.task;
    Ok((ana, bo, task))
}

/// Opens a space with the sender `ana` and the recipient `bo` registered, sends `bo` `text` from
/// `ana`, open for an hour, and has `bo`'s runtime take the task; returns the two, the task, and it
/// as a turn that shows it must.
///
/// # Errors
///
/// As [`done`] says, at the first step that was not done.
pub fn taken(driver: &mut dyn Driver, text: &str) -> Result<(Agent, Agent, Task, Shown), Came> {
    let (ana, bo, task) = sent(driver, text, 3_600)?;
    done("take", driver.take(&bo, &task))?;
    let shown = Shown::saying(&task, text);
    Ok((ana, bo, task, shown))
}

/// Moves the clock to a second before the deadline of `task`, sent `within` seconds before it was
/// due, and holds that a courier's pass there serves `sender` no ending; then moves the clock past
/// the deadline.
///
/// # Errors
///
/// [`Came::Broke`] where the pass ended the task; else as [`done`] says.
pub fn up_to_the_deadline(
    driver: &mut dyn Driver,
    sender: &Agent,
    task: &Task,
    within: u64,
) -> Result<(), Came> {
    done(
        "advance to a second before the deadline",
        driver.advance(within.saturating_sub(1)),
    )?;
    done("the courier's pass before the deadline", driver.courier())?;
    served(
        "read after the pass before the deadline",
        driver.endings(sender, task),
        &[],
    )?;
    done("advance past the deadline", driver.advance(2))
}

/// Returns what a call that must be done gave; else what the run came to at `step`: not built
/// where the driver cannot make it, and broke where the implementation did not do it.
///
/// # Errors
///
/// [`Came::NotBuilt`] or [`Came::Broke`], where the call was not done.
pub fn done<T: core::fmt::Debug>(step: &'static str, answer: Answer<T>) -> Result<T, Came> {
    match answer {
        Answer::Done(value) => Ok(value),
        Answer::NotBuilt(what) => Err(Came::NotBuilt { step, what }),
        other @ (Answer::Refused(_) | Answer::Unsure | Answer::Failed(_)) => Err(Came::Broke {
            step,
            what: format!("{other:?} where it was due to be done"),
        }),
    }
}

/// Holds that a call was refused, and that `due` accepts its refusal; else what the run came to at
/// `step`: not built where the driver cannot make it, and broke where anything else came, saying
/// what came where `wanted` was due.
///
/// # Errors
///
/// [`Came::NotBuilt`] or [`Came::Broke`], where the call was not refused as `due` accepts.
pub fn refused<T: core::fmt::Debug>(
    step: &'static str,
    answer: Answer<T>,
    due: impl FnOnce(&Refusal) -> bool,
    wanted: &str,
) -> Result<(), Came> {
    match answer {
        Answer::Refused(refusal) if due(&refusal) => Ok(()),
        Answer::NotBuilt(what) => Err(Came::NotBuilt { step, what }),
        came @ (Answer::Done(_) | Answer::Refused(_) | Answer::Unsure | Answer::Failed(_)) => {
            Err(Came::Broke {
                step,
                what: format!("{came:?} came where {wanted} was due"),
            })
        }
    }
}

/// Holds that a call made under an armed fault met it: its answer is unsure. A call that was
/// answered met no fault, so the run is not built under it, and `why` says what the journey read
/// of it.
///
/// # Errors
///
/// [`Came::NotBuilt`] where the call was answered, with `why`; else as [`done`] says.
pub fn fell<T: core::fmt::Debug>(
    step: &'static str,
    answer: Answer<T>,
    why: impl FnOnce() -> Result<String, Came>,
) -> Result<(), Came> {
    match answer {
        Answer::Unsure => Ok(()),
        Answer::Done(_) => Err(Came::NotBuilt { step, what: why()? }),
        other @ (Answer::Refused(_) | Answer::Failed(_) | Answer::NotBuilt(_)) => {
            done(step, other).map(|_| ())
        }
    }
}

/// Holds that the sender was served `due` at `step`, read from the answer to its read of the
/// task's endings.
///
/// # Errors
///
/// [`Came::Broke`] where it was served otherwise; else as [`done`] says.
pub fn served(step: &'static str, answer: Answer<Vec<Ending>>, due: &[Ending]) -> Result<(), Came> {
    let endings = done(step, answer)?;
    if endings == due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("the sender was served {endings:?} where {due:?} was due"),
        })
    }
}

/// Holds that `due` tasks wait at `agent`'s address at `step`.
///
/// # Errors
///
/// [`Came::Broke`] where another count waits; else as [`done`] says.
pub fn waiting(
    step: &'static str,
    driver: &mut dyn Driver,
    agent: &Agent,
    due: usize,
) -> Result<(), Came> {
    let waiting = done(step, driver.waiting(agent))?;
    if waiting == due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("{waiting} tasks wait at the recipient where {due} was due"),
        })
    }
}

/// Holds that a pull at `step` was answered with a turn that shows `due` and nothing else, in its
/// order, each task once and with what was said.
///
/// # Errors
///
/// [`Came::Broke`] where the turn shows anything else; else as [`done`] says.
pub fn shown(step: &'static str, answer: Answer<Vec<Shown>>, due: &[Shown]) -> Result<(), Came> {
    let came = done(step, answer)?;
    if came == due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!("the turn shows {came:?} where {due:?}, each once, was due"),
        })
    }
}

/// Holds that `due` words of the task set aside were served where a read at `step` looked.
///
/// # Errors
///
/// [`Came::Broke`] where another count was served; else as [`done`] says.
pub fn asides(step: &'static str, answer: Answer<usize>, due: usize) -> Result<(), Came> {
    let came = done(step, answer)?;
    if came == due {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: format!(
                "{came} words that the task was set aside were served where {due} was due"
            ),
        })
    }
}

/// What a journey says of a write it made under an armed fault that was answered: the fault
/// never fell on it, or the implementation answered over it. Which of the two only the driver
/// could tell.
pub const ANSWERED_OVER: &str = "the write was answered: the fault armed never fell on it, or the implementation answered over it";

/// Holds that `task`, which `ana` sent `bo` and which was set aside, told `ana` so once and `bo`
/// nothing, has not ended, and still waits.
///
/// # Errors
///
/// [`Came::Broke`] at the first read that did not come so; else as [`done`] says.
pub fn kept_aside(
    driver: &mut dyn Driver,
    ana: &Agent,
    bo: &Agent,
    task: &Task,
) -> Result<(), Came> {
    let sender = Address::Agent(ana.clone());
    asides(
        "read what the sender was told",
        driver.asides(&sender, task),
        1,
    )?;
    let agent = Address::Agent(bo.clone());
    asides(
        "read what the agent was told",
        driver.asides(&agent, task),
        0,
    )?;
    served("read the endings", driver.endings(ana, task), &[])?;
    let step = "read whether the task waits";
    if done(step, driver.waits(ana, task))? {
        Ok(())
    } else {
        Err(Came::Broke {
            step,
            what: "the task set aside no longer waits".to_owned(),
        })
    }
}
