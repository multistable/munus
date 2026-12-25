// SPDX-License-Identifier: Apache-2.0
//! One call, from its head to its answer, in one order: the host it names, its path, for a card who
//! may read one, the identity seam, the space it names and the seat its principal acts as; then its
//! body, its version, its operation and what it names; then the machine, through `Speak`, and its
//! answer in A2A's words. A call answered before its body is read has its body read off first, and
//! a call the seam refuses learns no more, not even whether its space is served, as `/v1` answers
//! it; a card that is anyone's names its space, so its space is judged first.

use std::sync::Arc;

use hyper::body::Incoming;
use hyper::header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH};
use hyper::http::request::Parts;
use hyper::{Request, Response, StatusCode};
use listen::{Answers, Bounds, Came, Cut, Held, Phases};
use machine::{Failed, Identity, Presented, Speak};
use serde_json::{Map, Value, json};
use wire::{Reason, Text};

use crate::address::Agent;
use crate::answer::{self, Body, JSON, with, written};
use crate::binding::{jsonrpc, rest};
use crate::caller::Caller;
use crate::caller::extension::{self, Named};
use crate::card::{card, tag};
use crate::facing::{Cards, Facing, Hosts, Told};
use crate::operation::Operation;
use crate::refused::Refused;
use crate::route::{Route, route};
use crate::version;

/// The names of this machine's loopback address that a call gives its host.
const LOOPBACK: [&str; 2] = ["127.0.0.1", "localhost"];

/// How long a card may be kept before it is read again (A2A 1.0, §8.6).
const FRESH: &str = "max-age=60";

/// What the host is told through.
pub(crate) type Telling = Arc<dyn Fn(Told<'_>) + Send + Sync>;

/// What every connection of the edge shares.
pub(crate) struct Serving<M> {
    /// The machine, which every call is asked of.
    pub(crate) machine: Arc<M>,
    /// The identity seam's adapter.
    pub(crate) identity: Arc<dyn Identity>,
    /// What stands around the edge.
    pub(crate) facing: Facing,
    /// The bounds of a call.
    pub(crate) bounds: Bounds,
    /// The share of the connections that calls held open take, a place for each: a send held until
    /// its task ends or asks, and each of A2A's streams, which carries its place for as long as it
    /// runs.
    pub(crate) held: Held,
    /// Where the listener is in its run, which a stream ends at once it no longer serves.
    pub(crate) phases: Phases,
    /// What the host is told through, where it gave any.
    pub(crate) told: Option<Telling>,
}

impl<M> Clone for Serving<M> {
    /// Returns the same serving: each part shared, so that a stream, which runs after its call's
    /// handler returns, carries what it serves with.
    fn clone(&self) -> Self {
        Self {
            machine: Arc::clone(&self.machine),
            identity: Arc::clone(&self.identity),
            facing: self.facing.clone(),
            bounds: self.bounds,
            held: self.held.clone(),
            phases: self.phases.clone(),
            told: self.told.clone(),
        }
    }
}

/// The binding a stream's call came by, which says how each of its events is written.
pub(crate) enum Binding {
    /// JSON-RPC, each event an answer to the call of this id.
    JsonRpc(Value),
    /// HTTP+JSON, each event as it is.
    Rest,
}

impl Binding {
    /// Returns the frame that carries `event`.
    pub(crate) fn frame(&self, event: &Value) -> String {
        let data = match self {
            Self::JsonRpc(id) => json!({ "jsonrpc": jsonrpc::VERSION, "id": id, "result": event }),
            Self::Rest => event.clone(),
        };
        format!("data: {data}\n\n")
    }

    /// Returns the answer that refuses the call for `refused`, before any event: as either binding
    /// refuses any call, not as a stream.
    pub(crate) fn refused(&self, refused: Refused) -> Response<Body> {
        match self {
            Self::JsonRpc(id) => jsonrpc::answered(id, Err(refused)),
            Self::Rest => rest::answered(Err(refused)),
        }
        .map(Body::from)
    }
}

/// A call whose head was taken.
enum Admitted {
    /// A read of an agent's card.
    Card(Agent),
    /// A call of JSON-RPC on an agent.
    JsonRpc(Agent, Caller),
    /// An operation of HTTP+JSON on an agent, with the id of the task its path names.
    Rest(Agent, Caller, Operation, Option<String>),
}

impl<M: Speak + 'static> Answers for Serving<M> {
    type Body = Body;

    /// Returns the answer to `request`; [`Cut`] where its body does not come whole within its time,
    /// or its caller leaves.
    async fn answer(&self, request: Request<Incoming>) -> Result<Response<Body>, Cut> {
        let (head, body) = request.into_parts();
        let rpc = matches!(route(&head.method, head.uri.path()), Ok(Route::JsonRpc(_)));
        let refusing = |refused: &Refused| {
            if rpc {
                jsonrpc::refused(refused)
            } else {
                answer::refused(refused)
            }
        };
        let admitted = match self.admitted(&head).await {
            Ok(admitted) => admitted,
            Err(refused) => {
                listen::read_off(&head, body, &self.bounds).await?;
                return Ok(refusing(&refused).map(Body::from));
            }
        };
        let bytes = match listen::whole(&head, body, &self.bounds).await? {
            Came::Whole(bytes) => bytes,
            Came::Over => {
                let bound = Some(format!("{} bytes", self.bounds.body));
                return Ok(refusing(&Refused::Munus(Reason::TooLarge, bound)).map(Body::from));
            }
        };
        Ok(match admitted {
            Admitted::Card(agent) => self.card(&head, &agent).await.map(Body::from),
            Admitted::JsonRpc(agent, caller) => match jsonrpc::read(&bytes) {
                Ok(request) => match json_names(request.params) {
                    Ok(params) => match Operation::called(&request.method) {
                        Some(operation) if operation.streams() => {
                            let binding = Binding::JsonRpc(request.id);
                            (self.streamed(&head, (&agent, &caller), operation, &params, binding))
                                .await
                        }
                        other => {
                            let operation = other.ok_or(Refused::NoMethod(request.method));
                            let came = self.operated(&head, (&agent, &caller), operation, &params);
                            let came = came.await;
                            let used = (came.is_ok().then_some(&caller.named)).zip(other);
                            let answer = jsonrpc::answered(&request.id, came).map(Body::from);
                            echoed(answer, used)
                        }
                    },
                    Err(refused) => jsonrpc::answered(&request.id, Err(refused)).map(Body::from),
                },
                Err((id, refused)) => jsonrpc::answered(&id, Err(refused)).map(Body::from),
            },
            Admitted::Rest(agent, caller, operation, id) => {
                let (operation, named) = match rest::named(id, head.uri.query(), &bytes, json_names)
                {
                    Ok(named) => (Ok(operation), named),
                    Err(refused) => (Err(refused), Map::new()),
                };
                match operation {
                    Ok(operation) if operation.streams() => {
                        let at = (&agent, &caller);
                        (self.streamed(&head, at, operation, &named, Binding::Rest)).await
                    }
                    operation => {
                        let used = operation.as_ref().ok().copied();
                        let came = self.operated(&head, (&agent, &caller), operation, &named);
                        let came = came.await;
                        let used = (came.is_ok().then_some(&caller.named)).zip(used);
                        echoed(rest::answered(came).map(Body::from), used)
                    }
                }
            }
        })
    }
}

impl<M: Speak> Serving<M> {
    /// Takes the head `head`: its host, its path and method, who may read a card, the principal
    /// the seam names, its space, and the seat the principal acts as, in that order.
    async fn admitted(&self, head: &Parts) -> Result<Admitted, Refused> {
        let ours = |host: &str| listen::named(host, &LOOPBACK);
        if self.facing.hosts == Hosts::Loopback && !listen::names(head, ours) {
            return Err(Refused::Munus(Reason::ForeignHost, None));
        }
        let route = route(&head.method, head.uri.path())?;
        let agent = match &route {
            Route::Root => (self.facing.root.as_ref())
                .and_then(|seat| Agent::at(&self.facing.space, seat))
                .ok_or(Refused::NoAgent)?,
            Route::Card(agent) | Route::JsonRpc(agent) | Route::Rest(agent, _, _) => agent.clone(),
        };
        let card = matches!(route, Route::Root | Route::Card(_));
        let identified = if card && self.facing.cards == Cards::Anyone {
            None
        } else {
            let presented = Presented::of(|name| listen::values(&head.headers, name));
            Some(self.identity.identify(&presented).await?)
        };
        if !self.machine.serves_named(agent.space()) {
            return Err(Refused::NoAgent);
        }
        let identified = match identified {
            Some(identified) if !card => identified,
            Some(_) | None => return Ok(Admitted::Card(agent)),
        };
        let principal = Text::new(&identified.principal)
            .map_err(|_| Refused::Munus(Reason::InternalError, None))?;
        let Some(seat) = self.facing.callers.seat(&principal) else {
            self.tell(Told::Unseated(&principal));
            return Err(Refused::Unseated);
        };
        let caller = Caller {
            principal,
            asserted: identified.asserted,
            seat,
            lasts: identified.lasts,
            named: Named::of(head),
        };
        Ok(match route {
            Route::Rest(_, operation, id) => Admitted::Rest(agent, caller, operation, id),
            Route::Root | Route::Card(_) | Route::JsonRpc(_) => Admitted::JsonRpc(agent, caller),
        })
    }

    /// Returns the card of `agent`, or that the caller has it already, as its `If-None-Match` says.
    async fn card(&self, head: &Parts, agent: &Agent) -> Response<String> {
        let seen = match Text::new(&agent.seat()) {
            Ok(seat) => self.machine.carded(&seat).await,
            Err(_) => Ok(None),
        };
        let seen = match seen {
            Ok(seen) => seen,
            Err(failed) => return answer::refused(&self.failed(&failed)),
        };
        let Ok(card) = serde_json::to_string(&card(agent, seen, &self.facing)) else {
            return answer::refused(&Refused::Munus(Reason::InternalError, None));
        };
        let tag = tag(&card);
        let unchanged = (head.headers.get_all(IF_NONE_MATCH).iter())
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .any(|kept| kept.trim() == "*" || kept.trim().trim_start_matches("W/") == tag);
        let mut answer = if unchanged {
            let mut answer = Response::new(String::new());
            *answer.status_mut() = StatusCode::NOT_MODIFIED;
            answer
        } else {
            written(StatusCode::OK, JSON, card)
        };
        with(&mut answer, ETAG, &tag);
        with(&mut answer, CACHE_CONTROL, FRESH);
        answer
    }

    /// Returns what `operation` on `agent`, made by `caller` and naming `named`, comes to, by
    /// whichever binding it came.
    async fn operated(
        &self,
        head: &Parts,
        (agent, caller): (&Agent, &Caller),
        operation: Result<Operation, Refused>,
        named: &Map<String, Value>,
    ) -> Result<Value, Refused> {
        version::spoken(head)?;
        match operation? {
            Operation::GetTask => self.task(agent, caller, named).await,
            Operation::SendMessage => self.sent(agent, caller, named).await,
            Operation::CancelTask => self.canceled(agent, caller, named).await,
            // A stream is answered as one (`Serving::streamed`), and never comes here.
            Operation::SendStreamingMessage | Operation::SubscribeToTask => {
                Err(Refused::Munus(Reason::InternalError, None))
            }
            Operation::ListTasks => self.listed(agent, caller, named).await,
            unserved @ (Operation::GetExtendedAgentCard | Operation::PushNotifications) => {
                Err(Refused::Unserved(unserved))
            }
        }
    }

    /// Returns the refusal of a call the machine took to no answer, having told the host of it where
    /// the answer carries no word of what failed, but a store put back, which the machine tells its
    /// host itself.
    pub(crate) fn failed(&self, failed: &Failed) -> Refused {
        match failed {
            Failed::NotBuilt(_) | Failed::Refuses(_) | Failed::PutBack(_) => {}
            Failed::Fault(_) | Failed::Store(_) | Failed::Unsure(_) => {
                self.tell(Told::Failed(failed));
            }
        }
        Refused::from(failed)
    }

    /// Tells the host `told`.
    pub(crate) fn tell(&self, told: Told<'_>) {
        if let Some(tell) = &self.told {
            tell(told);
        }
    }
}

/// Returns `answer` saying in its `A2A-Extensions` the extensions `used` names that its operation
/// carries, where it was answered and not refused: an answer refused is the same whatever the call
/// named.
pub(crate) fn echoed<B>(mut answer: Response<B>, used: Option<(&Named, Operation)>) -> Response<B> {
    let echo = used.and_then(|(named, operation)| named.echo(operation));
    if let Some(value) = echo.and_then(|echo| hyper::header::HeaderValue::from_str(&echo).ok()) {
        answer.headers_mut().insert(extension::HEADER, value);
    }
    answer
}

/// The fields whose value is free JSON, a `google.protobuf.Struct` or `Value`, whose own keys are
/// the sender's and never renamed: a part's `data`, and every `metadata`.
const FREE: [&str; 2] = ["data", "metadata"];

/// Returns `named`, an object a request's body holds, with each field named by the proto's own
/// name read as its JSON name, at every depth: `history_length` as `historyLength`, as a `ProtoJSON`
/// parser takes both (A2A 1.0, ADR-001), though munus writes the JSON name alone (§5.5). A free
/// field's value keeps its keys. A field that matches no field of the operation is ignored, as
/// §5.7 says an implementation SHOULD; renaming changes no field's value.
///
/// # Errors
///
/// `InvalidParameters` of an object that names one field by both of its names.
pub(crate) fn json_names(named: Map<String, Value>) -> Result<Map<String, Value>, Refused> {
    let mut read = Map::new();
    for (name, value) in named {
        let json = camel(&name);
        let value = if FREE.contains(&json.as_str()) {
            value
        } else {
            renamed(value)?
        };
        if read.insert(json.clone(), value).is_some() {
            return Err(Refused::InvalidParameters(
                "params",
                format!(
                    "the field `{json}` is named twice, once by the proto's name and once by its JSON name"
                ),
            ));
        }
    }
    Ok(read)
}

/// Returns `value` with each object in it read as [`json_names`] reads one.
fn renamed(value: Value) -> Result<Value, Refused> {
    Ok(match value {
        Value::Object(object) => Value::Object(json_names(object)?),
        Value::Array(items) => {
            Value::Array(items.into_iter().map(renamed).collect::<Result<_, _>>()?)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value,
    })
}

/// Returns the JSON name of `name` where it is in the proto's own form, lower-case words of
/// letters and digits joined by single `_`, the first a letter: each `_` taken out and the letter
/// after it made upper case, as `history_length` is `historyLength`. Any other name is as it came,
/// so that a name of no field, as `x_` or `message_Id`, stays one, which §5.7 has ignored.
fn camel(name: &str) -> String {
    let words: Vec<&str> = name.split('_').collect();
    let proto = words.len() > 1
        && name.starts_with(|letter: char| letter.is_ascii_lowercase())
        && (words.iter()).all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        });
    if !proto {
        return name.to_owned();
    }
    let mut json = String::with_capacity(name.len());
    for (at, word) in words.iter().enumerate() {
        let mut letters = word.chars();
        if at > 0
            && let Some(first) = letters.next()
        {
            json.extend(first.to_uppercase());
            json.push_str(letters.as_str());
        } else {
            json.push_str(word);
        }
    }
    json
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::json_names;
    use crate::refused::Refused;

    /// The proto's names are read as JSON names at every depth, a free field's keys kept, and one
    /// field named both ways refused.
    ///
    /// Scenario: a send's params named by the proto, its message's parts and its configuration
    /// among them, its metadata and a data part holding keys with `_`; then an object that names
    /// `history_length` and `historyLength`; then one of names not in the proto's form, `x_` beside
    /// `x`, `message_Id`, `_a` and `a__b`, and one that is, `a_1b`.
    ///
    /// Expected behavior:
    /// - each name of the proto is its JSON name, in the parts' list too;
    /// - the metadata's and the data part's own keys are as they came;
    /// - the object named twice is refused, naming `historyLength`;
    /// - the names not in the proto's form are as they came, and `x_` is not taken for `x`, while
    ///   `a_1b` is `a1b`.
    #[test]
    fn the_proto_s_names_are_read_and_free_keys_are_kept() {
        let given = json!({
            "message": {
                "message_id": "m1",
                "parts": [{ "media_type": "text/plain", "text": "hi" }, { "data": { "a_b": 1 } }],
                "metadata": { "c_d": 2 }
            },
            "configuration": { "return_immediately": true, "history_length": 0 }
        });
        let given = given.as_object().cloned().unwrap_or_default();
        let twice = json!({ "history_length": 1, "historyLength": 2 });
        let strange = json!({ "x_": 1, "x": 2, "message_Id": 3, "_a": 4, "a__b": 5, "a_1b": 6 });
        let strange = strange.as_object().cloned().unwrap_or_default();
        let twice = twice.as_object().cloned().unwrap_or_default();

        let read = json_names(given).map(Value::Object);
        let refused = json_names(twice);
        let kept = json_names(strange).map(Value::Object);

        assert_eq!(
            read,
            Ok(json!({
                "message": {
                    "messageId": "m1",
                    "parts": [{ "mediaType": "text/plain", "text": "hi" }, { "data": { "a_b": 1 } }],
                    "metadata": { "c_d": 2 }
                },
                "configuration": { "returnImmediately": true, "historyLength": 0 }
            }))
        );
        assert_eq!(
            kept,
            Ok(json!({ "x_": 1, "x": 2, "message_Id": 3, "_a": 4, "a__b": 5, "a1b": 6 }))
        );
        assert!(
            matches!(&refused, Err(Refused::InvalidParameters(_, why)) if why.contains("`historyLength`")),
            "{refused:?}"
        );
    }
}
