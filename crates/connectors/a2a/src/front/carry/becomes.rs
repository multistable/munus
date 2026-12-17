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
    /// The agent's words, put to the sender.
    pub(super) says: Value,
    /// What tells them from the agent's other words: the id of its message, else when its status
    /// was, else nothing.
    pub(super) key: String,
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
        TaskState::Submitted
        | TaskState::Working
        | TaskState::Unspecified
        | TaskState::AuthRequired => Become::Open(None),
        TaskState::InputRequired => Become::Open(Some(Waits {
            says: word.unwrap_or_else(|| json!("")),
            key: key(&task.status),
        })),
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

/// Returns what tells the words of `status` from the agent's other words.
fn key(status: &TaskStatus) -> String {
    let id = (status.message.as_ref()).map(|message| message.message_id.clone());
    id.filter(|id| !id.is_empty())
        .or_else(|| status.timestamp.map(|at| at.to_rfc3339()))
        .unwrap_or_default()
}

/// What a sender can do about a task the agent may have done part of.
const MAYBE: &str = "It may have done part of the task: send it again if doing it twice is safe.";

/// What the sender is told where the front could not carry its task, for a reason the log says.
pub(super) const UNFORESEEN: &str = "The front could not carry this task to the agent.";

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
