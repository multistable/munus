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

use a2a::{Artifact, Message, Role, Task, TaskState, TaskStatus};
use chrono::{DateTime, Utc};
use machine::Speak;
use serde_json::{Map, Value};
use wire::{MadeAs, MessageSeen, Natural, Open, Position, Read, Reason, Seen};
use wire::{TaskSeen, Text, Thing};

use crate::address::Agent;
use crate::call::Serving;
use crate::caller::Caller;
use crate::parts::parts;
use crate::refused::Refused;

mod cancel;
mod seat;
mod send;
mod state;
mod stream;

use state::{Says, standing};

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
        let status = self.status_of(caller, &mut told, &writing).await?;
        let history = self
            .history(caller, &mut told, &writing, (&opening, history))
            .await?;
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
    /// says, and since when; a fault where it stands as no state this version names.
    async fn status_of(
        &self,
        caller: &Caller,
        told: &mut Told,
        writing: &Writing<'_>,
    ) -> Result<TaskStatus, Refused> {
        let (state, says) =
            standing(writing.task).ok_or(Refused::Munus(Reason::InternalError, None))?;
        let (message, asked_at) = self.status(caller, told, writing, says).await?;
        Ok(TaskStatus {
            timestamp: time(writing.since(&state, asked_at)),
            state,
            message,
        })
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
    /// was said; none of either where it has none.
    async fn status(
        &self,
        caller: &Caller,
        told: &mut Told,
        writing: &Writing<'_>,
        says: Says,
    ) -> Result<(Option<Message>, Option<Natural>), Refused> {
        match says {
            Says::Nothing => Ok((None, None)),
            Says::Expired => Ok((Some(writing.expired()), None)),
            Says::TheHolderSLast => {
                for id in writing.task.joined_messages.iter().rev() {
                    let said = self.told(caller, told, id).await?;
                    if Some(&said.author) != writing.task.from.as_ref() {
                        return Ok((Some(writing.message(id, said)), said.at.clone()));
                    }
                }
                Ok((None, None))
            }
        }
    }

    /// Returns the history of the task `writing` is of: `opening`, the message that opened it, then
    /// each that joined it, in the order they did, its answer left out, which is its artifact; the
    /// newest `most` of them, or none at all where that is 0.
    async fn history(
        &self,
        caller: &Caller,
        told: &mut Told,
        writing: &Writing<'_>,
        (opening, most): (&Text, usize),
    ) -> Result<Option<Vec<Message>>, Refused> {
        if most == 0 {
            return Ok(None);
        }
        let all: Vec<&Text> = std::iter::once(opening)
            .chain(&writing.task.joined_messages)
            .filter(|id| Some(*id) != writing.task.answer.as_ref())
            .collect();
        let mut history = Vec::new();
        for id in all.iter().skip(all.len().saturating_sub(most)) {
            let said = self.told(caller, told, id).await?;
            history.push(writing.message(id, said));
        }
        Ok(Some(history))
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

/// What every message of one task's answer is written with.
struct Writing<'a> {
    /// The task, as the caller is shown it.
    task: &'a TaskSeen,
    /// Its id.
    id: &'a Text,
    /// The conversation it is in, as [`context`] gives it of the message that opened it. A message
    /// that joined it is in a thread of its own, the task's, and is written with this one all the
    /// same, since a client of A2A knows one for the whole task.
    context: &'a Text,
}

impl Writing<'_> {
    /// Returns the message `id`, which says `said`, as A2A writes it: its id the one its client made
    /// before it sent it, which is its act's, so that the client knows its own message again; its
    /// role the user's where the task's sender said it, and else the agent's.
    fn message(&self, id: &Text, said: &MessageSeen) -> Message {
        let role = if Some(&said.author) == self.task.from.as_ref() {
            Role::User
        } else {
            Role::Agent
        };
        let says = crate::parts::said(said.text.as_ref());
        Message {
            message_id: said.act.as_ref().unwrap_or(id).as_str().to_owned(),
            parts: says.parts,
            reference_task_ids: says.references,
            metadata: says.metadata,
            extensions: says.extensions,
            ..self.of(role)
        }
    }

    /// Returns the message that says the task expired, which nobody said: its id is made of the
    /// task's, so that each read gives the same.
    fn expired(&self) -> Message {
        Message {
            message_id: format!("{}:expired", self.id.as_str()),
            parts: vec![a2a::Part::text(EXPIRED)],
            ..self.of(Role::Agent)
        }
    }

    /// Returns a message of the task by `role`, with no id and no part.
    fn of(&self, role: Role) -> Message {
        Message {
            message_id: String::new(),
            context_id: Some(self.context.as_str().to_owned()),
            task_id: Some(self.id.as_str().to_owned()),
            role,
            parts: Vec::new(),
            metadata: None,
            extensions: None,
            reference_task_ids: None,
        }
    }

    /// Returns since when the task is in `state`, where munus says: when it ended, when its question
    /// was asked, when its seat took it on, or when it was opened.
    fn since(&self, state: &TaskState, asked_at: Option<Natural>) -> Option<Natural> {
        let taken_on = (*state == TaskState::Working).then(|| self.task.taken_on_at.clone());
        (self.task.ended_at.clone())
            .or(asked_at)
            .or(taken_on.flatten())
            .or_else(|| self.task.opened_at.clone())
    }
}

/// Returns the conversation a task is in, as A2A's `contextId` names it, which `opening`, the
/// message that opened it, says: the context its sender named, a client's own name for it; else
/// its thread, the conversation's first message, about which a send opens a task in it.
pub(crate) fn context(opening: &MessageSeen) -> Option<Text> {
    opening.context.clone().or_else(|| opening.thread.clone())
}

/// Puts on `written`, a task as A2A's types wrote it, the parts and the metadata of each message of
/// it, and of its artifact, as the messages `told` were kept, in the order their senders gave
/// (`parts::in_order`): a message by the id its sender gave it, the artifact by its answer's.
pub(crate) fn kept_in_order(written: &mut Value, told: &Told) {
    let stored: BTreeMap<&str, &Map<String, Value>> = (told.iter())
        .filter_map(|(id, said)| {
            let kept = crate::parts::stored(said.text.as_ref())?;
            let named = [Some(id.as_str()), said.act.as_ref().map(Text::as_str)];
            Some(named.into_iter().flatten().map(move |named| (named, kept)))
        })
        .flatten()
        .collect();
    let put = |message: &mut Value| {
        let named = message.get("messageId").and_then(Value::as_str);
        if let Some(kept) = named.and_then(|named| stored.get(named)) {
            crate::parts::in_order(message, kept);
        }
    };
    let history = written.get_mut("history").and_then(Value::as_array_mut);
    history.into_iter().flatten().for_each(put);
    let status = written
        .get_mut("status")
        .and_then(|status| status.get_mut("message"));
    status.into_iter().for_each(put);
    let artifacts = written.get_mut("artifacts").and_then(Value::as_array_mut);
    for artifact in artifacts.into_iter().flatten() {
        let named = artifact.get("artifactId").and_then(Value::as_str);
        if let Some(kept) = named.and_then(|named| stored.get(named)) {
            let parts = kept.get("parts").cloned();
            if let (Some(parts), Some(slot)) = (parts, artifact.get_mut("parts")) {
                *slot = parts;
            }
        }
    }
}

/// Returns the artifact that the answer `id`, which says `said`, is (A2A 1.0, §4.1.7).
fn artifact(id: &Text, said: &MessageSeen) -> Artifact {
    Artifact {
        artifact_id: id.as_str().to_owned(),
        name: None,
        description: None,
        parts: parts(said.text.as_ref()),
        metadata: None,
        extensions: None,
    }
}

/// Returns `at`, in the store's seconds, as A2A's types hold a time; none where it is past what they
/// do.
fn time(at: Option<Natural>) -> Option<DateTime<Utc>> {
    let seconds = i64::try_from(at?.get()).ok()?;
    DateTime::from_timestamp(seconds, 0)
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
