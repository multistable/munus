// SPDX-License-Identifier: Apache-2.0
//! A2A's streams (A2A 1.0, §3.1.2, §3.1.6), by either binding: `SendStreamingMessage`, a send whose
//! answer is the task it opened or joined and then each of its changes, and `SubscribeToTask`, a
//! task's changes from now; each a stream of server-sent events, every one carrying what A2A calls
//! a `StreamResponse`, wrapped as a JSON-RPC answer on that binding.
//!
//! A stream holds a place in the share of held calls, taken before anything is made, and refused
//! `busy` where there is none, as a held send is. Its first event is the task as `GetTask` writes
//! it; a send a rule of the space's owner gates has no task, and its stream is the one message that
//! says so. Then it reads the task as it changes (`Speak::task_changes`), and for each step that
//! changed it past the revision it last read, in order, it writes the task's status as `GetTask`
//! would have written it after that step: what the task read as then, which the task notes
//! (`TaskWithMessages::positions`), and the messages that had joined it by then. Where that status
//! is the one it last wrote, it writes nothing, so a client is told every status the task showed at
//! the end of a step, in order, once, and none twice. A step is the ledger's unit: what happened
//! inside one is not told apart. So every stream of one task tells the same events, whatever its
//! pace. Where nothing changes for [`KEEP`] seconds, it writes a comment, which a client skips, so
//! that the connection is seen to live.
//!
//! It ends after the task's terminal status, with the answer as an artifact before it, and the task
//! whole again, as `GetTask` writes it (§11.7); where its caller is no longer shown the task, as a
//! read would then be refused; and, with no terminal event, as soon as its listener stops serving,
//! at the start of a drain, so that the client subscribes again elsewhere, and when its caller's
//! credential stops holding, so that it subscribes again with a new one.

use std::collections::VecDeque;
use std::future::pending;
use std::pin::{Pin, pin};

use a2a::TaskArtifactUpdateEvent;
use hyper::Response;
use hyper::http::request::Parts;
use listen::{Holding, Raced, raced};
use machine::{Speak, TaskWithMessages};
use serde_json::{Map, Value, json};
use tokio::time::Sleep;
use wire::{MadeAs, Natural, Open, Position, Read, Reason, TaskSeen, Text, Thing};

use super::send::{Holds, Posted, Sent};
use super::{HISTORY, Told, Writing, artifact, counted, kept_in_order, named_task};
use crate::address::Agent;
use crate::answer::{self, Body, Frames};
use crate::call::{Binding, Serving, echoed};
use crate::caller::Caller;
use crate::caller::extension::{self, Extension, Said, on_sent};
use crate::operation::Operation;
use crate::refused::Refused;
use crate::version;

/// How long a stream waits for its task to change before it says it is still there, in seconds.
pub(crate) const KEEP: u64 = 15;

/// What a stream says while its task does not change: a comment, which a client of server-sent
/// events skips.
const STILL: &str = ": still here\n\n";

/// How a stream opens: with the one message that says a send waits, or with a task to follow.
enum Opened<M> {
    /// The message.
    Message(Value),
    /// The task, as `GetTask` writes it, and the stream that follows it.
    Task(Value, Option<Box<Streaming<M>>>),
}

/// A stream at work: what it follows, for whom, and where it stands.
struct Streaming<M> {
    /// What it serves with.
    serving: Serving<M>,
    /// The agent the task is at.
    agent: Agent,
    /// Its caller.
    caller: Caller,
    /// The task.
    id: Text,
    /// The conversation the task is in.
    context: Text,
    /// How it writes each event.
    binding: Binding,
    /// Its place among the held calls, given back when it ends.
    _holding: Holding,
    /// When its caller's credential stops holding, where it does: it ends then.
    credential: Option<Pin<Box<Sleep>>>,
    /// How many messages of its history the task carries when it is written whole.
    history: usize,
    /// The revision it last read the task at.
    at: Natural,
    /// How many messages had joined the task then.
    placed: usize,
    /// What the task read as then.
    position: Option<Position>,
    /// The status it last wrote, as `GetTask` writes one.
    status: Value,
    /// The frames written and not yet sent.
    queued: VecDeque<String>,
    /// Whether it ends once those are sent.
    ended: bool,
}

impl<M: Speak + 'static> Serving<M> {
    /// Returns the answer to the stream that `operation` on `agent`, made by `caller` and naming
    /// `named`, opens, by `binding`: its events, or the refusal of the call before any.
    pub(crate) async fn streamed(
        &self,
        head: &Parts,
        (agent, caller): (&Agent, &Caller),
        operation: Operation,
        named: &Map<String, Value>,
        binding: Binding,
    ) -> Response<Body> {
        let used = |answer| echoed(answer, Some((&caller.named, operation)));
        match self.opened(head, (agent, caller), operation, named).await {
            Ok(Opened::Message(message)) => {
                let first = binding.frame(&json!({ "message": message }));
                used(answer::streamed(Frames::new(async move {
                    Some((first, ended()))
                })))
            }
            Ok(Opened::Task(task, streaming)) => {
                let first = json!({ "task": task });
                let first = match streaming {
                    Some(mut streaming) => {
                        streaming.binding = binding;
                        streaming.queued.push_back(streaming.binding.frame(&first));
                        return used(answer::streamed((*streaming).frames()));
                    }
                    None => binding.frame(&first),
                };
                used(answer::streamed(Frames::new(async move {
                    Some((first, ended()))
                })))
            }
            Err(refused) => binding.refused(refused),
        }
    }

    /// Opens the stream that `operation` names: a place taken, then the send made or the task read.
    async fn opened(
        &self,
        head: &Parts,
        (agent, caller): (&Agent, &Caller),
        operation: Operation,
        named: &Map<String, Value>,
    ) -> Result<Opened<M>, Refused> {
        version::spoken(head)?;
        let mut wake = None;
        let (id, history, holding) = match operation {
            Operation::SendStreamingMessage => {
                let Posted {
                    sent,
                    holding,
                    history,
                    wake: decided,
                } = self.posted(agent, caller, named, Holds::Always).await?;
                let history = history.as_ref().and_then(counted).unwrap_or(HISTORY);
                wake = decided;
                match (sent, holding) {
                    (Sent::Waiting(mut message), _) => {
                        on_sent(&mut message, wake.as_ref(), &caller.named);
                        return Ok(Opened::Message(message));
                    }
                    (Sent::Task(task), Some(holding)) => (task, history, holding),
                    (Sent::Task(_), None) => return Err(fault()),
                }
            }
            Operation::SubscribeToTask => {
                let id = named_task(named)?;
                let holding = self.held.take(&self.phases).map_err(Refused::Unheld)?;
                (id, HISTORY, holding)
            }
            Operation::GetTask
            | Operation::SendMessage
            | Operation::ListTasks
            | Operation::CancelTask
            | Operation::GetExtendedAgentCard
            | Operation::PushNotifications => return Err(fault()),
        };
        let mut written = self.written(agent, caller, (&id, history)).await?;
        on_sent(&mut written.task, wake.as_ref(), &caller.named);
        let position = match written.position {
            Open::Known(position) => Some(position),
            Open::Unknown(_) => None,
        };
        if position == Some(Position::Closed) {
            if operation == Operation::SubscribeToTask {
                return Err(Refused::Ended(operation));
            }
            return Ok(Opened::Task(written.task, None));
        }
        let streaming = Streaming {
            serving: self.clone(),
            agent: agent.clone(),
            caller: caller.clone(),
            id,
            context: written.context,
            // The call's own, which its answer sets.
            binding: Binding::Rest,
            _holding: holding,
            credential: caller
                .lasts
                .map(|lasts| Box::pin(tokio::time::sleep(lasts))),
            history,
            at: written.at,
            placed: written.placed,
            position,
            status: written.status,
            queued: VecDeque::new(),
            ended: false,
        };
        Ok(Opened::Task(written.task, Some(Box::new(streaming))))
    }
}

impl<M: Speak + 'static> Streaming<M> {
    /// Returns its frames, from those queued on.
    fn frames(self) -> Frames {
        Frames::new(self.next())
    }

    /// Returns its next frame, with the frames after it; none once it has ended.
    async fn next(mut self) -> Option<(String, Frames)> {
        loop {
            if let Some(frame) = self.queued.pop_front() {
                return Some((frame, self.frames()));
            }
            if self.ended {
                return None;
            }
            self.round().await;
        }
    }

    /// Reads the task once it changes past where it stands, and queues what that says; or ends, at
    /// a drain, when its caller's credential stops holding, where its caller is no longer shown the
    /// task, or where the read fails.
    async fn round(&mut self) {
        let serving = self.serving.clone();
        let read = Read::new(
            MadeAs::Seat(self.caller.seat.clone()),
            Thing::Task(self.id.clone()),
        );
        let past = (self.placed, self.at.clone(), KEEP);
        let next = serving
            .machine
            .task_changes(&self.caller.principal, &read, past);
        let came = {
            let credential = &mut self.credential;
            let stop = async {
                let expired = async {
                    match credential.as_mut() {
                        Some(sleep) => sleep.as_mut().await,
                        None => pending().await,
                    }
                };
                raced(pin!(serving.phases.draining()), expired).await;
            };
            raced(pin!(stop), next).await
        };
        match came {
            Raced::Stopped(()) | Raced::Done(Ok(None)) => self.ended = true,
            Raced::Done(Err(failed)) => {
                serving.failed(&failed);
                self.ended = true;
            }
            Raced::Done(Ok(Some(found))) => {
                if self.told(found).await.is_err() {
                    self.ended = true;
                }
            }
        }
    }

    /// Queues what `found`, the task read past the revision it stood at, says: for each revision
    /// past it at which a step changed the task, the task's status after that step, where it is not
    /// the last written, the answer before a terminal one, and then the task whole; and the comment
    /// that it is still there, where nothing changed.
    async fn told(&mut self, found: TaskWithMessages) -> Result<(), Refused> {
        let TaskWithMessages {
            task,
            messages,
            at,
            positions,
            said_at,
        } = found;
        let past = self.at.get();
        let mut revisions: Vec<u64> = (positions.iter().map(|(at, _)| at.get()))
            .chain(said_at.values().map(Natural::get))
            .filter(|revision| *revision > past)
            .collect();
        revisions.sort_unstable();
        revisions.dedup();
        if revisions.is_empty() {
            self.queued.push_back(STILL.to_owned());
        }
        let mut told: Told = (messages.into_iter())
            .filter_map(|said| Some((said.id.clone()?, said)))
            .collect();
        for revision in revisions {
            let position = (positions.iter().rev())
                .find(|(at, _)| at.get() <= revision)
                .map(|(_, position)| *position)
                .or(self.position);
            let then = as_after(&task, position, revision, &said_at);
            let status = self.status(&mut told, &then).await?;
            if status != self.status {
                let ending = position == Some(Position::Closed);
                if let (true, Some(answer)) = (ending, &task.answer) {
                    let said = self.serving.told(&self.caller, &mut told, answer).await?;
                    let event = self.artifact((answer, artifact(answer, said)), &told)?;
                    self.queued.push_back(self.binding.frame(&event));
                }
                let mut update = json!({
                    "taskId": self.id.as_str(),
                    "contextId": self.context.as_str(),
                    "status": status
                });
                if self.caller.named.has(Extension::Custody) {
                    // The notes hold no deadline, so a status told as it stood after a step has none.
                    let mut stepped = then.clone();
                    stepped.deadline = None;
                    let custody = extension::custody(&stepped);
                    let metadata = Map::from_iter([(Extension::Custody.uri().to_owned(), custody)]);
                    if let Some(update) = update.as_object_mut() {
                        update.insert("metadata".to_owned(), Value::Object(metadata));
                    }
                }
                let event = json!({ "statusUpdate": update });
                self.queued.push_back(self.binding.frame(&event));
                self.status = status;
            }
            self.position = position;
        }
        self.at = at;
        self.placed = task.joined_messages.len();
        if self.position == Some(Position::Closed) {
            let written =
                (self.serving).written(&self.agent, &self.caller, (&self.id, self.history));
            let event = json!({ "task": written.await?.task });
            self.queued.push_back(self.binding.frame(&event));
            self.ended = true;
        }
        Ok(())
    }

    /// Returns the status of `then`, the task as it read after one step, as `GetTask` writes one.
    async fn status(&self, told: &mut Told, then: &TaskSeen) -> Result<Value, Refused> {
        let writing = Writing {
            task: then,
            id: &self.id,
            context: &self.context,
        };
        let (status, said) = self.serving.status_of(&self.caller, told, &writing).await?;
        let mut written = json!({ "status": serde_json::to_value(status).map_err(|_| fault())? });
        kept_in_order(&mut written, told);
        let said = Said {
            status: said,
            ..Said::default()
        };
        extension::on_messages(&mut written, (&said, told), &self.caller.named);
        written.get_mut("status").map(Value::take).ok_or_else(fault)
    }

    /// Returns the event that gives `artifact`, the task's answer, whole.
    fn artifact(
        &self,
        (answer, artifact): (&Text, a2a::Artifact),
        told: &Told,
    ) -> Result<Value, Refused> {
        let event = TaskArtifactUpdateEvent {
            task_id: self.id.as_str().to_owned(),
            context_id: self.context.as_str().to_owned(),
            artifact,
            append: None,
            last_chunk: Some(true),
            metadata: None,
        };
        let mut event = serde_json::to_value(event).map_err(|_| fault())?;
        let given = event
            .get_mut("artifact")
            .map(Value::take)
            .ok_or_else(fault)?;
        let mut written = json!({ "artifacts": [given] });
        kept_in_order(&mut written, told);
        let said = Said {
            artifact: Some(answer.clone()),
            ..Said::default()
        };
        extension::on_messages(&mut written, (&said, told), &self.caller.named);
        let kept = (written.get_mut("artifacts").and_then(Value::as_array_mut))
            .and_then(Vec::pop)
            .ok_or_else(fault)?;
        if let Some(slot) = event.get_mut("artifact") {
            *slot = kept;
        }
        Ok(json!({ "artifactUpdate": event }))
    }
}

/// Returns `task`, read now, as it read after the step that ended at `revision`: at `position`,
/// with the messages that had joined it by then, those said after it left out by `said_at`, and,
/// where it had not ended then, with no ending and no answer.
fn as_after(
    task: &TaskSeen,
    position: Option<Position>,
    revision: u64,
    said_at: &std::collections::BTreeMap<Text, Natural>,
) -> TaskSeen {
    let mut then = task.clone();
    if let Some(position) = position {
        then.position = Open::Known(position);
    }
    then.joined_messages
        .retain(|id| said_at.get(id).is_none_or(|said| said.get() <= revision));
    if position != Some(Position::Closed) {
        then.ending = None;
        then.detail = None;
        then.ended_at = None;
        then.answer = None;
    }
    then
}

/// Returns frames that are already over.
fn ended() -> Frames {
    Frames::new(async { None })
}

/// Returns the refusal of a fault of the edge's own.
fn fault() -> Refused {
    Refused::Munus(Reason::InternalError, None)
}
