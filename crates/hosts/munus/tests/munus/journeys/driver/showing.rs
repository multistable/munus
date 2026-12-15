// SPDX-License-Identifier: Apache-2.0
//! The driver's signals: a pull into a turn and a cursor shown through a task, each heard through
//! the machine as the agent's own seat, and answered from what the machine kept of it, never from
//! what the journey asked. What was said of a task a pull shows is the content the machine keeps of
//! its message, read as the agent; and what its answer says, that of the message the kernel says
//! answered it, read as its sender.

use kernel::admit::cursor::Sight;
use kernel::admit::pull::Fetch;
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::ending::{answered_among, answers};
use kernel::saying::turn::{self, Pull, Show};
use kernel::shape::ask::Heard;
use kernel::shape::ledger::{Id, Name, Signalled};
use kernel::shape::parties::Credential;
use kit::{Agent, Answer, Shown, Task};

use super::{InProcess, Opened, answered, failed, principal, refused, seat};

impl InProcess {
    /// Pulls `tasks` into `agent`'s turn named `name`, through the machine, and answers every
    /// task the turn it kept has fetched, in the order of the agent's head, as the wire shows
    /// them (§4.6), each with what was said.
    pub(super) fn pulled(&self, agent: &Agent, name: &str, tasks: &[Task]) -> Answer<Vec<Shown>> {
        let opened = match self.opened() {
            Ok(opened) => opened,
            Err(answer) => return answer,
        };
        let pull = Pull {
            credential: Credential(agent.0.clone()),
            seat: seat(&agent.0),
            at: seat(&agent.0),
            turn: Name(name.to_owned()),
            fetch: tasks.iter().map(|task| Id(task.0.clone())).collect(),
        };
        match answered(opened.machine.signal::<Fetch>(&principal(&agent.0), &pull)) {
            Ok(Heard {
                kept: Ok(Some(Signalled::Pull { turn: kept, .. })),
                ..
            }) => {
                let head = match self.read(agent, Thing::Head(seat(&agent.0))) {
                    Ok(Seen::Head(head)) => head,
                    Ok(other) => return Answer::Failed(format!("a head read as {other:?}")),
                    Err(answer) => return answer,
                };
                let fetched: Vec<(Id, bool, u32)> = (turn::fetched(&kept).iter())
                    .map(|fetched| (fetched.task.clone(), true, 0))
                    .collect();
                let ordered = turn::in_head_order(&fetched, &head).into_iter();
                let tasks: Vec<Id> = ordered.map(|(task, _, _)| task.clone()).collect();
                said(opened, agent, &tasks)
            }
            Ok(Heard {
                kept: kept @ Err(_),
                ..
            }) => refused(&kept),
            Ok(heard) => Answer::Failed(format!("a pull kept {:?}", heard.kept)),
            Err(failure) => failed(failure),
        }
    }

    /// Reports, through the machine, that `agent`'s runtime has shown `task`: a cursor shown
    /// through it. A cursor the machine heard and kept nothing of is answered as done, as the
    /// machine answers it.
    pub(super) fn shown_through(&self, agent: &Agent, task: &Task) -> Answer<()> {
        let opened = match self.opened() {
            Ok(opened) => opened,
            Err(answer) => return answer,
        };
        let show = Show {
            credential: Credential(agent.0.clone()),
            task: Id(task.0.clone()),
        };
        match answered(opened.machine.signal::<Sight>(&principal(&agent.0), &show)) {
            Ok(Heard {
                kept: Ok(Some(Signalled::Cursor { .. }) | None),
                ..
            }) => Answer::Done(()),
            Ok(Heard {
                kept: kept @ Err(_),
                ..
            }) => refused(&kept),
            Ok(heard) => Answer::Failed(format!("a cursor kept {:?}", heard.kept)),
            Err(failure) => failed(failure),
        }
    }

    /// What the answer that ended `task` says, as `sender` reads it: the content of the message
    /// that, of those that joined the task, the kernel says answered it.
    pub(super) fn answer_said(&self, sender: &Agent, task: &Task) -> Answer<Option<String>> {
        let task = match self.read(sender, Thing::Task(Id(task.0.clone()))) {
            Ok(Seen::Task { task, .. }) => task,
            Ok(other) => return Answer::Failed(format!("a task read as {other:?}")),
            Err(answer) => return answer,
        };
        for joined in answered_among(&task) {
            let of = Thing::Message(joined.clone());
            match self.read(sender, of.clone()) {
                Ok(Seen::Message(message)) if answers(&message, &task) => {}
                Ok(Seen::Message(_)) => continue,
                Ok(other) => return Answer::Failed(format!("a message read as {other:?}")),
                Err(answer) => return answer,
            }
            let opened = match self.opened() {
                Ok(opened) => opened,
                Err(answer) => return answer,
            };
            let reader = reader(sender);
            let read = Read { reader, of };
            return answered((opened.machine).content(&principal(&sender.0), &read)).map_or_else(
                failed,
                |content| {
                    Answer::Done(content.map(|said| String::from_utf8_lossy(&said).into_owned()))
                },
            );
        }
        Answer::Done(None)
    }
}

/// The reader that `agent` is at its own seat.
pub(super) fn reader(agent: &Agent) -> Reader {
    Reader {
        credential: Credential(agent.0.clone()),
        seat: seat(&agent.0),
        capacity: None,
    }
}

/// Each of `tasks`, with what was said as `opened`'s machine reads it for `agent`, or none where it
/// gives `agent` no content.
fn said(opened: &Opened, agent: &Agent, tasks: &[Id]) -> Answer<Vec<Shown>> {
    match answered((opened.machine).read_shown(&principal(&agent.0), &reader(agent), tasks)) {
        Ok(shown) => Answer::Done(
            (shown.into_iter())
                .map(|shown| Shown {
                    task: Task(shown.task.0),
                    text: (shown.told)
                        .map(|told| String::from_utf8_lossy(&told.content).into_owned()),
                })
                .collect(),
        ),
        Err(failure) => failed(failure),
    }
}
