// SPDX-License-Identifier: Apache-2.0
//! An agent called at its interface: `SendMessage`, `GetTask` and `CancelTask`, each with
//! `A2A-Version: 1.0` and the agent's credential, written in the interface's binding.
//!
//! Over JSON-RPC (§9), each is a `POST` to the interface's URL of a request whose `method` is the
//! operation and whose `params` is its request, answered 200 with its `result` or its `error`. Over
//! HTTP+JSON (§11), a message is a `POST` to `/message:send`, a task a `GET` of `/tasks/<id>`, and a
//! cancel a `POST` to `/tasks/<id>:cancel`, each answered 200 with its result, an error another
//! status. Where the interface names a `tenant`, each request names it as it came (§8.3.2): in its
//! `tenant`, and over HTTP+JSON as the first segment of its path, `/<tenant>/message:send`.
//!
//! What comes back is read by `failed`, the one place that reads a code or a status.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use a2a::{
    CancelTaskRequest, GetTaskRequest, Message, SendMessageConfiguration, SendMessageRequest,
    SendMessageResponse, Task,
};
use egress::{Egress, Resolve, System};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::binding::Binding;
use crate::card::{Bearer, Header, Interface, VERSION};
use crate::failed::{Asked, Credential, Failed, ForGood, On, read, written};

/// What of a task's id, or of a tenant, is written as it is in a path: the unreserved characters
/// of RFC 3986.
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The time a message is given to be answered: none of its own. An agent may answer with a message
/// once its work is done, whatever `returnImmediately` asks (§3.2.2), so only whoever sent it knows
/// how long its answer is wanted, and drops the call then; what `egress` caps is the time to
/// connect.
const AS_LONG_AS_WANTED: Duration = Duration::MAX;

/// An agent, called at its interface, through `egress`, with its credential.
pub struct Agent<R = System> {
    /// What every call is made through.
    egress: Arc<Egress<R>>,
    /// Its interface.
    interface: Interface,
    /// The headers its credential is presented in, none where it asks for none.
    credential: Vec<(String, String)>,
    /// Where the credential is read again before each call, where it is read from a file.
    reading: Option<Presenting>,
    /// The time a read or a cancel of a task is given.
    within: Duration,
    /// The id of the next JSON-RPC request.
    next: AtomicU64,
}

impl<R: Resolve> Agent<R> {
    /// Returns the agent at `interface`, called through `egress` with the headers `credential`, a
    /// read or a cancel of a task within `within`, and a message as long as its answer is wanted.
    #[must_use]
    pub const fn new(
        egress: Arc<Egress<R>>,
        interface: Interface,
        credential: Vec<(String, String)>,
        within: Duration,
    ) -> Self {
        Self {
            egress,
            interface,
            credential,
            reading: None,
            within,
            next: AtomicU64::new(1),
        }
    }

    /// Returns the agent with its credential read by `presenting` before each call, in place of
    /// one given once, so that a credential turned in its file is taken at the next call.
    #[must_use]
    pub fn presenting(self, presenting: Presenting) -> Self {
        Self {
            reading: Some(presenting),
            credential: Vec::new(),
            ..self
        }
    }

    /// Sends `message`, asking to be answered at once (`returnImmediately`) and with no history, and
    /// returns what the agent answers: the task it opened or joined, or a message. It waits for the
    /// answer with no limit of its own, so whoever calls it drops it once the answer is not wanted.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where it came to no answer of that shape.
    pub async fn send(&self, message: Message) -> Result<SendMessageResponse, Failed> {
        let wanted = "a task or a message";
        let on = (message.task_id.as_ref()).map_or(On::Nothing, |_| On::ATask);
        let asked = self.asked(on, wanted);
        let request = SendMessageRequest {
            message,
            configuration: Some(SendMessageConfiguration {
                accepted_output_modes: None,
                task_push_notification_config: None,
                history_length: Some(0),
                return_immediately: Some(true),
            }),
            metadata: None,
            tenant: self.interface.tenant.clone(),
        };
        let how = (asked, AS_LONG_AS_WANTED);
        let answered: Answered = match self.interface.binding {
            Binding::JsonRpc => self.rpc("SendMessage", &request, how).await?,
            Binding::Rest => (self.rest(Rest::Post("/message:send", &request), how)).await?,
        };
        match answered {
            Answered {
                task: Some(task), ..
            } => Ok(SendMessageResponse::Task(task)),
            Answered {
                message: Some(message),
                ..
            } => Ok(SendMessageResponse::Message(message)),
            Answered { .. } => Err(Failed::ForGood(ForGood::Unreadable { wanted, at: None })),
        }
    }

    /// Returns the task `id`, with its `history` newest messages where a number is given.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where it came to no answer that is a task.
    pub async fn task(&self, id: &str, history: Option<i32>) -> Result<Task, Failed> {
        let how = (self.asked(On::ATask, "a task"), self.within);
        match self.interface.binding {
            Binding::JsonRpc => {
                let request = GetTaskRequest {
                    id: id.to_owned(),
                    history_length: history,
                    tenant: self.interface.tenant.clone(),
                };
                self.rpc("GetTask", &request, how).await
            }
            Binding::Rest => {
                let query = history.map_or_else(String::new, |n| format!("?historyLength={n}"));
                let path = format!("/tasks/{}{query}", utf8_percent_encode(id, SEGMENT));
                self.rest(Rest::<()>::Get(&path), how).await
            }
        }
    }

    /// Cancels the task `id`, and returns it as the agent answers it.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where it came to no answer that is a task.
    pub async fn cancel(&self, id: &str) -> Result<Task, Failed> {
        let how = (self.asked(On::ATask, "a task"), self.within);
        match self.interface.binding {
            Binding::JsonRpc => {
                let request = CancelTaskRequest {
                    id: id.to_owned(),
                    metadata: None,
                    tenant: self.interface.tenant.clone(),
                };
                self.rpc("CancelTask", &request, how).await
            }
            Binding::Rest => {
                let path = format!("/tasks/{}:cancel", utf8_percent_encode(id, SEGMENT));
                self.rest(Rest::Post(&path, &json!({})), how).await
            }
        }
    }

    /// Returns what a call asks, as its answer is read by it: what it names, `on`, and what is
    /// `wanted` of it.
    const fn asked(&self, on: On, wanted: &'static str) -> Asked {
        Asked {
            binding: self.interface.binding,
            on,
            wanted,
        }
    }

    /// The headers every call carries: A2A's version, and the credential where there is one,
    /// read at this call where it is read from a file.
    fn headers(&self) -> Result<Vec<(String, String)>, Failed> {
        let mut headers: Vec<(String, String)> = [
            ("a2a-version", VERSION),
            ("accept", "application/json"),
            ("content-type", "application/json"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into();
        if let Some(presenting) = &self.reading {
            let presented = presenting.headers();
            headers.extend(presented.ok_or(Failed::Credential(Credential::Unread))?);
        } else {
            headers.extend(self.credential.iter().cloned());
        }
        Ok(headers)
    }

    /// Calls `method` with `params` over JSON-RPC, within `within`, and returns its `result`.
    async fn rpc<P: Serialize + Sync, T: DeserializeOwned>(
        &self,
        method: &str,
        params: &P,
        (asked, within): (Asked, Duration),
    ) -> Result<T, Failed> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let owned = self.headers()?;
        let answer = (self.egress)
            .post(
                &self.interface.url,
                &borrowed(&owned),
                body.to_string(),
                within,
            )
            .await?;
        read(asked, &answer)
    }

    /// Makes the call `rest` says over HTTP+JSON, within `within`, and returns its answer.
    async fn rest<B: Serialize + Sync, T: DeserializeOwned>(
        &self,
        rest: Rest<'_, B>,
        (asked, within): (Asked, Duration),
    ) -> Result<T, Failed> {
        let base = self.interface.url.trim_end_matches('/');
        let tenant = (self.interface.tenant.as_deref()).map_or_else(String::new, |tenant| {
            format!("/{}", utf8_percent_encode(tenant, SEGMENT))
        });
        let owned = self.headers()?;
        let headers = borrowed(&owned);
        let answer = match rest {
            Rest::Get(path) => {
                let url = format!("{base}{tenant}{path}");
                self.egress.get(&url, &headers, within).await?
            }
            Rest::Post(path, body) => {
                let url = format!("{base}{tenant}{path}");
                (self.egress.post(&url, &headers, written(body)?, within)).await?
            }
        };
        read(asked, &answer)
    }
}

/// Returns `owned`'s headers, borrowed as `egress` takes them.
fn borrowed(owned: &[(String, String)]) -> Vec<(&str, &str)> {
    (owned.iter())
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect()
}

/// How an agent's credential is presented, read again before each call: the headers it goes in,
/// and what reads it, from the file its operator names.
#[derive(Clone)]
pub struct Presenting {
    /// The headers, each that the requirement it meets names.
    pub headers: Vec<Header>,
    /// What reads the credential, none where it cannot be read.
    pub read: Arc<dyn Fn() -> Option<String> + Send + Sync>,
}

impl Presenting {
    /// Returns the headers with the credential in each, read now; none where it cannot be read.
    fn headers(&self) -> Option<Vec<(String, String)>> {
        let secret = (self.read)()?;
        let said = |header: &Header| {
            let value = match header.bearer {
                Bearer::Said => format!("Bearer {secret}"),
                Bearer::Bare => secret.clone(),
            };
            (header.name.clone(), value)
        };
        Some(self.headers.iter().map(said).collect())
    }
}

/// The answer to a message, read where it stands, so that a fault in it keeps its place: the
/// crate's own reader tells where no task or message is at fault, and not where in it.
#[derive(Deserialize)]
struct Answered {
    /// The task the message opened or joined.
    #[serde(default)]
    task: Option<Task>,
    /// The message that answers it.
    #[serde(default)]
    message: Option<Message>,
}

/// A call over HTTP+JSON: a `GET` of a path, or a `POST` of a body to one.
enum Rest<'a, B> {
    /// A `GET` of the path.
    Get(&'a str),
    /// A `POST` of the body to the path.
    Post(&'a str, &'a B),
}
