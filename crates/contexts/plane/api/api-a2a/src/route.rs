// SPDX-License-Identifier: Apache-2.0
//! What a path and a method name: an agent's card, or an operation on an agent, by either of A2A's
//! HTTP bindings. A match on the path's segments; no router.

use a2a::methods;
use hyper::Method;
use listen::decoded;

use crate::address::{Agent, PREFIX};
use crate::refused::Refused;

/// The path under a host or an agent that its card is at (A2A 1.0, §8.2).
const CARD: [&str; 2] = [".well-known", "agent-card.json"];

/// An operation of A2A (§9.4, §11.3), by whichever binding it comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    /// Reads a task.
    GetTask,
    /// Sends a message.
    SendMessage,
    /// Sends a message, its answer a stream.
    SendStreamingMessage,
    /// Lists tasks.
    ListTasks,
    /// Cancels a task.
    CancelTask,
    /// Follows a task, as a stream.
    SubscribeToTask,
    /// Reads the extended card.
    GetExtendedAgentCard,
    /// Any of the four on a task's push notifications.
    PushNotifications,
}

impl Operation {
    /// Every operation, by the name JSON-RPC calls it, the four on push notifications each.
    const METHODS: [(&'static str, Self); 11] = [
        (methods::GET_TASK, Self::GetTask),
        (methods::SEND_MESSAGE, Self::SendMessage),
        (methods::SEND_STREAMING_MESSAGE, Self::SendStreamingMessage),
        (methods::LIST_TASKS, Self::ListTasks),
        (methods::CANCEL_TASK, Self::CancelTask),
        (methods::SUBSCRIBE_TO_TASK, Self::SubscribeToTask),
        (methods::GET_EXTENDED_AGENT_CARD, Self::GetExtendedAgentCard),
        (methods::CREATE_PUSH_CONFIG, Self::PushNotifications),
        (methods::GET_PUSH_CONFIG, Self::PushNotifications),
        (methods::LIST_PUSH_CONFIGS, Self::PushNotifications),
        (methods::DELETE_PUSH_CONFIG, Self::PushNotifications),
    ];

    /// Returns the operation JSON-RPC calls `method`; none where it calls none so.
    pub(crate) fn called(method: &str) -> Option<Self> {
        (Self::METHODS.iter())
            .find(|(name, _)| *name == method)
            .map(|(_, operation)| *operation)
    }
}

/// What a path and a method name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    /// The card at the host's own root.
    Root,
    /// An agent's card.
    Card(Agent),
    /// JSON-RPC, on an agent's own URL.
    JsonRpc(Agent),
    /// An operation of HTTP+JSON on an agent, with the id of the task its path names, where it
    /// names one.
    Rest(Agent, Operation, Option<String>),
}

/// Returns what `path`, called by `method`, names.
///
/// # Errors
///
/// [`Refused::NoAgent`] where the path can be no agent's; [`Refused::NoMethod`] where no operation
/// is at it; and [`Refused::WrongMethod`], naming the one it takes, where `method` is another.
pub(crate) fn route(method: &Method, path: &str) -> Result<Route, Refused> {
    let segments: Vec<&str> = path.strip_prefix('/').unwrap_or(path).split('/').collect();
    if segments == CARD {
        return taking(method, &[Method::GET], Route::Root);
    }
    let [PREFIX, space, role, key, rest @ ..] = segments.as_slice() else {
        return Err(Refused::NoAgent);
    };
    let agent = Agent::read(space, role, key).ok_or(Refused::NoAgent)?;
    if rest == CARD {
        return taking(method, &[Method::GET], Route::Card(agent));
    }
    if rest.is_empty() {
        return taking(method, &[Method::POST], Route::JsonRpc(agent));
    }
    let (operation, task, methods) =
        operation(rest).ok_or_else(|| Refused::NoMethod(path.to_owned()))?;
    taking(method, methods, Route::Rest(agent, operation, task))
}

/// An operation at a path under an agent's URL, the id of the task the path names, where it names
/// one, and the methods the path takes.
type Operated = (Operation, Option<String>, &'static [Method]);

/// Returns the operation at `rest`, the segments under an agent's URL (A2A 1.0, §11.3); none where
/// there is none. `:subscribe` takes both methods, since A2A's text has the one and its protobuf the
/// other.
fn operation(rest: &[&str]) -> Option<Operated> {
    Some(match rest {
        ["message:send"] => (Operation::SendMessage, None, &[Method::POST]),
        ["message:stream"] => (Operation::SendStreamingMessage, None, &[Method::POST]),
        ["extendedAgentCard"] => (Operation::GetExtendedAgentCard, None, &[Method::GET]),
        ["tasks"] => (Operation::ListTasks, None, &[Method::GET]),
        ["tasks", _, "pushNotificationConfigs"] => (
            Operation::PushNotifications,
            None,
            &[Method::GET, Method::POST],
        ),
        ["tasks", _, "pushNotificationConfigs", _] => (
            Operation::PushNotifications,
            None,
            &[Method::GET, Method::DELETE],
        ),
        ["tasks", task] => {
            let (id, operation, methods): (&str, _, &[Method]) = match task.rsplit_once(':') {
                Some((id, "cancel")) => (id, Operation::CancelTask, &[Method::POST]),
                Some((id, "subscribe")) => {
                    (id, Operation::SubscribeToTask, &[Method::GET, Method::POST])
                }
                Some(_) | None => (task, Operation::GetTask, &[Method::GET]),
            };
            let id = decoded(id).filter(|id| !id.is_empty())?;
            (operation, Some(id), methods)
        }
        _ => return None,
    })
}

/// Returns `route` where `method` is one that its path takes, `taken`.
///
/// # Errors
///
/// [`Refused::WrongMethod`], naming each it takes.
fn taking(method: &Method, taken: &[Method], route: Route) -> Result<Route, Refused> {
    if taken.contains(method) {
        return Ok(route);
    }
    let taken: Vec<&str> = taken.iter().map(Method::as_str).collect();
    Err(Refused::WrongMethod(taken.join(", ")))
}
