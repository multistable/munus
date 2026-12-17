// SPDX-License-Identifier: Apache-2.0
//! What a path and a method name: an agent's card, or an operation on an agent, by either of A2A's
//! HTTP bindings. A match on the path's segments; no router.

use hyper::Method;
use listen::decoded;

use crate::address::{Agent, PREFIX};
use crate::operation::Operation;
use crate::refused::Refused;

/// The path under a host or an agent that its card is at (A2A 1.0, §8.2).
const CARD: [&str; 2] = [".well-known", "agent-card.json"];

/// Each path of HTTP+JSON under an agent's URL, as A2A 1.0 writes it (§11.3), with the operation
/// at it and the methods it takes: what the page's table of operations says, held to
/// [`operation`] by a test of each row.
pub(crate) const PATHS: [(Operation, &str, &[&str]); 9] = [
    (Operation::SendMessage, "/message:send", &["POST"]),
    (
        Operation::SendStreamingMessage,
        "/message:stream",
        &["POST"],
    ),
    (Operation::GetTask, "/tasks/{id}", &["GET"]),
    (Operation::ListTasks, "/tasks", &["GET"]),
    (Operation::CancelTask, "/tasks/{id}:cancel", &["POST"]),
    (
        Operation::SubscribeToTask,
        "/tasks/{id}:subscribe",
        &["GET", "POST"],
    ),
    (
        Operation::GetExtendedAgentCard,
        "/extendedAgentCard",
        &["GET"],
    ),
    (
        Operation::PushNotifications,
        "/tasks/{id}/pushNotificationConfigs",
        &["GET", "POST"],
    ),
    (
        Operation::PushNotifications,
        "/tasks/{id}/pushNotificationConfigs/{configId}",
        &["GET", "DELETE"],
    ),
];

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
/// [`Refused::NoAgent`] where the path can be no agent's; [`Refused::NoOperation`] where no
/// operation is at it, as where a key's `/` is not escaped; and [`Refused::WrongMethod`], naming
/// the one it takes, where `method` is another.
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
    if rest.is_empty() || rest == [""] {
        return taking(method, &[Method::POST], Route::JsonRpc(agent));
    }
    let (operation, task, methods) =
        operation(rest).ok_or_else(|| Refused::NoOperation(path.to_owned()))?;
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

#[cfg(test)]
mod tests {
    use hyper::Method;

    use super::{CARD, PATHS, Route, route};
    use crate::address::Agent;
    use crate::refused::{Kind, Refused};

    /// Each path of the table is routed to its operation by each method it names, and refused by
    /// another, so that the page says what the router takes.
    ///
    /// Scenario: every row of `PATHS`, under the agent `agent/bob` of the space `dev`, its `{id}`
    /// `task-1` and its `{configId}` `c1`, called by each of its methods and by `PATCH`.
    ///
    /// Expected behavior:
    /// - each of its methods routes it to the row's operation, with the task `task-1` where its
    ///   operation is on one task and the path ends at it;
    /// - `PATCH`, which no path takes, is refused as a wrong method.
    #[test]
    fn every_path_of_the_table_routes_to_its_operation() {
        for (operation, path, methods) in PATHS {
            let called = format!(
                "/a2a/dev/agent/bob{}",
                path.replace("{id}", "task-1").replace("{configId}", "c1")
            );
            let task = path.starts_with("/tasks/{id}") && !path.contains("/push");
            for method in methods {
                let method = Method::from_bytes(method.as_bytes()).unwrap();

                let routed = route(&method, &called);

                let Ok(Route::Rest(_, routed, id)) = routed else {
                    panic!("{method} {called} is not routed: {routed:?}");
                };
                assert_eq!(
                    (routed, id.as_deref()),
                    (operation, task.then_some("task-1"))
                );
            }
            assert!(matches!(
                route(&Method::PATCH, &called),
                Err(Refused::WrongMethod(_))
            ));
        }
    }

    /// A key whose `/` is written as it is makes a path one segment too long for the agent it
    /// names, which is refused saying how to write it; written `%2F`, it is the agent's.
    ///
    /// Scenario: a JSON-RPC post and a read of the card at the address `agent/team/ana` of the
    /// space `dev`, its key's `/` as it is; then both with that `/` written `%2F`.
    ///
    /// Expected behavior:
    /// - the first two are refused as no operation at their path, A2A's `MethodNotFound`, which
    ///   HTTP answers 404, saying that a key's `/` is written `%2F`;
    /// - escaped, the post is JSON-RPC at the agent `agent/team/ana`, and the read its card.
    #[test]
    fn a_key_s_slash_as_it_is_is_refused_saying_how_to_write_it() {
        let card = format!("/{}", CARD.join("/"));
        let team_ana = Agent::read("dev", "agent", "team%2Fana").unwrap();

        let unescaped = [
            route(&Method::POST, "/a2a/dev/agent/team/ana"),
            route(&Method::GET, &format!("/a2a/dev/agent/team/ana{card}")),
        ];
        let escaped = [
            route(&Method::POST, "/a2a/dev/agent/team%2Fana"),
            route(&Method::GET, &format!("/a2a/dev/agent/team%2Fana{card}")),
        ];

        for refused in unescaped {
            let Err(refused @ Refused::NoOperation(_)) = refused else {
                panic!("not refused as no operation: {refused:?}");
            };
            let error = refused.error();
            assert_eq!(error.kind, Kind::MethodNotFound);
            assert!(
                error.message.contains("written `%2F`"),
                "{}",
                error.message
            );
        }
        assert_eq!(
            escaped,
            [Ok(Route::JsonRpc(team_ana.clone())), Ok(Route::Card(team_ana))]
        );
    }
}
