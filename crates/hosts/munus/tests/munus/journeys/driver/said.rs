// SPDX-License-Identifier: Apache-2.0
//! The kernel's send of what a journey says, one that opens a task and one about a task; and what is
//! said on a task after it was sent, through the machine in process: a send about the task,
//! from one of its two parties to the other, a question where it waits for a reply; and what either
//! party reads of it, the task and each message that joined it.

use kernel::acts::Stated;
use kernel::project::{Read, Seen, Thing};
use kernel::saying::send::{Addressed, Send, Topic};
use kernel::saying::task::{self, Position};
use kernel::shape::ledger::{Digest, Id, Time};
use kit::{Agent, Answer, Remark, Remarks, Said, Task};
use store_embedded::Clock;

use super::showing::reader;
use super::{InProcess, answered, failed, principal, seat, unit};

/// The kernel's send of `text` to `to`, with nothing else stated, its digest the text itself.
fn stated(to: &Agent, text: &str) -> Send {
    Send {
        to: Addressed::Seat(seat(&to.0)),
        content: Digest(text.to_owned()),
        deadline: None,
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies: 1,
        set: None,
        wake: false,
        plan: false,
    }
}

/// The kernel's send of what `said` says, made at `now`, its task open for as long as it says.
pub fn sending(said: &Said, now: u64) -> Stated {
    Stated::Send(Send {
        deadline: Some(Time(now.saturating_add(said.within))),
        ..stated(&said.to, &said.text)
    })
}

/// The kernel's send of `remark` about `task` to `to`, made at `now`.
pub fn saying(task: &Task, to: &Agent, remark: &Remark, now: u64) -> Stated {
    Stated::Send(Send {
        about: Some(Topic::Task(Id(task.0.clone()))),
        reply_by: remark.within.map(|within| Time(now.saturating_add(within))),
        ..stated(to, &remark.text)
    })
}

impl InProcess {
    /// Says `remark` on `task` as `from` to `to`.
    pub(super) fn say_on(
        &mut self,
        from: &Agent,
        task: &Task,
        to: &Agent,
        remark: &Remark,
    ) -> Answer<()> {
        let now = match self.opened() {
            Ok(opened) => opened.hands.now().0,
            Err(answer) => return answer,
        };
        let said = saying(task, to, remark, now);
        let content = remark.text.as_bytes();
        unit(self.admit(&from.0, Some(seat(&from.0)), &remark.id, said, content))
    }

    /// What `agent` reads of what was said on `task` since it was sent.
    pub(super) fn remarks_on(&self, agent: &Agent, task: &Task) -> Answer<Remarks> {
        let (joined, position) = match self.read(agent, Thing::Task(Id(task.0.clone()))) {
            Ok(Seen::Task { task, position, .. }) => {
                (task::history(&task).joined.clone(), position)
            }
            Ok(other) => return Answer::Failed(format!("a task read as {other:?}")),
            Err(answer) => return answer,
        };
        let opened = match self.opened() {
            Ok(opened) => opened,
            Err(answer) => return answer,
        };
        let mut said = Vec::new();
        for message in joined {
            let read = Read {
                reader: reader(agent),
                of: Thing::Message(message),
            };
            match answered((opened.machine).content(&principal(&agent.0), &read)) {
                Ok(content) => {
                    let content = content.unwrap_or_default();
                    said.push(String::from_utf8_lossy(&content).into_owned());
                }
                Err(failure) => return failed(failure),
            }
        }
        Answer::Done(Remarks {
            waits: position == Position::InputRequired,
            said,
        })
    }
}
