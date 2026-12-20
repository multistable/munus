// SPDX-License-Identifier: Apache-2.0
//! A message sent over A2A (A2A 1.0, §3.1.1), by either binding: munus's `send`, made as the
//! caller's seat to the agent at the URL, under the message's own id, so that a retry is the one act
//! and finds the one task; held until its task ends or asks the caller a question, or the server
//! stops holding it, at its drain's start or when the caller's credential stops holding, unless the
//! client asks to be answered at once; and answered with the task, as `GetTask` writes it. A `Message` is
//! never the answer: every send is a task's.
//!
//! What the message names says what the send is about:
//! - neither a task nor a conversation: nothing, so it opens a task, in a conversation of its own;
//! - `taskId`: that task, a send that may only join it, so that one that has ended takes none and
//!   opens no other; a `contextId` beside it is the one its answers name;
//! - `contextId` alone, naming a message the caller is shown: that message, so it opens a new task
//!   in the conversation the message began, by which an answer names a conversation;
//! - `contextId` alone, naming anything else: nothing, in a conversation of the client's own name,
//!   which every answer of its task gives back.

use std::pin::pin;

use listen::{Holding, Raced, raced};
use machine::wait::CEILING;
use machine::{Acted, Awaited, Speak};
use serde_json::{Map, Value, json};
use wire::{Act, ActName, ActOutcome, Content, FactKind, MadeAs, Open, Read, Receipt, Seen};
use wire::{Reason, Until, Waited, Wake};
use wire::{Text, Thing};

use super::seat::refused;
use super::{context, counted};
use crate::address::Agent;
use crate::call::Serving;
use crate::caller::Caller;
use crate::caller::extension::{Asks, DEADLINE, asks, on_sent};
use crate::card::accepts;
use crate::operation::Operation;
use crate::parts::{accepted, content};
use crate::refused::Refused;

/// What a send is about.
#[derive(Clone, Debug, PartialEq, Eq)]
enum About {
    /// Nothing: it opens a task.
    Nothing,
    /// The task, which it joins.
    Task(Text),
    /// The message, in whose conversation it opens a task.
    Message(Text),
    /// Nothing, in the conversation of this name, the client's own.
    Named(Text),
}

/// How a client asks to be answered: at once, or once its task ends or asks; and the length of the
/// task's history in the answer, as `GetTask` reads it, where it gives one.
struct Answering {
    /// Whether at once.
    at_once: bool,
    /// The length of the history, as it was given.
    history: Option<Value>,
}

/// What a send made came to: the message the agent answers a send that a rule gates, or the task it
/// opened or joined.
pub(super) enum Sent {
    /// The message, which says the send waits for an approval.
    Waiting(Value),
    /// The task.
    Task(Text),
}

/// Whether a send holds a place in the share of held calls: unless its client asks to be answered
/// at once, or always, as a stream does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holds {
    /// Unless its client asks to be answered at once.
    UnlessAtOnce,
    /// Always.
    Always,
}

/// A send made: what it came to, the place it holds, and how its client asks to be answered.
pub(super) struct Posted {
    /// What it came to.
    pub(super) sent: Sent,
    /// Its place among the held calls, where it holds one.
    pub(super) holding: Option<Holding>,
    /// The length of the task's history its answer carries, as it was given.
    pub(super) history: Option<Value>,
    /// What the send decided of a wake, where it decided one.
    pub(super) wake: Option<Wake>,
}

impl<M: Speak> Serving<M> {
    /// Returns the answer to the message that `named` sends to `agent`, made by `caller`: the task
    /// it opened or joined, as `GetTask` writes it, once that task has ended or asks the caller a
    /// question, or once the server stops holding it, at its drain's start or when the caller's
    /// credential stops holding, or at once where the client asks so.
    ///
    /// # Errors
    ///
    /// As [`Serving::posted`]; and what the machine took to no answer.
    pub(crate) async fn sent(
        &self,
        agent: &Agent,
        caller: &Caller,
        named: &Map<String, Value>,
    ) -> Result<Value, Refused> {
        let posted = self
            .posted(agent, caller, named, Holds::UnlessAtOnce)
            .await?;
        let task = match posted.sent {
            Sent::Waiting(mut message) => {
                on_sent(&mut message, posted.wake.as_ref(), &caller.named);
                return Ok(json!({ "message": message }));
            }
            Sent::Task(task) => task,
        };
        if posted.holding.is_some() {
            // The server stops holding at its drain's start, or once the caller's token stops
            // holding, and answers the task as it stands.
            let unheld = pin!(self.phases.unheld(caller.lasts));
            if let Raced::Done(held) = raced(unheld, self.holding(caller, &task)).await {
                held?;
            }
        }
        drop(posted.holding);
        let mut asked = Map::from_iter([("id".to_owned(), json!(task.as_str()))]);
        if let Some(history) = posted.history {
            asked.insert("historyLength".to_owned(), history);
        }
        let mut task = self.task(agent, caller, &asked).await?;
        on_sent(&mut task, posted.wake.as_ref(), &caller.named);
        Ok(json!({ "task": task }))
    }

    /// Makes the send of the message that `named` sends to `agent`, made by `caller`, holding a
    /// place among the held calls as `holds` says, taken before the act: the message the agent
    /// answers where a rule of the space's owner gates it, its place given back, or the task it
    /// opened or joined.
    ///
    /// # Errors
    ///
    /// [`Refused::InvalidParameters`] where what it names is not in its form, the field named;
    /// [`Refused::ContentType`] for a part of a media type the agent's card does not name;
    /// [`Refused::Unserved`] for a push notification asked for; `busy` for a send to be held where the
    /// share of held calls has no place, before anything is sent; [`Refused::TaskNotFound`] for a
    /// task the caller is not shown at this agent; [`Refused::Ended`] for one that has ended; what
    /// [`Serving::acted`] is refused for; and what the machine took to no answer.
    pub(super) async fn posted(
        &self,
        agent: &Agent,
        caller: &Caller,
        named: &Map<String, Value>,
        holds: Holds,
    ) -> Result<Posted, Refused> {
        let message = (named.get("message").and_then(Value::as_object))
            .ok_or_else(|| invalid("message", "it is the message sent, an object"))?;
        let answering = answering(named)?;
        if message.get("role") != Some(&json!("ROLE_USER")) {
            return Err(invalid("message.role", "a client's message is `ROLE_USER`"));
        }
        let id = text(message, ("messageId", "message.messageId"))?
            .ok_or_else(|| invalid("message.messageId", "it is the message's id, a text"))?;
        let (content, media) = content(message)?;
        self.readable(agent, &media).await?;
        // What send's extension asks is read once the message is found in its own form, so that a
        // call refused for anything else is refused alike whatever it names.
        let asks = asks(named, &caller.named)
            .map_err(|(field, form)| Refused::InvalidParameters(field, form.to_owned()))?;
        if asks.deadline.is_some() && message.get("taskId").is_some_and(|task| !task.is_null()) {
            let why = "none, on a message that joins a task, which has no deadline of its own: the task's stands";
            return Err(Refused::InvalidParameters(DEADLINE, why.to_owned()));
        }
        let about = self.about(agent, caller, message).await?;
        let holding = if answering.at_once && holds == Holds::UnlessAtOnce {
            None
        } else {
            Some(self.held.take(&self.phases).map_err(Refused::Unheld)?)
        };
        let receipt = match self
            .acted(
                caller,
                &sending(agent, caller, (id, content), (&about, &asks)),
            )
            .await?
        {
            Acted::Receipt(receipt) => receipt,
            other @ Acted::Refused { .. } => return Err(refused(&other, Operation::SendMessage)),
        };
        let history = answering.history;
        let wake = receipt.wake.clone();
        if receipt.outcome == Some(Open::Known(ActOutcome::Gated)) {
            drop(holding);
            let sent = Sent::Waiting(waiting(&receipt.id, &about)?);
            return Ok(Posted {
                sent,
                holding: None,
                history,
                wake,
            });
        }
        let task = match about {
            About::Task(task) => task,
            About::Nothing | About::Message(_) | About::Named(_) => opened(&receipt)?,
        };
        Ok(Posted {
            sent: Sent::Task(task),
            holding,
            history,
            wake,
        })
    }

    /// Returns where each media type of `media`, named by a message's parts, is one `agent`'s card
    /// says it reads; the first that is not, refused.
    async fn readable(&self, agent: &Agent, media: &[String]) -> Result<(), Refused> {
        if media.is_empty() {
            return Ok(());
        }
        let seat = Text::new(&agent.seat()).map_err(|_| fault())?;
        let card = (self.machine.carded(&seat).await).map_err(|failed| self.failed(&failed))?;
        let reads = accepts(&card.unwrap_or_default().purpose.accepts);
        match media.iter().find(|media| !accepted(media, &reads)) {
            Some(unread) => Err(Refused::ContentType(unread.clone())),
            None => Ok(()),
        }
    }

    /// Returns what `message`, sent to `agent` by `caller`, is about, by its `taskId` and its
    /// `contextId`.
    async fn about(
        &self,
        agent: &Agent,
        caller: &Caller,
        message: &Map<String, Value>,
    ) -> Result<About, Refused> {
        let task = text(message, ("taskId", "message.taskId"))?;
        let named = text(message, ("contextId", "message.contextId"))?;
        match (task, named) {
            (None, None) => Ok(About::Nothing),
            (Some(task), None) => Ok(About::Task(task)),
            (Some(task), Some(named)) => {
                if self.conversation(agent, caller, &task).await? != named {
                    let why = "it is the conversation the task is in, as its answers name it";
                    return Err(invalid("message.contextId", why));
                }
                Ok(About::Task(task))
            }
            (None, Some(named)) => {
                let shown = self.shown(caller, Thing::Message(named.clone())).await?;
                if let Some(Seen::Message(_)) = shown {
                    return Ok(About::Message(named));
                }
                if named.as_str().chars().count() > Act::CONTEXT {
                    let why = format!("a conversation's name is 1 to {} characters", Act::CONTEXT);
                    return Err(Refused::InvalidParameters("message.contextId", why));
                }
                Ok(About::Named(named))
            }
        }
    }

    /// Returns the conversation the task `task` is in, as its answers name it, where `caller` is
    /// shown it at `agent`.
    async fn conversation(
        &self,
        agent: &Agent,
        caller: &Caller,
        task: &Text,
    ) -> Result<Text, Refused> {
        let opening = self
            .at(agent, caller, task)
            .await?
            .message
            .ok_or_else(fault)?;
        let Some(Seen::Message(said)) = self.shown(caller, Thing::Message(opening)).await? else {
            return Err(Refused::TaskNotFound);
        };
        context(&said).ok_or_else(fault)
    }

    /// Holds until the task `task` has ended, or asks `caller` a question, in waits of the
    /// machine's longest, one after another: munus sets no limit of its own on how long a send is
    /// held, and a client that leaves lets it go.
    async fn holding(&self, caller: &Caller, task: &Text) -> Result<(), Refused> {
        let read = Read::new(MadeAs::Seat(caller.seat.clone()), Thing::Task(task.clone()));
        loop {
            let waiting = (Some(CEILING.0), Until::Asked);
            let waited = self
                .machine
                .waited_until(&caller.principal, &read, waiting)
                .await;
            match waited.map_err(|failed| self.failed(&failed))? {
                Awaited::Answered(Waited::NotEnded(_)) => {}
                Awaited::Answered(Waited::Nothing) => return Err(Refused::TaskNotFound),
                Awaited::Refused(_) => return Err(Refused::Munus(Reason::InternalError, None)),
                Awaited::Answered(Waited::Ended(_) | Waited::Asked(_) | _) => return Ok(()),
            }
        }
    }
}

/// Returns the `send` of `content`, under `id`, made as `caller`'s seat to `agent`, about what
/// `about` says, its pairs in the order of their names, with the deadline and the wake `asks` asks
/// for.
fn sending(
    agent: &Agent,
    caller: &Caller,
    (id, content): (Text, Content),
    (about, asks): (&About, &Asks),
) -> Act {
    let mut act = Act::new(id, ActName::Send, MadeAs::Seat(caller.seat.clone()));
    let seat = agent.seat();
    act.declared = match about {
        About::Nothing => vec![json!(seat)],
        About::Task(task) => vec![
            json!(seat),
            json!(["about", ["task", task.as_str()]]),
            json!(["joins", true]),
        ],
        About::Message(message) => {
            vec![json!(seat), json!(["about", ["message", message.as_str()]])]
        }
        About::Named(named) => vec![json!(seat), json!(["context", named.as_str()])],
    };
    if let Some(deadline) = asks.deadline {
        // After `about` and `context`, in the order of the pairs' names; a send that joins was
        // refused one.
        act.declared.push(json!(["deadline", deadline.to_string()]));
    }
    act.wake = asks.wake;
    act.content = Some(content);
    act
}

/// What the agent answers a send that a rule of the space's owner gates: what is true of it.
const WAITING: &str = "The space's owner has a rule that this message waits for an approval. It is recorded, under its messageId, and no task is open until it is approved: this agent can't show you that task yet.";

/// Returns the message the agent answers the send `id`, about what `about` says, that a rule of
/// the space's owner gates: recorded, and no task open until it is approved (§5). A2A lets a send
/// be answered a `Message` in place of a task (A2A 1.0, §3.1.1). Its id is made of the send's, so
/// that each answer gives the same; its conversation is the one the send named, where it named one.
fn waiting(id: &Text, about: &About) -> Result<Value, Refused> {
    let (context, task) = match about {
        About::Nothing => (None, None),
        About::Task(task) => (None, Some(task.as_str().to_owned())),
        About::Message(named) | About::Named(named) => (Some(named.as_str().to_owned()), None),
    };
    let message = a2a::Message {
        message_id: format!("{}:waiting", id.as_str()),
        context_id: context,
        task_id: task,
        role: a2a::Role::Agent,
        parts: vec![a2a::Part::text(WAITING)],
        metadata: None,
        extensions: None,
        reference_task_ids: None,
    };
    serde_json::to_value(message).map_err(|_| fault())
}

/// Returns the task `receipt` says its send opened.
fn opened(receipt: &Receipt) -> Result<Text, Refused> {
    (receipt.opened.iter())
        .find(|fact| fact.kind == Open::Known(FactKind::Task))
        .map(|fact| fact.fact.clone())
        .ok_or_else(fault)
}

/// Returns how the client asks to be answered, by `named`'s `configuration`.
///
/// # Errors
///
/// [`Refused::Unserved`] where it asks for push notifications, and
/// [`Refused::InvalidParameters`] where a field is not in its form.
fn answering(named: &Map<String, Value>) -> Result<Answering, Refused> {
    let Some(configuration) = named.get("configuration").filter(|given| !given.is_null()) else {
        return Ok(Answering {
            at_once: false,
            history: None,
        });
    };
    let configuration =
        (configuration.as_object()).ok_or_else(|| invalid("configuration", "it is an object"))?;
    let pushed = configuration.get("taskPushNotificationConfig");
    if pushed.is_some_and(|pushed| !pushed.is_null()) {
        return Err(Refused::Unserved(Operation::PushNotifications));
    }
    let at_once = match configuration.get("returnImmediately") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(at_once)) => *at_once,
        Some(_) => {
            return Err(invalid(
                "configuration.returnImmediately",
                "it is true or false",
            ));
        }
    };
    let history = configuration
        .get("historyLength")
        .filter(|given| !given.is_null());
    if history.is_some_and(|given| counted(given).is_none()) {
        let why = format!("it is a whole number from 0 to {}", i32::MAX);
        return Err(Refused::InvalidParameters(
            "configuration.historyLength",
            why,
        ));
    }
    Ok(Answering {
        at_once,
        history: history.cloned(),
    })
}

/// Returns the text `message` gives its key `key`, none where it gives none.
///
/// # Errors
///
/// [`Refused::InvalidParameters`], naming `field`, where it gives one that is no text, or an empty
/// one.
fn text(
    message: &Map<String, Value>,
    (key, field): (&str, &'static str),
) -> Result<Option<Text>, Refused> {
    match message.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(given) => (given.as_str())
            .and_then(|given| Text::new(given).ok())
            .map(Some)
            .ok_or_else(|| invalid(field, "it is a text, not empty")),
    }
}

/// Returns the refusal of `field`, not in its form for `why`.
fn invalid(field: &'static str, why: &str) -> Refused {
    Refused::InvalidParameters(field, why.to_owned())
}

/// Returns the refusal of a fault of the edge's own.
fn fault() -> Refused {
    Refused::Munus(Reason::InternalError, None)
}
