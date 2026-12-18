// SPDX-License-Identifier: Apache-2.0
//! One munus task carried to the agent and back: pulled, sent on under its opaque id, its agent's
//! task kept in the state file before the front first waits on the agent, then settled by each
//! state the agent answers, read with backoff under the task's deadline, while a wait on the munus
//! task, held as its holder, hears a message that joins it, a cancel and an expiry.
//!
//! Two rules hold it. The agent is asked for a piece of work once: once it has answered, failed or
//! asked, the task is never released for munus refusing or failing the front's words; an act munus
//! fails at is made again under its same id, and a word munus refuses for good is dropped
//! (`acts`). And what the agent answers is one closed sum, of which only an agent out of reach is
//! called again (`reach`). What each state becomes at munus is the table of the guide
//! (`becomes`).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use a2a::{SendMessageResponse, Task};
use serde_json::{Value, json};
use wire::{Seen, TaskSeen, Thing};

mod acts;
mod becomes;
mod outlived;
mod reach;

use self::acts::again;
use self::becomes::{Become, End, Waits, Wanted, becomes, unanswered, uncarried, unnamed, untaken};
pub(super) use self::outlived::outlived;
use self::reach::Final;
use super::munus::{Says, says};
use super::state::{Sent, Settled};
use super::{Fronted, said};
use crate::ForGood;

/// The first wait between two reads of the agent's task, and between two tries to reach it.
const FIRST: Duration = Duration::from_secs(1);

/// The longest wait between them.
const LONGEST: Duration = Duration::from_secs(30);

/// What the log calls what the agent waits for.
const QUESTION: &str = "the agent's question";

/// How a carried task ended at the front: a closed sum, so that no carry ends with its task left
/// with nobody acting on it. Tried again is no end: a carry waits and tries while the front runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Carried {
    /// The front made the task's end at munus: answered, or refused with words its sender can act
    /// on, the agent's or the front's own.
    Ended,
    /// The task is no longer the front's: munus has its end.
    Gone,
    /// munus holds the task for another, set it aside, or has it wait for a holder the front could
    /// not be: what is kept of it stays, so that the front, handed it again, goes on with the same
    /// task at the agent.
    Lost,
    /// munus takes no end of the task from the front: it stands until its deadline, and stays in
    /// the state file, so that the agent is not asked for it again.
    Left,
    /// The front ends, and gives back what it holds as it ends.
    FrontEnds,
}

/// Why a carry stops before it made its task's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// munus has the task's end: canceled, expired, or another's.
    Closed,
    /// munus holds the task for another holder, or set it aside: the front may be handed it again.
    Lost,
    /// munus did not take the refusal that would end the task.
    Left,
    /// The front ends: what no wait mends, or a signal.
    FrontEnds,
}

/// What the following of a task comes to short of the agent's end of it.
#[derive(Debug)]
enum Halt {
    /// The carry stops.
    Stop(Stop),
    /// The task cannot go on, and is refused `failed` with these words for its sender.
    Refused(String),
}

impl From<Stop> for Halt {
    fn from(stop: Stop) -> Self {
        Self::Stop(stop)
    }
}

/// What the messages that joined a task came to at the agent.
enum Relayed {
    /// None was sent.
    Nothing,
    /// Some were: the agent's task as it answered the last, where it did with the task.
    Sent(Option<Box<Task>>),
}

/// A task being carried.
struct Carry<'a> {
    /// The front.
    front: &'a Fronted,
    /// The munus task.
    task: &'a str,
    /// What is kept of it, its agent's task empty until the agent has it.
    sent: Sent,
    /// Whether munus refused its report, which is then not made again.
    unreported: AtomicBool,
    /// What the agent said in a message, in answer to one on its task, that has not reached the
    /// sender yet.
    spoken: Option<Value>,
    /// Which question one of munus's limits holds back, by its key, as the log was told.
    held_back: Option<String>,
}

/// Carries the munus task `task`, which the front holds, until munus has its end: from where the
/// state file left it, where it names the task.
pub(crate) async fn carry(front: Arc<Fronted>, task: String) -> Carried {
    let kept = front.state.kept().tasks.remove(&task);
    // Named with no task of the agent's, the task was settled at once: answered, or refused
    // `failed` as each task whose message the agent refused is, with the words kept, or with none
    // where munus refused what the agent said for good. munus has not taken that end, which is made
    // again, and the agent is asked nothing.
    let settled = (kept.as_ref())
        .filter(|sent| sent.task.is_empty())
        .map(|sent| match &sent.settled {
            Some(Settled::Answered(answer)) => End::Answers(answer.clone()),
            Some(Settled::Refused(words)) => End::Refuses("failed", Some(json!(words))),
            None => End::Refuses("failed", None),
        });
    let mut carry = Carry::of(&front, &task, kept.unwrap_or_default());
    let carried = match settled {
        Some(end) => carry.end(end).await,
        None => carry.through().await,
    };
    match carried {
        Ok(()) => Carried::Ended,
        Err(Stop::Closed) => {
            carry.cancel().await;
            carry.forget().await;
            Carried::Gone
        }
        // What is kept of it stays: handed the task again, the front goes on with the same task
        // at the agent, in another turn.
        Err(Stop::Lost) => {
            front.unsure(&format!("{task}: munus no longer holds it for this front"));
            carry.attended().await;
            Carried::Lost
        }
        Err(Stop::Left) => {
            carry.left();
            Carried::Left
        }
        Err(Stop::FrontEnds) => Carried::FrontEnds,
    }
}

impl<'a> Carry<'a> {
    /// Returns the carry of `task` for `front` from `sent`, what is kept of it.
    const fn of(front: &'a Fronted, task: &'a str, sent: Sent) -> Self {
        Self {
            front,
            task,
            sent,
            unreported: AtomicBool::new(false),
            spoken: None,
            held_back: None,
        }
    }

    /// Carries the task to its end at munus.
    async fn through(&mut self) -> Result<(), Stop> {
        let end = match self.followed().await {
            Ok(end) => end,
            Err(Halt::Stop(stop)) => return Err(stop),
            Err(Halt::Refused(words)) => {
                self.cancel().await;
                End::Refuses("failed", Some(json!(words)))
            }
        };
        self.end(end).await
    }

    /// Follows the agent's task, sent on first where the agent has none of this one, settling it
    /// by each state the agent answers, until the agent has its end; which it returns. An answer
    /// that carries the state is settled by it, with no second read.
    async fn followed(&mut self) -> Result<End, Halt> {
        let mut agent_task = if self.sent.task.is_empty() {
            match self.sent_on().await? {
                SendMessageResponse::Task(task) => task,
                SendMessageResponse::Message(message) => {
                    return Ok(End::Answers(said::content(&message.parts)));
                }
            }
        } else {
            self.read().await?
        };
        let mut pause = FIRST;
        loop {
            let waits = match self.asking(becomes(&agent_task)) {
                Become::Ended(end) => return Ok(end),
                Become::Open(waits) => waits,
            };
            let mut seen = self.taken_on().await?;
            if let Some(waits) = waits.filter(|waits| self.sent.put.as_ref() != Some(&waits.key)) {
                self.put(&seen, waits).await?;
                // Read taken on as before it: a question held back changes nothing at munus, and a
                // release between the two reads leaves the task taken, which only a report moves.
                seen = self.taken_on().await?;
            }
            let answered = match self.relay(&seen).await? {
                Relayed::Sent(answered) => {
                    pause = FIRST;
                    answered
                }
                Relayed::Nothing => {
                    pause = self.waited(&seen, pause).await?;
                    None
                }
            };
            agent_task = match answered {
                Some(task) => *task,
                None => self.read().await?,
            };
        }
    }

    /// Returns `state`, what the agent said in a message since as what it waits for, where it does;
    /// where it waits for nothing, no task holds that message: the log is told that one came.
    fn asking(&mut self, state: Become) -> Become {
        match (&self.spoken, state) {
            (Some(says), Become::Open(Some(waits))) => Become::Open(Some(Waits {
                says: says.clone(),
                ..waits
            })),
            (_, state) => {
                if self.spoken.take().is_some() {
                    self.unheard();
                }
                state
            }
        }
    }

    /// Tells the log that the agent answered a message on the task with one that does not reach the
    /// sender: the task alone, never what the agent said.
    fn unheard(&self) {
        let what = "the agent answered a message on it with one that no task holds";
        self.front.unsure(&format!("{}: {what}", self.task));
    }

    /// Pulls the task, sends its message to the agent, and returns what the agent answered, its
    /// task and its context kept: the context of a message it answered with, too, since the next
    /// message of that conversation is said in it, and that message as the agent's answer, or its
    /// refusal of the task's, so that the task is never sent on again, whatever comes of that end at
    /// munus.
    async fn sent_on(&mut self) -> Result<SendMessageResponse, Halt> {
        let message = match self.pulled().await? {
            Ok(Some(message)) => message,
            Ok(None) => {
                // A task past munus's line of showings is set aside in place of being shown.
                self.held().await?;
                self.front
                    .fault(&format!("{}: its pull showed no message", self.task));
                return Err(Halt::Refused(uncarried(None)));
            }
            Err(refusal) => {
                self.front.untaken(self.task, "its pull", &refusal);
                return Err(Halt::Refused(uncarried(Some(&refusal))));
            }
        };
        let front = self.front;
        let (author, act) = said::said_by(&message, self.task);
        let id = said::opaque(&front.start.space, (&author, &act));
        let thread = (message.thread.as_ref()).map(|thread| thread.as_str().to_owned());
        let context =
            (thread.as_ref()).and_then(|thread| front.state.kept().threads.get(thread).cloned());
        let says = message.text.as_ref().map(|text| text.value().clone());
        let sending = said::message(id, says.as_ref(), (context, None));
        let answered = match self.reach(|| front.agent.send(sending.clone())).await? {
            Ok(answered) => answered,
            Err(never) => {
                front.told(self.task, &never);
                let words = unanswered(&never, "this message");
                self.sent.settled = Some(Settled::Refused(words.clone()));
                self.keep(None);
                return Err(Halt::Refused(words));
            }
        };
        let context = match &answered {
            SendMessageResponse::Task(agent_task) => {
                self.sent.task.clone_from(&agent_task.id);
                self.sent.context.clone_from(&agent_task.context_id);
                Some(agent_task.context_id.clone())
            }
            SendMessageResponse::Message(message) => {
                let answer = said::content(&message.parts);
                self.sent.settled = Some(Settled::Answered(answer));
                message.context_id.clone()
            }
        };
        self.keep(thread.zip(context.filter(|context| !context.is_empty())));
        Ok(answered)
    }

    /// Returns the agent's task as it stands.
    async fn read(&self) -> Result<Task, Halt> {
        let front = self.front;
        let read = self
            .reach(|| front.agent.task(&self.sent.task, Some(0)))
            .await?;
        read.map_err(|never| {
            front.told(self.task, &never);
            Halt::Refused(unanswered(&never, "to say how this task stands"))
        })
    }

    /// Puts what the agent waits for to the sender, once: a question, which the task waits on until
    /// its deadline, or words on an authorization, which no reply answers. Words munus holds back
    /// at a limit that passes are put again at the next read, the log told once that they are held
    /// and once that they are through, and words it refuses for good end the task.
    async fn put(&mut self, seen: &TaskSeen, waits: Waits) -> Result<(), Halt> {
        let by = match waits.wanted {
            Wanted::Reply => seen.deadline.as_ref(),
            Wanted::Authorization => None,
        };
        let by = by.map(|at| json!(["reply_by", at.get().to_string()]));
        match self.say(seen, (&waits.key, &waits.says), by).await? {
            Ok(()) => {
                if self.held_back.take().is_some() {
                    self.front.let_through(self.task, QUESTION);
                }
                self.spoken = None;
                self.sent.put = Some(waits.key);
                self.keep(None);
                Ok(())
            }
            Err(refusal) if says(&refusal) == Says::Limited => {
                if self.held_back.as_ref() != Some(&waits.key) {
                    self.front.untaken(self.task, QUESTION, &refusal);
                    self.held_back = Some(waits.key);
                }
                Ok(())
            }
            Err(refusal) => {
                self.front.untaken(self.task, QUESTION, &refusal);
                Err(Halt::Refused(untaken("its question", &refusal)))
            }
        }
    }

    /// Sends the agent each message that joined the task, as `seen` has them, and that it has not
    /// been sent, in the order they joined, to its same task in its own context: every message of
    /// the sender's, a reply to the agent's question or not, known by what it is, never by where
    /// it falls. The front's own are passed over. Each is counted handled in the state file once
    /// the agent answered it, so that none is sent twice. It stops at one after which the agent
    /// has its end, at one it answered with a message, whose words go to the sender as what it asks
    /// where it still does (`asking`), and at one it refused for good, so that its task is read and
    /// settled by its state: a task that ended before the message came is answered, not refused.
    async fn relay(&mut self, seen: &TaskSeen) -> Result<Relayed, Halt> {
        let mut relayed = Relayed::Nothing;
        for joined in &seen.joined_messages {
            let id = joined.as_str();
            if self.sent.relayed.iter().any(|done| done == id) {
                continue;
            }
            let front = self.front;
            let read = again(front, || front.munus.read(Thing::Message(joined.clone()))).await?;
            let message = match read {
                Ok(Some(Seen::Message(message))) if message.author.as_str() == front.start.seat => {
                    self.handled(id);
                    continue;
                }
                Ok(Some(Seen::Message(message))) => message,
                Ok(_) | Err(_) => {
                    front.fault(&format!("{}: {id}: not read at munus", self.task));
                    self.handled(id);
                    continue;
                }
            };
            let (author, act) = said::said_by(&message, id);
            let opaque = said::opaque(&front.start.space, (&author, &act));
            let says = message.text.as_ref().map(|text| text.value().clone());
            let context = Some(&self.sent.context).filter(|context| !context.is_empty());
            let on = (context.cloned(), Some(self.sent.task.clone()));
            let sending = said::message(opaque, says.as_ref(), on);
            match self.reach(|| front.agent.send(sending.clone())).await? {
                Ok(SendMessageResponse::Message(message)) => {
                    // Kept as not put before its task is read, so that a start after this one,
                    // which has not these words, puts the agent's question again as it stands.
                    self.sent.put = None;
                    self.handled(id);
                    if self.spoken.replace(said::content(&message.parts)).is_some() {
                        self.unheard();
                    }
                    return Ok(Relayed::Sent(None));
                }
                Ok(SendMessageResponse::Task(answered)) => {
                    // Words with nothing to tell them from others are told apart by what was
                    // said since: the agent may ask again.
                    self.sent.put.take_if(|put| unnamed(put));
                    self.handled(id);
                    // One that is not the task the message was on is not followed: that task is
                    // read as it stands.
                    let task = Some(Box::new(answered)).filter(|task| task.id == self.sent.task);
                    let ended = (task.as_ref())
                        .is_some_and(|task| matches!(becomes(task), Become::Ended(_)));
                    relayed = Relayed::Sent(task);
                    if ended {
                        return Ok(relayed);
                    }
                }
                Err(Final::Unknown) => {
                    front.told(self.task, &Final::Unknown);
                    return Err(Halt::Refused(unanswered(&Final::Unknown, "this message")));
                }
                Err(never) => {
                    front.told(&format!("{}: {id}", self.task), &never);
                    // A refusal says the agent did not take it as a reply: where it still asks,
                    // its question is put again, so that the sender knows to say something else.
                    let refused = matches!(never, Final::Never(ForGood::Refused { .. }));
                    self.sent.put.take_if(|put| refused || unnamed(put));
                    self.handled(id);
                    return Ok(Relayed::Sent(None));
                }
            }
        }
        Ok(relayed)
    }

    /// Keeps that the joined message `id` was handled.
    fn handled(&mut self, id: &str) {
        self.sent.relayed.push(id.to_owned());
        self.keep(None);
    }

    /// Keeps what is known of the task in the state file, where the agent has it or answered it,
    /// and the agent's context of the munus thread where `thread` says one. Where the file cannot be
    /// written, the front goes on, and says that a later start may send the task on again.
    fn keep(&self, thread: Option<(String, String)>) {
        let written = self.front.state.change(|state| {
            if !self.sent.task.is_empty() || self.sent.settled.is_some() {
                state.tasks.insert(self.task.to_owned(), self.sent.clone());
            }
            state.threads.extend(thread);
        });
        self.front.kept(self.task, written);
    }

    /// Keeps the task in the state file as it stands, where the agent has a task of it or not: munus
    /// took no end of it, so a later start makes that end again, and never sends the task on.
    fn left(&self) {
        let written = self.front.state.change(|state| {
            state.tasks.insert(self.task.to_owned(), self.sent.clone());
        });
        self.front.kept(self.task, written);
    }

    /// Asks the agent once to cancel its task, where it has one: an agent that misses it may work
    /// on until its own end.
    async fn cancel(&self) {
        if !self.sent.task.is_empty() {
            self.front.agent.cancel(&self.sent.task).await.ok();
        }
    }
}
