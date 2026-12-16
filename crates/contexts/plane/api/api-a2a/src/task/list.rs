// SPDX-License-Identifier: Apache-2.0
//! A caller's tasks at an agent, listed (A2A 1.0, §3.1.4): the tasks the caller sent to the agent,
//! read as its own seat (`Speak::tasks_sent`), so that it is never shown another's, and none it is
//! not shown is listed or counted; filtered by the conversation, the state and the time of the
//! status `GetTask` gives each; newest status first, then by the task's id; and a page of them
//! written as `GetTask` writes each, read in one call (`Speak::tasks_with_messages`).
//!
//! A page's token holds the key of the last task given, its status time and its id, and a digest
//! of that key with the caller's principal and seat, the agent and the filters: it finds a token
//! that was damaged, or made for another caller, agent or filters, each refused with the same
//! words. It protects nobody's tasks, since every page is read with the caller's own rights: a token
//! written by hand lists only its writer's own. The next page is the tasks strictly after the key,
//! so a task that changes between two pages, whose status time only grows, is listed at most once
//! in a pass, and every task that does not change, exactly once.

use std::cmp::Reverse;

use a2a::{ListTasksResponse, TaskState};
use chrono::{DateTime, Utc};
use machine::{Naming, SentTask, Speak};
use serde_json::{Map, Value};
use wire::{MadeAs, Natural, Read, Text, Thing};

use super::state::standing;
use super::writing::{Writing, time};
use super::{HISTORY, counted};
use crate::address::Agent;
use crate::call::Serving;
use crate::caller::Caller;
use crate::refused::Refused;

/// How many tasks a page holds where the call names no number (A2A 1.0, `ListTasksRequest`).
const PAGE: usize = 50;

/// The most tasks a page holds.
const MOST: usize = 100;

/// The longest name of a conversation a list is filtered by, as long as a send's `context`.
const CONTEXT: usize = 256;

/// What a page's token begins with: the form of its key, version 1.
const TOKEN: &str = "l1.";

/// What a token that is not one this list gave this caller is refused with.
const UNTOKENED: &str =
    "it is a token a list of this agent gave this caller, with the same filters";

/// What a call to list tasks asks (A2A 1.0, §3.1.4).
struct Listing {
    /// The conversation its tasks are in, where it names one.
    context: Option<Text>,
    /// The state of their status, where it names one.
    state: Option<TaskState>,
    /// The time their status is at or after, where it names one.
    after: Option<DateTime<Utc>>,
    /// How many tasks a page holds.
    size: usize,
    /// The token of the page before, where it names one.
    token: Option<String>,
    /// How many of its newest messages each task's history carries, at most.
    history: usize,
    /// Whether each task carries its artifacts.
    artifacts: bool,
}

impl Listing {
    /// Returns what `named`, the parameters of either binding, asks for.
    ///
    /// # Errors
    ///
    /// [`Refused::InvalidParameters`] naming the first field that does not read.
    fn read(named: &Map<String, Value>) -> Result<Self, Refused> {
        let given = |field: &str| named.get(field).filter(|value| !value.is_null());
        let history = given("historyLength").map(|length| {
            counted(length).ok_or_else(|| {
                let form = format!("it is a whole number from 0 to {}", i32::MAX);
                invalid("historyLength", form)
            })
        });
        Ok(Self {
            context: given("contextId").map(conversation).transpose()?,
            state: given("status").map(state).transpose()?.flatten(),
            after: given("statusTimestampAfter").map(after).transpose()?,
            size: given("pageSize").map(size).transpose()?.unwrap_or(PAGE),
            token: given("pageToken").map(token).transpose()?.flatten(),
            history: history.transpose()?.unwrap_or(HISTORY),
            artifacts: given("includeArtifacts")
                .map(artifacts)
                .transpose()?
                .unwrap_or(false),
        })
    }

    /// Returns the digest of the key `(at, id)` of a page's last task, for `caller` at `agent`
    /// and these filters, in hexadecimal.
    fn digest(&self, caller: &Caller, agent: &Agent, (at, id): (u64, &str)) -> String {
        let state = self
            .state
            .as_ref()
            .map(|state| serde_json::to_value(state).ok());
        let bound = serde_json::json!([
            caller.principal.as_str(),
            caller.seat.as_str(),
            agent.seat(),
            self.context.as_ref().map(Text::as_str),
            state,
            self.after.map(|after| after.to_rfc3339()),
            at,
            id,
        ]);
        hex(&hmac_sha256::Hash::hash(bound.to_string().as_bytes()))
    }

    /// Returns the token of the page that ends at the key `(at, id)`.
    fn token(&self, caller: &Caller, agent: &Agent, (at, id): (u64, &str)) -> String {
        let digest = self.digest(caller, agent, (at, id));
        format!("{TOKEN}{at}.{}.{digest}", hex(id.as_bytes()))
    }

    /// Returns the key the token of the page before holds, where there is one.
    ///
    /// # Errors
    ///
    /// [`Refused::InvalidParameters`], naming `pageToken`, where it is no token this list gave this
    /// caller at this agent with these filters: the same for each cause.
    fn after_key(&self, caller: &Caller, agent: &Agent) -> Result<Option<(u64, String)>, Refused> {
        let Some(token) = &self.token else {
            return Ok(None);
        };
        let refused = || invalid("pageToken", UNTOKENED.to_owned());
        let mut fields = token.strip_prefix(TOKEN).ok_or_else(refused)?.split('.');
        let (Some(at), Some(id), Some(digest), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(refused());
        };
        let at: u64 = (at.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| at.parse().ok())
            .flatten()
            .ok_or_else(refused)?;
        let id = unhex(id)
            .and_then(|id| String::from_utf8(id).ok())
            .ok_or_else(refused)?;
        if self.digest(caller, agent, (at, &id)) != digest {
            return Err(refused());
        }
        Ok(Some((at, id)))
    }
}

impl<M: Speak> Serving<M> {
    /// Returns the tasks `caller` sent to `agent` that `named` asks for, a page of them, as A2A's
    /// `ListTasks` answers.
    ///
    /// # Errors
    ///
    /// What `named` is refused for, its token among it; and what the machine took to no answer.
    pub(crate) async fn listed(
        &self,
        agent: &Agent,
        caller: &Caller,
        named: &Map<String, Value>,
    ) -> Result<Value, Refused> {
        let asked = Listing::read(named)?;
        let after_key = asked.after_key(caller, agent)?;
        let fault = || Refused::Munus(wire::Reason::InternalError, None);
        let to = Text::new(&agent.seat()).map_err(|_| fault())?;
        let read = Read::new(MadeAs::Seat(caller.seat.clone()), Thing::Seat(to));
        let naming = if asked.context.is_some() {
            Naming::Conversations
        } else {
            Naming::Nothing
        };
        let sent = (self
            .machine
            .tasks_sent(&caller.principal, &read, naming)
            .await)
            .map_err(|failed| self.failed(&failed))?;
        let mut kept = kept(&asked, &sent.tasks);
        kept.sort_by_key(|(at, id)| Reverse((*at, id.as_str().as_bytes().to_vec())));
        let total = kept.len();
        let from = after_key.map_or(0, |(at, id)| {
            kept.partition_point(|(each, named)| {
                (*each, named.as_str().as_bytes()) >= (at, id.as_bytes())
            })
        });
        let page: Vec<&(u64, Text)> = kept.iter().skip(from).take(asked.size).collect();
        let more = from.saturating_add(page.len()) < total;
        let ids: Vec<Text> = page.iter().map(|(_, id)| id.clone()).collect();
        let newest = asked.history.saturating_add(1);
        let wholes = (self
            .machine
            .tasks_with_messages(&caller.principal, &read, (&ids, newest)))
        .await
        .map_err(|failed| self.failed(&failed))?;
        let mut tasks = Vec::with_capacity(wholes.len());
        for (id, whole) in ids.iter().zip(wholes) {
            let Some(whole) = whole else {
                continue;
            };
            let mut written = self
                .write(agent, caller, (id, asked.history), whole)
                .await?
                .task;
            if let Some(task) = written.as_object_mut() {
                if asked.artifacts {
                    task.entry("artifacts")
                        .or_insert_with(|| Value::Array(Vec::new()));
                } else {
                    task.remove("artifacts");
                }
            }
            tasks.push(written);
        }
        let next_page_token = match page.last() {
            Some((at, id)) if more => asked.token(caller, agent, (*at, id.as_str())),
            Some(_) | None => String::new(),
        };
        let answer = ListTasksResponse {
            tasks: Vec::new(),
            next_page_token,
            page_size: i32::try_from(asked.size).map_err(|_| fault())?,
            total_size: i32::try_from(total).map_err(|_| fault())?,
        };
        let mut answer = serde_json::to_value(answer).map_err(|_| fault())?;
        if let Some(listed) = answer.get_mut("tasks") {
            *listed = Value::Array(tasks);
        }
        Ok(answer)
    }
}

/// Returns the key of each of `tasks` that `asked` keeps by its filters: the time of its status, as
/// `GetTask` writes it, and its id.
fn kept(asked: &Listing, tasks: &[SentTask]) -> Vec<(u64, Text)> {
    let mut kept: Vec<(u64, Text)> = Vec::new();
    for sent in tasks {
        let id = &sent.id;
        let Some((state, _)) = standing(&sent.task) else {
            continue;
        };
        let context = sent.context.clone().unwrap_or_else(|| id.clone());
        let writing = Writing {
            task: &sent.task,
            id,
            context: &context,
        };
        let at = (writing.since(&state, sent.asked_at.clone())).map_or(0, |at: Natural| at.get());
        let matches = asked
            .context
            .as_ref()
            .is_none_or(|named| Some(named) == sent.context.as_ref())
            && asked.state.as_ref().is_none_or(|named| *named == state)
            && asked
                .after
                .is_none_or(|after| time(Some(Natural::from(at))).is_some_and(|at| at >= after));
        if matches {
            kept.push((at, id.clone()));
        }
    }
    kept
}

/// Returns the conversation `value` names, a text of 1 to [`CONTEXT`] characters.
fn conversation(value: &Value) -> Result<Text, Refused> {
    (value.as_str())
        .filter(|context| (1..=CONTEXT).contains(&context.chars().count()))
        .and_then(|context| Text::new(context).ok())
        .ok_or_else(|| {
            invalid(
                "contextId",
                format!("it is a text of 1 to {CONTEXT} characters"),
            )
        })
}

/// Returns the state `value` names by A2A's name; none for `TASK_STATE_UNSPECIFIED`.
fn state(value: &Value) -> Result<Option<TaskState>, Refused> {
    match serde_json::from_value::<TaskState>(value.clone()) {
        Ok(TaskState::Unspecified) => Ok(None),
        Ok(state) => Ok(Some(state)),
        Err(_) => Err(invalid(
            "status",
            "it is a state of A2A's, such as TASK_STATE_WORKING".to_owned(),
        )),
    }
}

/// Returns the time `value` writes in RFC 3339.
fn after(value: &Value) -> Result<DateTime<Utc>, Refused> {
    (value.as_str())
        .and_then(|time| DateTime::parse_from_rfc3339(time).ok())
        .map(|time| time.with_timezone(&Utc))
        .ok_or_else(|| {
            invalid(
                "statusTimestampAfter",
                "it is a time of RFC 3339".to_owned(),
            )
        })
}

/// Returns the size of a page `value` writes, from 1 to [`MOST`].
fn size(value: &Value) -> Result<usize, Refused> {
    counted(value)
        .filter(|size| (1..=MOST).contains(size))
        .ok_or_else(|| invalid("pageSize", format!("it is a whole number from 1 to {MOST}")))
}

/// Returns the token `value` is; none where it is empty, which a last page gives.
fn token(value: &Value) -> Result<Option<String>, Refused> {
    match value {
        Value::String(token) if token.is_empty() => Ok(None),
        Value::String(token) => Ok(Some(token.clone())),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            Err(invalid("pageToken", UNTOKENED.to_owned()))
        }
    }
}

/// Returns whether `value` asks for artifacts: a boolean, or as a path's query has it, a text of
/// one.
fn artifacts(value: &Value) -> Result<bool, Refused> {
    match value {
        Value::Bool(artifacts) => Ok(*artifacts),
        Value::String(artifacts) if artifacts == "true" => Ok(true),
        Value::String(artifacts) if artifacts == "false" => Ok(false),
        Value::Null | Value::String(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            Err(invalid(
                "includeArtifacts",
                "it is true or false".to_owned(),
            ))
        }
    }
}

/// Returns the refusal of the field `field`, which is not `form`.
fn invalid(field: &'static str, form: String) -> Refused {
    Refused::InvalidParameters(field, form)
}

/// Returns `bytes` in lowercase hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let digit = |nibble: u8| char::from_digit(u32::from(nibble), 16).unwrap_or('0');
        hex.push(digit(byte >> 4));
        hex.push(digit(byte & 0xf));
        hex
    })
}

/// Returns the bytes `text` writes in hexadecimal; none where it writes none.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| {
            text.get(at..at + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect()
}
