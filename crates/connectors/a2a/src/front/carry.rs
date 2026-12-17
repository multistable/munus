// SPDX-License-Identifier: Apache-2.0
//! One munus task carried to the agent and back: pulled, sent on under its opaque id, its agent's
//! task kept in the state file before the front first waits on the agent, then followed with
//! `GetTask` and backoff under the task's deadline while a wait on the munus task, held as its
//! holder, hears a sender's reply, a cancel and an expiry. Each state of the agent's task becomes
//! munus's act as the table of the guide says, each act under an id of its own made from the task,
//! so that an act made again after a restart is the same act.

use std::sync::Arc;
use std::time::Duration;

use a2a::{Message, SendMessageResponse, Task, TaskState};
use serde_json::{Value, json};
use wire::{ActName, Open, Position, Seen, Thing, Waited};

mod settle;

use self::settle::Halt;
use super::Fronted;
use super::munus::{HELD, Missed, task_pair};
use super::said;
use super::state::Sent;

/// The first wait between two reads of the agent's task, and between two tries to reach it.
const FIRST: Duration = Duration::from_secs(1);

/// The longest wait between them.
const LONGEST: Duration = Duration::from_secs(30);

/// How a carried task ended at the front: a closed sum, so that no carry ends with its task left
/// with nobody acting on it. Tried again is no end: a carry waits and tries while the front runs.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Carried {
    /// The front made the task's end at munus: answered, or refused with words its sender can act
    /// on, the agent's or the front's own where the carry failed in a way no other case foresees.
    Ended,
    /// munus says the task is no longer held here: ended, canceled or given back; forgotten.
    Gone,
    /// The front ends on what no wait mends, and gives back this task with what it holds.
    FrontEnds(String),
}

/// What the agent's task, or a message it answered with, becomes at munus.
enum Become {
    /// The agent works on it: munus's `report`.
    Working,
    /// The agent asks the sender a question, saying this.
    Asks(Value, Option<String>),
    /// The agent answered, saying this: munus's `answer`.
    Answers(Value),
    /// The agent declined or failed, with its last word: a message, then munus's `refuse`.
    Refuses(&'static str, Option<Value>),
}

/// Carries the munus task `task`, which the front holds, until munus has its end.
pub(crate) async fn carry(front: Arc<Fronted>, task: String) -> Carried {
    match carried(&front, &task).await {
        Ok(()) => Carried::Ended,
        Err(halt) => settle::settled(&front, task, halt).await,
    }
}

/// Carries `task`, as [`carry`] says.
async fn carried(front: &Fronted, task: &str) -> Result<(), Halt> {
    let kept = front.state.kept();
    let sent = match kept.tasks.get(task) {
        Some(sent) => sent.clone(),
        None => match sent_on(front, task).await? {
            Some(sent) => sent,
            None => return Ok(()),
        },
    };
    follow(front, task, sent).await
}

/// Pulls `task`, sends its message to the agent, and keeps what the agent answered; none where the
/// agent answered at once with a message, which is then munus's answer.
async fn sent_on(front: &Fronted, task: &str) -> Result<Option<Sent>, Halt> {
    let turn = turn(task);
    let message = again(front, || front.munus.pulled(&turn, task))
        .await?
        .ok_or_else(|| Halt::Unforeseen(format!("{task}: its pull showed no message")))?;
    let act = said::said_by(&message, task);
    let thread = message
        .thread
        .as_ref()
        .map(|thread| thread.as_str().to_owned());
    let context = thread
        .as_ref()
        .and_then(|thread| front.state.kept().threads.get(thread).cloned());
    let said_there = message.text.as_ref().map(|text| text.value().clone());
    let id = said::opaque(&front.start.space, (&act.0, &act.1));
    let sending = said::message(id, said_there.as_ref(), (context, None));
    let answered = reach(front, task, || front.agent.send(sending.clone())).await?;
    let agent_task = match answered {
        SendMessageResponse::Task(agent_task) => agent_task,
        SendMessageResponse::Message(message) => {
            end(front, task, Become::Answers(said::content(&message.parts))).await?;
            return Ok(None);
        }
    };
    let sent = Sent {
        task: agent_task.id.clone(),
        context: agent_task.context_id.clone(),
        asked: 0,
        relayed: Vec::new(),
        question: None,
    };
    let kept = sent.clone();
    let given = front.was_given(task);
    front.state.change(|state| {
        // A task given back meanwhile is no longer the front's: it is not kept again.
        if !given {
            state.tasks.insert(task.to_owned(), kept.clone());
        }
        if let Some(thread) = thread {
            state.threads.insert(thread, kept.context);
        }
    })?;
    Ok(Some(sent))
}

/// Follows the agent's task for `task` until munus has its end.
async fn follow(front: &Fronted, task: &str, mut sent: Sent) -> Result<(), Halt> {
    let mut pause = FIRST;
    let mut reported = false;
    loop {
        let agent_task = reach(front, task, || front.agent.task(&sent.task, None)).await?;
        match becomes(&agent_task) {
            Some(Become::Working) | None => {
                if !reported {
                    act(front, task, ActName::Report, vec![task_pair(task)], None).await?;
                    reported = true;
                }
            }
            Some(Become::Asks(question, said_by)) => {
                sent = asked(front, task, sent, (question, said_by)).await?;
                pause = FIRST;
                continue;
            }
            Some(ended) => return end(front, task, ended).await,
        }
        // munus's end, a cancel or an expiry, is heard by a wait as the task's holder, which
        // holds no longer than the pause before the agent's task is read again.
        if ended_at_munus(front, task, pause).await?.is_some() {
            front.agent.cancel(&sent.task).await.ok();
            return Err(Halt::Gone);
        }
        let _relayed = relay(front, task, &mut sent).await?;
        pause = (pause * 2).min(LONGEST);
    }
}

/// Puts the agent's question to the sender on `task`, to be replied to by the task's deadline,
/// then waits as its holder until the task changes: a reply, sent on to the agent's same task, or
/// munus's end. Returns what is kept of the agent's task then.
async fn asked(
    front: &Fronted,
    task: &str,
    mut sent: Sent,
    (question, said_by): (Value, Option<String>),
) -> Result<Sent, Halt> {
    let seen = task_seen(front, task).await?;
    let to = seen
        .from
        .as_ref()
        .map_or_default(|from| from.as_str().to_owned());
    let deadline = seen.deadline.as_ref().map(|at| at.get().to_string());
    let mut declared = vec![json!(to), json!(["about", ["task", task]])];
    if let Some(deadline) = deadline {
        declared.push(json!(["reply_by", deadline]));
    }
    declared.push(json!(["turn", turn(task)]));
    // The agent's question is put to the sender once: while the agent still asks the same, a
    // message that joined meanwhile was said, not a reply, and the front waits for the next.
    if said_by.is_none() || sent.question != said_by {
        act(front, task, ActName::Send, declared, Some(question)).await?;
        sent.asked += 1;
        sent.question = said_by;
        keep(front, task, &sent)?;
    }
    // What joined before the wait, a reply among it, is sent on now: the wait answers only what
    // comes after what it names.
    let (relayed, mut seen) = relay(front, task, &mut sent).await?;
    if relayed > 0 {
        return Ok(sent);
    }
    loop {
        let joined = seen.joined_messages.len();
        let position = match &seen.position {
            Open::Known(position) => *position,
            Open::Unknown(_) => Position::InputRequired,
        };
        let waited = again(front, || {
            front.munus.changed(task, (joined, position), HELD)
        })
        .await?;
        if !matches!(waited, Waited::Changed(_) | Waited::NotEnded(_)) {
            front.agent.cancel(&sent.task).await.ok();
            return Err(Halt::Gone);
        }
        let (relayed, read) = relay(front, task, &mut sent).await?;
        if relayed > 0 || read.position != Open::Known(Position::InputRequired) {
            return Ok(sent);
        }
        seen = read;
    }
}

/// Sends the agent each message that joined `task` and that it has not been sent, in the order
/// they joined, to its same task in its own context: every message of the sender's, a reply to
/// the agent's question or not, known by what it is, never by where it falls. The front's own
/// messages are passed over. Each is counted handled in the state file once sent, so that none is
/// sent twice. Returns how many were sent, and the task as it was read for them, so that a wait
/// after names exactly what was handled.
async fn relay(
    front: &Fronted,
    task: &str,
    sent: &mut Sent,
) -> Result<(usize, wire::TaskSeen), Halt> {
    let seen = task_seen(front, task).await?;
    let mut count = 0;
    for id in &seen.joined_messages {
        let id = id.as_str();
        if sent.relayed.iter().any(|done| done == id) {
            continue;
        }
        let of = text(id)?;
        let read = again(front, || front.munus.read(Thing::Message(of.clone()))).await?;
        let Some(Seen::Message(message)) = read else {
            return Err(Halt::Unforeseen(format!(
                "{task}: its message {id} could not be read"
            )));
        };
        if message.author.as_str() != front.start.seat {
            let act = said::said_by(&message, id);
            let opaque = said::opaque(&front.start.space, (&act.0, &act.1));
            let content = message.text.as_ref().map(|text| text.value().clone());
            let on = (Some(sent.context.clone()), Some(sent.task.clone()));
            let sending = said::message(opaque, content.as_ref(), on);
            reach(front, task, || front.agent.send(sending.clone())).await?;
            count += 1;
        }
        sent.relayed.push(id.to_owned());
        keep(front, task, sent)?;
    }
    Ok((count, seen))
}

/// Keeps `sent` for `task` in the state file.
fn keep(front: &Fronted, task: &str, sent: &Sent) -> Result<(), Halt> {
    let kept = sent.clone();
    let given = front.was_given(task);
    front.state.change(|state| {
        // A task given back, or forgotten, meanwhile is not written back.
        if let Some(entry) = state.tasks.get_mut(task).filter(|_| !given) {
            *entry = kept;
        }
    })?;
    Ok(())
}

/// Returns a text of an id munus gave.
fn text(id: &str) -> Result<wire::Text, Halt> {
    wire::Text::new(id).map_err(|fault| Halt::Unforeseen(fault.to_string()))
}

/// Returns the first task of `sight`.
fn first_task(sight: &[Seen]) -> Option<wire::TaskSeen> {
    sight.iter().find_map(|seen| {
        if let Seen::Task(task) = seen {
            Some(task.clone())
        } else {
            None
        }
    })
}

/// Returns `task` as its holder reads it now.
async fn task_seen(front: &Fronted, task: &str) -> Result<wire::TaskSeen, Halt> {
    let of = text(task)?;
    let read = again(front, || front.munus.read(Thing::Task(of.clone()))).await?;
    read.as_ref()
        .and_then(|seen| first_task(std::slice::from_ref(seen)))
        .ok_or(Halt::Gone)
}

/// Waits on `task` as its holder for at most `pause`: none where it has not ended, else that it
/// ended.
async fn ended_at_munus(front: &Fronted, task: &str, pause: Duration) -> Result<Option<()>, Halt> {
    let seen = task_seen(front, task).await?;
    if seen.ending.is_some() {
        return Ok(Some(()));
    }
    let position = match seen.position {
        Open::Known(position) => position,
        Open::Unknown(_) => Position::Working,
    };
    let joined = seen.joined_messages.len();
    let seconds = u16::try_from(pause.as_secs().max(1)).unwrap_or(HELD);
    let waited = front.munus.changed(task, (joined, position), seconds).await;
    Ok(match waited {
        Ok(Waited::Ended(_) | Waited::Nothing) => Some(()),
        Ok(_) | Err(_) => None,
    })
}

/// Returns what the agent's task becomes at munus; none for a state that says nothing yet.
fn becomes(task: &Task) -> Option<Become> {
    let said = |message: &Option<Message>| {
        message
            .as_ref()
            .map(|message| said::content(&message.parts))
    };
    match task.status.state {
        TaskState::Submitted | TaskState::Working => Some(Become::Working),
        TaskState::Unspecified | TaskState::AuthRequired => None,
        TaskState::InputRequired => Some(Become::Asks(
            said(&task.status.message).unwrap_or_else(|| json!("")),
            (task.status.message.as_ref()).map(|message| message.message_id.clone()),
        )),
        TaskState::Completed => {
            let parts: Vec<a2a::Part> = (task.artifacts.iter().flatten())
                .flat_map(|artifact| artifact.parts.clone())
                .collect();
            Some(Become::Answers(if parts.is_empty() {
                said(&task.status.message).unwrap_or_else(|| json!(""))
            } else {
                said::content(&parts)
            }))
        }
        TaskState::Rejected => Some(Become::Refuses("declined", said(&task.status.message))),
        TaskState::Canceled => Some(Become::Refuses("declined", None)),
        TaskState::Failed => Some(Become::Refuses("failed", said(&task.status.message))),
    }
}

/// Makes `task`'s end at munus as `ended` says, and forgets it.
async fn end(front: &Fronted, task: &str, ended: Become) -> Result<(), Halt> {
    match ended {
        Become::Working | Become::Asks(..) => return Ok(()),
        Become::Answers(content) => {
            act(
                front,
                task,
                ActName::Answer,
                vec![task_pair(task)],
                Some(content),
            )
            .await?;
        }
        Become::Refuses(reason, word) => {
            if let Some(word) = word {
                let seen = task_seen(front, task).await?;
                let to = seen
                    .from
                    .as_ref()
                    .map_or_default(|from| from.as_str().to_owned());
                let declared = vec![
                    json!(to),
                    json!(["about", ["task", task]]),
                    json!(["turn", turn(task)]),
                ];
                act(front, task, ActName::Send, declared, Some(word)).await?;
            }
            let declared = vec![json!(["reason", reason]), task_pair(task)];
            act(front, task, ActName::Refuse, declared, None).await?;
        }
    }
    // The turn the task was pulled in ends with it, so that the seat holds no turn it is done with.
    let _ended = act(front, task, ActName::Attend, vec![json!(turn(task))], None).await;
    forget(front, task)
}

/// Returns the turn `task` is pulled in: its own, so that each task held at the agent is shown
/// and ended apart, and each act on it names it.
fn turn(task: &str) -> String {
    format!("front-{task}")
}

/// Forgets `task` in the state file.
fn forget(front: &Fronted, task: &str) -> Result<(), Halt> {
    front.state.change(|state| {
        state.tasks.remove(task);
    })?;
    Ok(())
}

/// Makes the act `name` on `task`, under an id of its own made from the task and the act, so that
/// it is the same act when made again; one munus refuses as already made counts as made.
async fn act(
    front: &Fronted,
    task: &str,
    name: ActName,
    declared: Vec<Value>,
    content: Option<Value>,
) -> Result<(), Halt> {
    let word = serde_json::to_value(name)
        .ok()
        .and_then(|word| word.as_str().map(str::to_owned))
        .unwrap_or_default();
    let count = front
        .state
        .kept()
        .tasks
        .get(task)
        .map_or(0, |sent| sent.asked);
    let id = format!("front-{task}-{word}-{count}");
    let made = again(front, || {
        front
            .munus
            .act((name, &id), declared.clone(), content.clone())
    })
    .await;
    match made {
        // An act munus refuses as made already, on a task closed by it, counts as made.
        Ok(_) | Err(Halt::Refused(wire::Reason::Closed, _)) => Ok(()),
        Err(halt) => Err(halt),
    }
}

/// Makes `call` to munus until it is answered, waiting what munus asks between: a held call cut
/// at a drain or at its credential's end is made again, never a failure.
async fn again<T, F: std::future::Future<Output = Result<T, Missed>>>(
    front: &Fronted,
    call: impl Fn() -> F,
) -> Result<T, Halt> {
    let mut tries = 0_u32;
    loop {
        match call().await {
            Ok(answer) => {
                front.back();
                return Ok(answer);
            }
            Err(Missed::Later(pause)) => {
                tries = tries.saturating_add(1);
                front
                    .away(pause, tries)
                    .await
                    .map_err(|_| Halt::FrontEnds)?;
            }
            Err(Missed::Refused(reason, said)) => return Err(Halt::Refused(reason, said)),
            Err(Missed::Unmade(why)) => return Err(Halt::Unforeseen(why)),
            Err(Missed::Ended(refusal)) => {
                front.end(refusal);
                return Err(Halt::FrontEnds);
            }
        }
    }
}

/// Calls the agent with `call` until it answers, with backoff from a second to thirty, while the
/// front runs: an agent out of reach keeps its task; munus's deadline ends it there.
async fn reach<T, F: std::future::Future<Output = Result<T, crate::Failed>>>(
    front: &Fronted,
    task: &str,
    call: impl Fn() -> F,
) -> Result<T, Halt> {
    let mut pause = FIRST;
    let mut refused = false;
    loop {
        match call().await {
            Ok(answer) => return Ok(answer),
            Err(crate::Failed::Rejected { code, .. }) if code == TASK_NOT_FOUND => {
                return Err(Halt::Forgotten);
            }
            // An answer in no shape the front reads is no outage that a wait mends.
            Err(crate::Failed::NotTheShape(said)) => {
                return Err(Halt::Unforeseen(format!(
                    "{task}: the agent's answer: {said}"
                )));
            }
            Err(failed) => {
                let file = front.start.agent_token.to_string_lossy();
                if let Some(refusal) = super::ending::unmendable(&failed, &mut refused, &file) {
                    front.end(refusal);
                    return Err(Halt::FrontEnds);
                }
                if refused {
                    // The credential was refused once: its file is read again at the next call,
                    // made at once, and a second refusal ends the front.
                    continue;
                }
                front.told(task, &failed);
                if ended_at_munus(front, task, pause).await?.is_some() {
                    return Err(Halt::Gone);
                }
                pause = (pause * 2).min(LONGEST);
            }
        }
    }
}

/// The code of A2A's `TaskNotFoundError` over JSON-RPC (§5.4).
const TASK_NOT_FOUND: i64 = -32_001;
