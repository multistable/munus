// SPDX-License-Identifier: Apache-2.0
//! What is said on a task after it was sent, in both spaces at once: each remark as the kernel's act
//! in process and as the wire's, and what either party reads of it, compared.

use kernel::shape::ledger::Time;
use kit::{Agent, Answer, Driver, Remark, Remarks, Task};
use serde_json::{Value, json};
use store_embedded::Clock;
use wire::{Open, Position, Seen, TaskSeen};

use super::heard::said;
use super::{Paired, at};
use crate::journeys::driver::said::saying;
use crate::journeys::driver::{failed, seat};

/// The wire's act of `remark` on `task`, from `from` to `to`, made at `now`.
pub fn remarked(from: &Agent, task: &Task, to: &Agent, remark: &Remark, now: u64) -> Value {
    let mut declared = vec![json!(at(&to.0)), json!(["about", ["task", task.0]])];
    if let Some(within) = remark.within {
        let reply_by = now.saturating_add(within).to_string();
        declared.push(json!(["reply_by", reply_by]));
    }
    json!({"id": remark.id, "act": "send", "as": {"seat": at(&from.0)},
        "declared": declared, "content": remark.text})
}

/// What a read of `task` says of the remarks on it, whose texts are `said`.
pub fn remarks(task: &TaskSeen, said: Vec<String>) -> Remarks {
    Remarks {
        waits: task.position == Open::Known(Position::InputRequired) && task.reply_by.is_some(),
        said,
    }
}

impl Paired {
    /// Says `remark` on `task` as `from` to `to`, in both spaces.
    pub(super) fn say_both(
        &mut self,
        from: &Agent,
        task: &Task,
        to: &Agent,
        remark: &Remark,
    ) -> Answer<()> {
        let opened = self.wired.opened.as_ref();
        let Time(now) = opened.map_or(Time(0), |opened| opened.hands.now());
        let line = remarked(from, task, to, remark, now);
        let stated = saying(task, to, remark, now);
        self.unit(&from.0, Some(seat(&from.0)), stated, &line)
    }

    /// Reads in both spaces what was said on `task` since it was sent, as `agent`, and answers the
    /// wired space's.
    pub(super) fn remarks_both(&mut self, agent: &Agent, task: &Task) -> Answer<Remarks> {
        let kernel = match self.kernel.remarks(agent, task) {
            Answer::Done(mut remarks) => {
                for said in &mut remarks.said {
                    *said = serde_json::from_str(said).unwrap();
                }
                Answer::Done(remarks)
            }
            other @ (Answer::Refused(_)
            | Answer::Unsure
            | Answer::Failed(_)
            | Answer::NotBuilt(_)) => other,
        };
        let wired = self.remarks_wired(agent, task);
        self.compare(("remarks", "remarks"), &kernel, &wired);
        wired
    }

    /// Reads what was said on `task` since it was sent through the wire, as `agent`.
    fn remarks_wired(&self, agent: &Agent, task: &Task) -> Answer<Remarks> {
        let seen = match self.viewed(agent, &json!({"task": task.0})) {
            Ok(Some(Seen::Task(seen))) => seen,
            Ok(other) => return Answer::Failed(format!("a task read as {other:?}")),
            Err(error) => return failed(error),
        };
        let mut texts = Vec::new();
        for message in &seen.joined_messages {
            match self.viewed(agent, &json!({"message": message})) {
                Ok(Some(message)) => texts.push(said(&message).unwrap_or_default()),
                Ok(None) => return Answer::Failed("a remark read as nothing".to_owned()),
                Err(error) => return failed(error),
            }
        }
        Answer::Done(remarks(&seen, texts))
    }
}
