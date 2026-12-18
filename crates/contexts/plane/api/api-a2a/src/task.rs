// SPDX-License-Identifier: Apache-2.0
//! A task as A2A writes one (A2A 1.0, §4.1.1): what the machine shows the caller of the task with
//! the messages the answer carries, in one call (`Speak::task_with_messages`), each message as a
//! read of it at the task's head shows it: the one that opened it, its answer, and the newest of those that joined it, one more than the history asks for, so
//! that the answer never takes a place of it. The status of a task that waits on its sender, or was
//! refused, says the holder's last word, which is nearly always among them; one older is read
//! alone, as is any message the machine left out. A message never changes once it is said, so what
//! is read later says what it said then; where one is no longer shown, the caller may no longer
//! look, and is answered as a read made now would be. A message sent over
//! A2A, which opens a task or joins one, is `send`'s; a task canceled, `cancel`'s.

use std::collections::BTreeMap;

use a2a::{Message, Task, TaskStatus};
use machine::{Speak, TaskWithMessages};
use serde_json::{Map, Value};
use wire::{MadeAs, MessageSeen, Natural, Open, Position, Read, Reason, Seen};
use wire::{TaskSeen, Text, Thing};

use crate::address::Agent;
use crate::call::Serving;
use crate::caller::Caller;
use crate::caller::extension::Said;
use crate::refused::Refused;

mod cancel;
mod list;
mod seat;
mod send;
pub(crate) mod state;
mod stream;
mod writing;

use state::{Says, standing};
pub(crate) use writing::context;
use writing::{Writing, artifact, kept_in_order, time};

/// How many messages of its history a task carries where the call names no number.
const HISTORY: usize = 50;

/// What the status of a task that expired says.
const EXPIRED: &str = "The task's deadline passed before it was answered.";

/// What a call to read a task names (A2A 1.0, §3.1.3).
struct Asked {
    /// The task.
    id: Text,
    /// How many of its newest messages its history carries, at most.
    history: usize,
}

impl Asked {
    /// Returns what `named`, the parameters of either binding, asks for.
    fn read(named: &Map<String, Value>) -> Result<Self, Refused> {
        let id = named_task(named)?;
        let history = match named.get("historyLength") {
            None | Some(Value::Null) => HISTORY,
            Some(length) => counted(length).ok_or_else(|| {
                let form = format!("it is a whole number from 0 to {}", i32::MAX);
                Refused::InvalidParameters("historyLength", form)
            })?,
        };
        Ok(Self { id, history })
    }
}

/// Returns the task that `named`, the parameters of either binding, names by its `id`.
///
/// # Errors
///
/// [`Refused::InvalidParameters`] where it names none, or names it by no text.
fn named_task(named: &Map<String, Value>) -> Result<Text, Refused> {
    (named.get("id").and_then(Value::as_str))
        .and_then(|id| Text::new(id).ok())
        .ok_or_else(|| Refused::InvalidParameters("id", "it is the task's id, a text".to_owned()))
}

/// Returns the number of 32 bits from 0 that `value` writes, as a number or, as JSON made of protobuf allows and
/// a path's query has it, as a text of digits.
fn counted(value: &Value) -> Option<usize> {
    let number = match value {
        Value::String(digits) => digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| digits.parse::<u64>().ok())
            .flatten()?,
        Value::Number(number) => number.as_u64()?,
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => return None,
    };
    i32::try_from(number).ok()?;
    usize::try_from(number).ok()
}

/// The messages of one task that were read, by their ids.
type Told = BTreeMap<Text, MessageSeen>;

/// A task as `GetTask` writes it, with where it stood when it was read.
struct Written {
    /// The task, as A2A writes it.
    task: Value,
    /// Its status, as the task carries it.
    status: Value,
    /// The revision of the head it was read at.
    at: Natural,
    /// How many messages had joined it.
    placed: usize,
    /// Its position.
    position: Open<Position>,
    /// The conversation it is in.
    context: Text,
}

impl<M: Speak> Serving<M> {
    /// Returns the task that `named` names, as `caller` is shown it at `agent`.
    ///
    /// # Errors
    ///
    /// [`Refused::TaskNotFound`] where the caller is shown no task of that id, or one at another
    /// agent: the same refusal for each, so that it never says the task exists; what `named` is
    /// refused for; and what the machine took to no answer.
    pub(crate) async fn task(
        &self,
        agent: &Agent,
        caller: &Caller,
        named: &Map<String, Value>,
    ) -> Result<Value, Refused> {
        let asked = Asked::read(named)?;
        let written = self.written(agent, caller, (&asked.id, asked.history));
        Ok(written.await?.task)
    }

    /// Returns the task `id` as `caller` is shown it at `agent`, as `GetTask` writes it with the
    /// newest `history` messages, with where it stood when it was read.
    ///
    /// # Errors
    ///
    /// As [`Serving::task`].
    async fn written(
        &self,
        agent: &Agent,
        caller: &Caller,
        (id, history): (&Text, usize),
    ) -> Result<Written, Refused> {
        let read = Read::new(MadeAs::Seat(caller.seat.clone()), Thing::Task(id.clone()));
        let newest = history.saturating_add(1);
        let whole = match self
            .machine
            .task_with_messages(&caller.principal, &read, newest)
            .await
        {
            Ok(Some(whole)) => whole,
            Ok(None) => return Err(Refused::TaskNotFound),
            Err(failed) => return Err(self.failed(&failed)),
        };
        self.write(agent, caller, (id, history), whole).await
    }

    /// Returns `whole`, the task `id` read with its messages, as `GetTask` writes it for `caller` at
    /// `agent` with the newest `history` messages, with where it stood when it was read.
    ///
    /// # Errors
    ///
    /// As [`Serving::task`].
    async fn write(
        &self,
        agent: &Agent,
        caller: &Caller,
        (id, history): (&Text, usize),
        whole: TaskWithMessages,
    ) -> Result<Written, Refused> {
        let task = whole.task;
        if task.to.as_ref().map(Text::as_str) != Some(agent.seat().as_str()) {
            return Err(Refused::TaskNotFound);
        }
        let fault = || Refused::Munus(Reason::InternalError, None);
        let opening = task.message.clone().ok_or_else(fault)?;
        let mut told: Told = (whole.messages.into_iter())
            .filter_map(|said| Some((said.id.clone()?, said)))
            .collect();
        let context = context(self.told(caller, &mut told, &opening).await?).ok_or_else(fault)?;
        let writing = Writing {
            task: &task,
            id,
            context: &context,
        };
        let (status, status_said) = self.status_of(caller, &mut told, &writing).await?;
        let (history, history_said) = self
            .history(caller, &mut told, &writing, (&opening, history))
            .await?;
        let said = Said {
            history: history_said,
            status: status_said,
            artifact: task.answer.clone(),
        };
        let artifacts = match &task.answer {
            Some(answer) => {
                let said = self.told(caller, &mut told, answer).await?;
                Some(vec![artifact(answer, said)])
            }
            None => None,
        };
        let written = Task {
            id: id.as_str().to_owned(),
            context_id: context.as_str().to_owned(),
            status,
            artifacts,
            history,
            metadata: None,
        };
        let mut written = serde_json::to_value(written).map_err(|_| fault())?;
        kept_in_order(&mut written, &told);
        crate::caller::extension::on_task(&mut written, &task, (&said, &told), &caller.named);
        Ok(Written {
            status: written.get("status").cloned().ok_or_else(fault)?,
            task: written,
            at: whole.at,
            placed: task.joined_messages.len(),
            position: task.position,
            context,
        })
    }

    /// Returns the status of the task `writing` is of, as `GetTask` writes it: its state, what it
    /// says, and since when, with the id munus gave the message it says where it said one; a fault
    /// where it stands as no state this version names.
    async fn status_of(
        &self,
        caller: &Caller,
        told: &mut Told,
        writing: &Writing<'_>,
    ) -> Result<(TaskStatus, Option<Text>), Refused> {
        let (state, says) =
            standing(writing.task).ok_or(Refused::Munus(Reason::InternalError, None))?;
        let (message, asked_at, said) = self.status(caller, told, writing, says).await?;
        let status = TaskStatus {
            timestamp: time(writing.since(&state, asked_at)),
            state,
            message,
        };
        Ok((status, said))
    }

    /// Returns the task `id` as `caller` is shown it at `agent`.
    ///
    /// # Errors
    ///
    /// [`Refused::TaskNotFound`] where the caller is shown no task of that id, or one at another
    /// agent, alike; and what the machine took to no answer.
    async fn at(&self, agent: &Agent, caller: &Caller, id: &Text) -> Result<TaskSeen, Refused> {
        let Some(Seen::Task(task)) = self.shown(caller, Thing::Task(id.clone())).await? else {
            return Err(Refused::TaskNotFound);
        };
        if task.to.as_ref().map(Text::as_str) != Some(agent.seat().as_str()) {
            return Err(Refused::TaskNotFound);
        }
        Ok(task)
    }

    /// Returns the message of the status of the task `writing` is of, as `says` says, and when it
    /// was said, and the id munus gave it where a message said it; none of any where it has none.
    async fn status(
        &self,
        caller: &Caller,
        told: &mut Told,
        writing: &Writing<'_>,
        says: Says,
    ) -> Result<(Option<Message>, Option<Natural>, Option<Text>), Refused> {
        match says {
            Says::Nothing => Ok((None, None, None)),
            Says::Expired => Ok((Some(writing.expired()), None, None)),
            Says::TheHolderSLast => {
                for id in writing.task.joined_messages.iter().rev() {
                    let said = self.told(caller, told, id).await?;
                    if Some(&said.author) != writing.task.from.as_ref() {
                        let message = writing.message(id, said);
                        return Ok((Some(message), said.at.clone(), Some(id.clone())));
                    }
                }
                Ok((None, None, None))
            }
        }
    }

    /// Returns the history of the task `writing` is of: `opening`, the message that opened it, then
    /// each that joined it, in the order they did, its answer left out, which is its artifact; the
    /// newest `most` of them, or none at all where that is 0; and the id munus gave each, in order.
    async fn history(
        &self,
        caller: &Caller,
        told: &mut Told,
        writing: &Writing<'_>,
        (opening, most): (&Text, usize),
    ) -> Result<(Option<Vec<Message>>, Vec<Text>), Refused> {
        if most == 0 {
            return Ok((None, Vec::new()));
        }
        let all: Vec<&Text> = std::iter::once(opening)
            .chain(&writing.task.joined_messages)
            .filter(|id| Some(*id) != writing.task.answer.as_ref())
            .collect();
        let newest: Vec<Text> = (all.iter().skip(all.len().saturating_sub(most)))
            .map(|id| (*id).clone())
            .collect();
        let mut history = Vec::new();
        for id in &newest {
            let said = self.told(caller, told, id).await?;
            history.push(writing.message(id, said));
        }
        Ok((Some(history), newest))
    }

    /// Returns the message `id`, read once.
    async fn told<'a>(
        &self,
        caller: &Caller,
        told: &'a mut Told,
        id: &Text,
    ) -> Result<&'a MessageSeen, Refused> {
        if !told.contains_key(id) {
            let Some(Seen::Message(said)) = self.shown(caller, Thing::Message(id.clone())).await?
            else {
                return Err(Refused::TaskNotFound);
            };
            told.insert(id.clone(), said);
        }
        told.get(id).ok_or(Refused::TaskNotFound)
    }

    /// Returns what the machine shows `caller` of `thing`, read as the seat it acts as; none where it
    /// shows nothing.
    pub(crate) async fn shown(
        &self,
        caller: &Caller,
        thing: Thing,
    ) -> Result<Option<Seen>, Refused> {
        let read = Read::new(MadeAs::Seat(caller.seat.clone()), thing);
        match self.machine.viewed(&caller.principal, &read).await {
            Ok(Seen::Nothing(_)) => Ok(None),
            Ok(seen) => Ok(Some(seen)),
            Err(failed) => Err(self.failed(&failed)),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Asked, HISTORY};

    /// The length of a history is read as JSON made of protobuf writes a number of 32 bits, a text of digits
    /// among its forms, and any other is refused, naming it.
    ///
    /// Scenario: lengths of 3, `"3"`, 0, `null` and none given; then -1, `"-1"`, 2^31, 1.5, `"x"`,
    /// `""` and a list; and a call that names no task, or names one by a number.
    ///
    /// Expected behavior:
    /// - the first are 3, 3, 0, and what is kept where none is given, twice;
    /// - each of the others is refused, its field `historyLength`;
    /// - the last two are refused, their field `id`.
    #[test]
    fn a_history_length_is_read_in_each_form_it_has() {
        let read = |named: serde_json::Value| {
            let named = named.as_object().cloned().unwrap_or_default();
            Asked::read(&named)
                .map(|asked| asked.history)
                .map_err(|refused| refused.error().details)
        };
        let of = |length: serde_json::Value| read(json!({ "id": "t1", "historyLength": length }));
        let named = |details: &serde_json::Value| details["fieldViolations"][0]["field"].clone();

        let taken = [
            of(json!(3)),
            of(json!("3")),
            of(json!(0)),
            of(json!(null)),
            read(json!({ "id": "t1" })),
        ];
        assert_eq!(taken, [3, 3, 0, HISTORY, HISTORY].map(Ok));
        for length in [
            json!(-1),
            json!("-1"),
            json!(2_147_483_648_u64),
            json!(1.5),
            json!("x"),
            json!(""),
            json!([3]),
        ] {
            let refused = of(length.clone()).unwrap_err();
            assert_eq!(named(&refused[0]), "historyLength", "{length}");
        }
        for named_by in [json!({}), json!({ "id": 5 })] {
            let refused = read(named_by).unwrap_err();
            assert_eq!(named(&refused[0]), "id");
        }
    }
}
