// SPDX-License-Identifier: Apache-2.0
//! What each state of the agent's task becomes at munus, as the guide's table says, and the words a
//! sender reads where the front has no more of the agent's to pass on: each names what stopped the
//! task, and what its sender can do.

use a2a::{Message, Part, Task, TaskState, TaskStatus};
use serde_json::{Value, json};
use wire::{BODY_BOUND, Reason, Refusal};

use super::super::{said, word};
use super::reach::Final;
use crate::ForGood;

/// What a state of the agent's task becomes at munus.
#[derive(Debug, PartialEq)]
pub(super) enum Become {
    /// The task stays open: the agent works on it, or waits for what this says.
    Open(Option<Waits>),
    /// The agent has its end.
    Ended(End),
}

/// What the agent waits for.
#[derive(Debug, PartialEq)]
pub(super) struct Waits {
    /// What it is.
    pub(super) wanted: Wanted,
    /// The agent's words, put to the sender, or the front's that it gave none.
    pub(super) says: Value,
    /// What tells them from the agent's other words: the id of its message, else when its status
    /// was, else [`Wanted::word`].
    pub(super) key: String,
}

/// What an agent waits for of others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wanted {
    /// The sender's reply: munus's question, which the task waits on.
    Reply,
    /// An authorization, made outside A2A: the sender is told, and the task waits on no reply,
    /// which is no place for a credential.
    Authorization,
}

impl Wanted {
    /// What it is called, in the key of words with nothing to tell them from others.
    const fn word(self) -> &'static str {
        match self {
            Self::Reply => "input",
            Self::Authorization => "authorization",
        }
    }

    /// What the sender is told where the agent gave no words.
    const fn wordless(self) -> &'static str {
        match self {
            Self::Reply => "The agent asks for input, and gave no words.",
            Self::Authorization => "The agent waits for an authorization, and gave no words.",
        }
    }
}

/// Whether `key` is of words with nothing to tell them from others: they are told apart by what was
/// said since.
pub(super) fn unnamed(key: &str) -> bool {
    key == Wanted::Reply.word() || key == Wanted::Authorization.word()
}

/// The agent's end of its task.
#[derive(Debug, PartialEq)]
pub(super) enum End {
    /// It answered, saying this: munus's `answer`.
    Answers(Value),
    /// It declined or failed, for this reason, with its last word: a message, then munus's
    /// `refuse`.
    Refuses(&'static str, Option<Value>),
}

/// Returns what the agent's `task` becomes at munus.
pub(super) fn becomes(task: &Task) -> Become {
    let says =
        |message: &Option<Message>| (message.as_ref()).map(|message| said::content(&message.parts));
    let word = says(&task.status.message);
    match task.status.state {
        TaskState::Submitted | TaskState::Working | TaskState::Unspecified => Become::Open(None),
        TaskState::InputRequired => Become::Open(Some(waits(Wanted::Reply, word, &task.status))),
        TaskState::AuthRequired => {
            Become::Open(Some(waits(Wanted::Authorization, word, &task.status)))
        }
        TaskState::Completed => {
            let parts: Vec<Part> = (task.artifacts.iter().flatten())
                .flat_map(|artifact| artifact.parts.clone())
                .collect();
            Become::Ended(End::Answers(if parts.is_empty() {
                word.unwrap_or_else(|| json!(""))
            } else {
                said::content(&parts)
            }))
        }
        TaskState::Rejected => Become::Ended(End::Refuses("declined", word)),
        TaskState::Canceled => Become::Ended(End::Refuses("declined", None)),
        TaskState::Failed => Become::Ended(End::Refuses("failed", word)),
    }
}

/// Returns what the agent waits for, `wanted`, with its words, `word`, as its `status` has them. A
/// status with no words is the same wait however often it is read.
fn waits(wanted: Wanted, word: Option<Value>, status: &TaskStatus) -> Waits {
    let named = (status.message.as_ref()).and_then(|message| {
        (Some(message.message_id.clone()).filter(|id| !id.is_empty()))
            .or_else(|| status.timestamp.map(|at| at.to_rfc3339()))
    });
    Waits {
        wanted,
        says: word.unwrap_or_else(|| json!(wanted.wordless())),
        key: named.unwrap_or_else(|| wanted.word().to_owned()),
    }
}

/// What a sender can do about a task the agent may have done part of.
const MAYBE: &str = "It may have done part of the task: send it again if doing it twice is safe.";

/// Returns what the sender is told where the front never sent its task on: munus did not show its
/// message, as `refusal` says where it gave one.
pub(super) fn uncarried(refusal: Option<&Refusal>) -> String {
    let why = refusal.map_or_else(String::new, |refusal| format!(": {}", word(refusal)));
    format!("The front could not carry this task to the agent{why}.")
}

/// How much of the agent's own words of a refusal its sender is told.
const WORDS: usize = 1_000;

/// Returns what the sender is told where the agent came to `never` when asked `what`.
pub(super) fn unanswered(never: &Final, what: &str) -> String {
    match never {
        Final::Unknown => format!("The agent no longer knows this task. {MAYBE}"),
        Final::Never(ForGood::Refused { named, said }) => {
            let said = said.as_ref().map_or_else(String::new, |said| {
                let said: String = said.chars().take(WORDS).collect();
                format!(" It said: {said}")
            });
            format!("The agent refused {what}: {named}.{said}")
        }
        Final::Never(ForGood::TooLarge) => too_large(),
        Final::Never(ForGood::Unreadable { wanted, .. }) => {
            format!("The agent's answer is not {wanted} that the front can read. {MAYBE}")
        }
        Final::Never(ForGood::Uncallable) => {
            "The agent's address is not one the front can call.".to_owned()
        }
    }
}

/// Returns what the sender is told where munus refused `what` of the agent's, its answer or its
/// question, for good, as `refusal` says.
pub(super) fn untaken(what: &str, refusal: &Refusal) -> String {
    if *refusal.reason() == wire::Open::Known(Reason::TooLarge) {
        return too_large();
    }
    let reason = word(refusal);
    format!("The agent gave {what}, and munus did not take it: {reason}. {MAYBE}")
}

/// Returns what the sender is told where the agent said more than munus takes.
fn too_large() -> String {
    format!("The agent's answer is larger than munus takes, {BODY_BOUND} bytes. {MAYBE}")
}
