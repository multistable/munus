// SPDX-License-Identifier: Apache-2.0
//! How a task's messages, status and artifact are written as A2A writes them: what every message
//! of one task is written with, since when its status stands, the conversation it is in, and the
//! order of each message's parts as its sender gave them.

use std::collections::BTreeMap;

use a2a::{Artifact, Message, Role, TaskState};
use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use wire::{MessageSeen, Natural, TaskSeen, Text};

use super::{EXPIRED, Told};
use crate::parts::parts;

/// What every message of one task's answer is written with.
pub(super) struct Writing<'a> {
    /// The task, as the caller is shown it.
    pub(super) task: &'a TaskSeen,
    /// Its id.
    pub(super) id: &'a Text,
    /// The conversation it is in, as [`context`] gives it of the message that opened it. A message
    /// that joined it is in a thread of its own, the task's, and is written with this one all the
    /// same, since a client of A2A knows one for the whole task.
    pub(super) context: &'a Text,
}

impl Writing<'_> {
    /// Returns the message `id`, which says `said`, as A2A writes it: its id the one its client made
    /// before it sent it, which is its act's, so that the client knows its own message again; its
    /// role the user's where the task's sender said it, and else the agent's.
    pub(super) fn message(&self, id: &Text, said: &MessageSeen) -> Message {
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
    pub(super) fn expired(&self) -> Message {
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
    pub(super) fn since(&self, state: &TaskState, asked_at: Option<Natural>) -> Option<Natural> {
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
pub(super) fn artifact(id: &Text, said: &MessageSeen) -> Artifact {
    Artifact {
        artifact_id: id.as_str().to_owned(),
        name: None,
        description: None,
        parts: parts(said.text.as_ref()),
        metadata: None,
        extensions: None,
    }
}

/// Returns `at`, in the store's seconds, as A2A's types write a time; none where it is past what
/// they hold.
pub(crate) fn instant(at: Option<Natural>) -> Option<Value> {
    time(at).and_then(|at| serde_json::to_value(at).ok())
}

/// Returns `at`, in the store's seconds, as A2A's types hold a time; none where it is past what they
/// do.
pub(super) fn time(at: Option<Natural>) -> Option<DateTime<Utc>> {
    let seconds = i64::try_from(at?.get()).ok()?;
    DateTime::from_timestamp(seconds, 0)
}
