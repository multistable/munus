// SPDX-License-Identifier: Apache-2.0
//! A task canceled over A2A (A2A 1.0, §3.1.5), by either binding: munus's `cancel` of the task,
//! made as the caller's seat under an id of the principal and the task, so that a retry is the one
//! act; answered with the task as it then stands, as `GetTask` writes it. A task that has ended
//! cannot be canceled, and the caller learns so, and how to read how it ended.

use machine::{Acted, Speak};
use serde_json::{Map, Value, json};
use wire::{Act, ActName, MadeAs, Seen, Text, Thing};

use super::seat::{digested, refused};
use crate::address::Agent;
use crate::call::Serving;
use crate::caller::Caller;
use crate::operation::Operation;
use crate::refused::Refused;

impl<M: Speak> Serving<M> {
    /// Returns the answer to the cancel of the task `named` names at `agent`, made by `caller`:
    /// the task, as `GetTask` writes it, once canceled.
    ///
    /// # Errors
    ///
    /// [`Refused::InvalidParameters`] where it names no task; [`Refused::TaskNotFound`] for a task
    /// the caller is not shown at this agent; [`Refused::Ended`] for one that has ended; what
    /// [`Serving::acted`] is refused for; and what the machine took to no answer.
    pub(crate) async fn canceled(
        &self,
        agent: &Agent,
        caller: &Caller,
        named: &Map<String, Value>,
    ) -> Result<Value, Refused> {
        let task = (named.get("id").and_then(Value::as_str))
            .and_then(|id| Text::new(id).ok())
            .ok_or_else(|| {
                Refused::InvalidParameters("id", "it is the task's id, a text".to_owned())
            })?;
        let Some(Seen::Task(seen)) = self.shown(caller, Thing::Task(task.clone())).await? else {
            return Err(Refused::TaskNotFound);
        };
        if seen.to.as_ref().map(Text::as_str) != Some(agent.seat().as_str()) {
            return Err(Refused::TaskNotFound);
        }
        let id = digested("cancel", &[caller.principal.as_str(), task.as_str()])?;
        let mut cancel = Act::new(id, ActName::Cancel, MadeAs::Seat(caller.seat.clone()));
        cancel.declared = vec![json!(["task", task.as_str()])];
        if let refusal @ Acted::Refused { .. } = self.acted(caller, &cancel).await? {
            return Err(refused(&refusal, Operation::CancelTask));
        }
        let asked = Map::from_iter([("id".to_owned(), json!(task.as_str()))]);
        self.task(agent, caller, &asked).await
    }
}
