// SPDX-License-Identifier: Apache-2.0
//! An agent called at its interface: `SendMessage`, `GetTask` and `CancelTask`, each with
//! `A2A-Version: 1.0` and the agent's credential, written in the interface's binding.
//!
//! Over JSON-RPC (§9), each is a `POST` to the interface's URL of a request whose `method` is the
//! operation and whose `params` is its request, answered 200 with its `result` or its `error`. Over
//! HTTP+JSON (§11), a message is a `POST` to `/message:send`, a task a `GET` of `/tasks/<id>`, and a
//! cancel a `POST` to `/tasks/<id>:cancel`, each answered 200 with its result, an error another
//! status.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use a2a::{
    CancelTaskRequest, GetTaskRequest, Message, SendMessageConfiguration, SendMessageRequest,
    SendMessageResponse, Task,
};
use egress::{Answer, Egress, Resolve, System};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::Failed;
use crate::card::{Binding, Interface, VERSION};

/// What of a task's id is written as it is in a path: the unreserved characters of RFC 3986.
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// An agent, called at its interface, through `egress`, with its credential.
pub struct Agent<R = System> {
    /// What every call is made through.
    egress: Arc<Egress<R>>,
    /// Its interface.
    interface: Interface,
    /// The header its credential is presented in, where it asks for one.
    credential: Option<(String, String)>,
    /// The time each call is given.
    within: Duration,
    /// The id of the next JSON-RPC request.
    next: AtomicU64,
}

impl<R: Resolve> Agent<R> {
    /// Returns the agent at `interface`, called through `egress` with `credential`, each call
    /// within `within`.
    #[must_use]
    pub const fn new(
        egress: Arc<Egress<R>>,
        interface: Interface,
        credential: Option<(String, String)>,
        within: Duration,
    ) -> Self {
        Self {
            egress,
            interface,
            credential,
            within,
            next: AtomicU64::new(1),
        }
    }

    /// Sends `message`, asking to be answered at once (`returnImmediately`), and returns what the
    /// agent answers: the task it opened or joined, or a message.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where it came to no answer of that shape.
    pub async fn send(&self, message: Message) -> Result<SendMessageResponse, Failed> {
        let request = SendMessageRequest {
            message,
            configuration: Some(SendMessageConfiguration {
                accepted_output_modes: None,
                task_push_notification_config: None,
                history_length: None,
                return_immediately: Some(true),
            }),
            metadata: None,
            tenant: None,
        };
        match self.interface.binding {
            Binding::JsonRpc => self.rpc("SendMessage", &request).await,
            Binding::Rest => self.rest(Rest::Post("/message:send", &request)).await,
        }
    }

    /// Returns the task `id`, with its `history` newest messages where a number is given.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where it came to no answer that is a task.
    pub async fn task(&self, id: &str, history: Option<i32>) -> Result<Task, Failed> {
        match self.interface.binding {
            Binding::JsonRpc => {
                let request = GetTaskRequest {
                    id: id.to_owned(),
                    history_length: history,
                    tenant: None,
                };
                self.rpc("GetTask", &request).await
            }
            Binding::Rest => {
                let query = history.map_or_else(String::new, |n| format!("?historyLength={n}"));
                let path = format!("/tasks/{}{query}", utf8_percent_encode(id, SEGMENT));
                self.rest(Rest::<()>::Get(&path)).await
            }
        }
    }

    /// Cancels the task `id`, and returns it as the agent answers it.
    ///
    /// # Errors
    ///
    /// A [`Failed`] where it came to no answer that is a task.
    pub async fn cancel(&self, id: &str) -> Result<Task, Failed> {
        match self.interface.binding {
            Binding::JsonRpc => {
                let request = CancelTaskRequest {
                    id: id.to_owned(),
                    metadata: None,
                    tenant: None,
                };
                self.rpc("CancelTask", &request).await
            }
            Binding::Rest => {
                let path = format!("/tasks/{}:cancel", utf8_percent_encode(id, SEGMENT));
                self.rest(Rest::Post(&path, &json!({}))).await
            }
        }
    }

    /// The headers every call carries: A2A's version, and the credential where there is one.
    fn headers(&self) -> Vec<(&str, &str)> {
        let mut headers = vec![
            ("a2a-version", VERSION),
            ("accept", "application/json"),
            ("content-type", "application/json"),
        ];
        if let Some((name, value)) = &self.credential {
            headers.push((name.as_str(), value.as_str()));
        }
        headers
    }

    /// Calls `method` with `params` over JSON-RPC, and returns its `result`.
    async fn rpc<P: Serialize, T: DeserializeOwned>(
        &self,
        method: &str,
        params: &P,
    ) -> Result<T, Failed> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let headers = self.headers();
        let answer =
            (self
                .egress
                .post(&self.interface.url, &headers, body.to_string(), self.within))
            .await
            .map_err(Failed::Unreached)?;
        let answer = whole(answer)?;
        let mut value: Value = read(&answer)?;
        if let Some(error) = value.get("error") {
            return Err(Failed::Rejected {
                code: error
                    .get("code")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
                message: (error.get("message").and_then(Value::as_str))
                    .unwrap_or_default()
                    .to_owned(),
            });
        }
        let result = value
            .get_mut("result")
            .map(Value::take)
            .ok_or_else(|| Failed::NotTheShape("a JSON-RPC answer with no result".to_owned()))?;
        serde_json::from_value(result).map_err(|said| Failed::NotTheShape(said.to_string()))
    }

    /// Makes the call `rest` says over HTTP+JSON, and returns its answer.
    async fn rest<B: Serialize, T: DeserializeOwned>(
        &self,
        rest: Rest<'_, B>,
    ) -> Result<T, Failed> {
        let base = self.interface.url.trim_end_matches('/');
        let headers = self.headers();
        let answer = match rest {
            Rest::Get(path) => {
                let url = format!("{base}{path}");
                self.egress.get(&url, &headers, self.within).await
            }
            Rest::Post(path, body) => {
                let url = format!("{base}{path}");
                let body = serde_json::to_string(body)
                    .map_err(|said| Failed::NotTheShape(said.to_string()))?;
                self.egress.post(&url, &headers, body, self.within).await
            }
        };
        read(&whole(answer.map_err(Failed::Unreached)?)?)
    }
}

/// A call over HTTP+JSON: a `GET` of a path, or a `POST` of a body to one.
enum Rest<'a, B> {
    /// A `GET` of the path.
    Get(&'a str),
    /// A `POST` of the body to the path.
    Post(&'a str, &'a B),
}

/// Returns `answer` where its status is 200.
///
/// # Errors
///
/// [`Failed::Refused`] for any other status, with what its body says.
fn whole(answer: Answer) -> Result<Answer, Failed> {
    if answer.status == 200 {
        return Ok(answer);
    }
    Err(Failed::Refused {
        status: answer.status,
        said: String::from_utf8_lossy(&answer.body).into_owned(),
    })
}

/// Returns the body of `answer`, read as `T`.
///
/// # Errors
///
/// [`Failed::NotTheShape`] where it is not one.
fn read<T: DeserializeOwned>(answer: &Answer) -> Result<T, Failed> {
    serde_json::from_slice(&answer.body).map_err(|said| Failed::NotTheShape(said.to_string()))
}
