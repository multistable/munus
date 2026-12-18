// SPDX-License-Identifier: Apache-2.0
//! What the tests' agent does with a message, which is what the message's text begins with:
//!
//! - `ask`, a question at once, then at once an answer of the reply; `ask in time`, a question at
//!   its first read; `ask silently`, a question with no words;
//!   `ask quickly`, whose reply is answered half a second late, the task done meanwhile; a message
//!   on the task that begins `note` is taken as said and leaves the question open, and one that
//!   says `refuse` is refused and leaves it open too; one that says `chat`, on any task, is
//!   answered with a message, [`CHATS`], and leaves the task as it was;
//! - `sign in`, at once a wait for an authorization, with words, until the agent is told to finish;
//! - `reject` and `fail`, at its first read; `break`, a failure in the answer itself;
//! - `slow`, work until the agent is told to finish, or the task is canceled;
//! - `now`, an answer at once; `purge`, one whose task is then forgotten; `huge`, an answer at once past 1 MiB;
//! - `talk`, an answer in a message, with no task; `talk late`, one once told to finish; `talk deep`,
//!   one whose data is nested [`DEEP`] levels;
//! - `vanish`, a task forgotten at its first read, as by an agent that restarted in between;
//! - `refuse`, an error for good; `garble`, an answer in no shape; `mumble`, one that holds the
//!   words [`MARKED`] where a task should be;
//! - any other text, answered `done: <text>` at its first read.
//!
//! A message on a task that ended is refused, as the specification says. Where it keeps ids, a
//! message id it has seen gives back the task it opened.

use std::collections::BTreeMap;
use std::time::Duration;

use serde_json::{Value, json};

use super::Ids;

/// Words an unreadable answer holds, which no log may.
pub const MARKED: &str = "jane doe 4711";

/// What the agent says in a message, in answer to one on a task.
pub const CHATS: &str = "warm like tea, or like wool?";

/// How deep the data of `talk deep` is nested: with the five levels of a JSON-RPC answer around it,
/// 127, the deepest that JSON is read.
pub const DEEP: usize = 122;

/// What the agent says to a call: its result, or an error.
pub type Said = Result<Value, Error>;

/// An error of A2A's, as each binding writes it.
#[derive(Clone, Copy, Debug)]
pub struct Error {
    /// Its code over JSON-RPC.
    pub code: i64,
    /// Its reason over HTTP+JSON.
    pub reason: &'static str,
    /// Its status there.
    pub status: u16,
    /// What it says.
    pub says: &'static str,
}

/// The agent does not know the task.
const NOT_FOUND: Error = Error {
    code: -32_001,
    reason: "TASK_NOT_FOUND",
    status: 404,
    says: "Task not found",
};

/// The agent does not do this.
const UNSUPPORTED: Error = Error {
    code: -32_004,
    reason: "UNSUPPORTED_OPERATION",
    status: 400,
    says: "not here",
};

/// One of the agent's tasks.
#[derive(Clone, Debug)]
struct Kept {
    /// Its context.
    context: String,
    /// What it was asked, first.
    said: String,
    /// Its state.
    state: &'static str,
    /// The reply to its question, where one came.
    reply: Option<String>,
}

/// What the agent works on.
#[derive(Debug)]
pub struct Works {
    /// Its tasks, by id.
    tasks: BTreeMap<String, Kept>,
    /// The task each message id opened.
    ids: BTreeMap<String, String>,
    /// Whether it keeps those.
    keeps: Ids,
    /// How many tasks and conversations it opened.
    opened: usize,
    /// What it does with what it works on until it is told to finish.
    late: Late,
}

/// What the agent does with what it works on until it is told to finish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Late {
    /// It works on.
    WorksOn,
    /// It finishes it.
    Finishes,
}

/// What a message's text asks.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a>(&'a str);

impl Text<'_> {
    /// Whether its answer waits until the agent is told to finish.
    pub fn late(self) -> bool {
        self.0.starts_with("talk late")
    }
}

/// The text of the message `params` send, empty for another call.
pub fn works(params: &Value) -> Text<'_> {
    let text = &params["message"]["parts"][0]["text"];
    Text(text.as_str().unwrap_or_default())
}

/// How long the answer to the call with `params` takes: half a second for the reply `quickly`.
pub fn after(params: &Value) -> Duration {
    if works(params).0.starts_with("quickly") {
        Duration::from_millis(500)
    } else {
        Duration::ZERO
    }
}

impl Works {
    /// Nothing yet, its message ids kept where `keeps` says.
    pub const fn keeping(keeps: Ids) -> Self {
        Self {
            tasks: BTreeMap::new(),
            ids: BTreeMap::new(),
            keeps,
            opened: 0,
            late: Late::WorksOn,
        }
    }

    /// How many tasks it opened.
    pub const fn opened(&self) -> usize {
        self.opened
    }

    /// The contexts of its tasks, each once.
    pub fn contexts(&self) -> Vec<String> {
        let mut contexts: Vec<String> = (self.tasks.values())
            .map(|kept| kept.context.clone())
            .collect();
        contexts.sort();
        contexts.dedup();
        contexts
    }

    /// Forgets every task and message id.
    pub fn forget(&mut self) {
        self.tasks.clear();
        self.ids.clear();
    }

    /// Finishes what it works on until it is told to, from now on.
    pub const fn finish(&mut self) {
        self.late = Late::Finishes;
    }

    /// Whether it was told to.
    pub fn finishes(&self) -> bool {
        self.late == Late::Finishes
    }

    /// Returns what it says to the call of `method` with `params`.
    pub fn answer(&mut self, method: &str, params: &Value) -> Said {
        let id = params["id"].as_str().unwrap_or_default().to_owned();
        match method {
            "SendMessage" => self.sent(&params["message"], works(params).0),
            "GetTask" => {
                let late = self.late;
                let kept = self.tasks.get_mut(&id).ok_or(NOT_FOUND)?;
                if kept.said == "vanish" {
                    self.tasks.remove(&id);
                    return Err(NOT_FOUND);
                }
                kept.moved(late);
                Ok(kept.task(&id))
            }
            "CancelTask" => {
                let kept = self.tasks.get_mut(&id).ok_or(NOT_FOUND)?;
                kept.state = "TASK_STATE_CANCELED";
                Ok(kept.task(&id))
            }
            _ => Err(UNSUPPORTED),
        }
    }

    /// Returns what it says to `message`, whose text is `text`: the task it opened or joined, or
    /// words with no task.
    fn sent(&mut self, message: &Value, text: &str) -> Said {
        if let Some(task) = message["taskId"].as_str() {
            let kept = self.tasks.get_mut(task).ok_or(NOT_FOUND)?;
            return kept.joined(task, text);
        }
        match text {
            "refuse" => return Err(UNSUPPORTED),
            "garble" => return Ok(json!({ "neither": "a task nor a message" })),
            "mumble" => return Ok(json!({ "task": MARKED })),
            _ => {}
        }
        let id = message["messageId"].as_str().unwrap_or_default().to_owned();
        if let (Ids::Kept, Some(task)) = (self.keeps, self.ids.get(&id)) {
            return Ok(json!({ "task": self.tasks.get(task).ok_or(NOT_FOUND)?.task(task) }));
        }
        self.opened += 1;
        let number = self.opened;
        let context = (message["contextId"].as_str())
            .map_or_else(|| format!("agent-context-{number}"), str::to_owned);
        if text.starts_with("talk") {
            let part = if text == "talk deep" {
                json!({ "data": (0..DEEP).fold(Value::Null, |within, _| json!([within])) })
            } else {
                json!({ "text": format!("said: {text}") })
            };
            let said = json!({ "messageId": format!("agent-message-{number}"), "contextId": context, "role": "ROLE_AGENT", "parts": [part] });
            return Ok(json!({ "message": said }));
        }
        let task = format!("agent-task-{number}");
        let kept = Kept {
            context,
            said: text.to_owned(),
            state: match text {
                "now" | "purge" | "huge" => "TASK_STATE_COMPLETED",
                _ if text.starts_with("break") => "TASK_STATE_FAILED",
                "sign in" => "TASK_STATE_AUTH_REQUIRED",
                "ask" | "ask silently" => "TASK_STATE_INPUT_REQUIRED",
                _ => "TASK_STATE_WORKING",
            },
            reply: None,
        };
        let said = kept.task(&task);
        if text != "purge" {
            self.tasks.insert(task.clone(), kept);
        }
        self.ids.insert(id, task);
        Ok(json!({ "task": said }))
    }
}

impl Kept {
    /// Takes the message that says `text` on it, under its id `id`: the reply to its question, but
    /// for a `note` or a `chat`; refused where it says `refuse`, and once the task has ended.
    fn joined(&mut self, id: &str, text: &str) -> Said {
        let open = [
            "TASK_STATE_WORKING",
            "TASK_STATE_INPUT_REQUIRED",
            "TASK_STATE_AUTH_REQUIRED",
        ];
        if text == "refuse" || !open.contains(&self.state) {
            return Err(UNSUPPORTED);
        }
        if text == "chat" {
            let said = json!({ "messageId": format!("{id}-chat"), "contextId": self.context, "role": "ROLE_AGENT", "parts": [{ "text": CHATS }] });
            return Ok(json!({ "message": said }));
        }
        if !text.starts_with("note") {
            self.reply = Some(text.to_owned());
            self.state = if self.said.starts_with("ask") && !text.starts_with("quickly") {
                "TASK_STATE_COMPLETED"
            } else {
                "TASK_STATE_WORKING"
            };
        }
        let said = self.task(id);
        if text.starts_with("quickly") {
            self.state = "TASK_STATE_COMPLETED";
        }
        Ok(json!({ "task": said }))
    }

    /// Moves it on, as its first words say, at a read, what is `late` as the agent does with it.
    fn moved(&mut self, late: Late) {
        let works_on = late == Late::WorksOn;
        let waits = self.state == "TASK_STATE_AUTH_REQUIRED" && !works_on;
        if self.state != "TASK_STATE_WORKING" && !waits {
            return;
        }
        self.state = match (self.said.as_str(), &self.reply) {
            (said, _) if said.starts_with("slow") && works_on => "TASK_STATE_WORKING",
            (said, _) if said.starts_with("sign in") && works_on => "TASK_STATE_AUTH_REQUIRED",
            (said, None) if said.starts_with("ask") => "TASK_STATE_INPUT_REQUIRED",
            ("reject", _) => "TASK_STATE_REJECTED",
            ("fail", _) => "TASK_STATE_FAILED",
            _ => "TASK_STATE_COMPLETED",
        };
    }

    /// Returns it as A2A writes it, under its id `id`.
    fn task(&self, id: &str) -> Value {
        let word = |text: &str| json!({ "messageId": format!("{id}-word"), "role": "ROLE_AGENT", "parts": [{ "text": text }] });
        let mut task =
            json!({ "id": id, "contextId": self.context, "status": { "state": self.state } });
        match self.state {
            "TASK_STATE_INPUT_REQUIRED" if self.said != "ask silently" => {
                task["status"]["message"] = word("which tone?");
            }
            "TASK_STATE_AUTH_REQUIRED" => {
                task["status"]["message"] = word("sign in at https://agents.example/in");
            }
            "TASK_STATE_REJECTED" => task["status"]["message"] = word("not mine to do"),
            "TASK_STATE_FAILED" => task["status"]["message"] = word("it broke"),
            "TASK_STATE_COMPLETED" => {
                let said = (self.reply.as_ref()).map_or_else(
                    || self.said.clone(),
                    |reply| format!("{} {reply}", self.said),
                );
                let text = if self.said == "huge" {
                    "x".repeat(1_048_576)
                } else {
                    format!("done: {said}")
                };
                task["artifacts"] = json!([{ "artifactId": "a1", "parts": [{ "text": text }] }]);
            }
            _ => {}
        }
        task
    }
}
