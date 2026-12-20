// SPDX-License-Identifier: Apache-2.0
//! munus's extensions: declared on every card, none required; told only to a call that names
//! one by its exact address, which the answer echoes; and nothing else of an answer changed by
//! naming them, on every operation, both bindings and a stream; and each value the edge tells,
//! one of its page's examples.

use machine::Acted;
use munus_api_a2a::Cards;
use serde_json::{Map, Value, json};
use wire::{Wake, WakeDecision};

use crate::cards::declared;
use crate::edge::{Answer, BO, Call, Edge, development};
use crate::scripted::{Scripted, receipt};
use crate::sends::{asked, asking};
use crate::streams::{Streamed, ended_machine};

mod examples;
mod reads;
mod schemas;
mod sends;

/// The base of every address, as released.
const BASE: &str = "https://w3id.org/munus/a2a/";

/// The address of the extension `name`.
fn uri(name: &str) -> String {
    format!("{BASE}{name}/v1")
}

/// Every extension, named in one header.
fn all() -> String {
    ["custody", "send"].map(uri).join(", ")
}

/// Returns each value of ours in `value`, at any depth, with its address: each key of a
/// `metadata` under our base, and a declaration's `params`.
fn ours(value: &Value) -> Vec<(String, Value)> {
    let mut found = Vec::new();
    walk(value, &mut |key: &str, told: &Value| {
        found.push((key.to_owned(), told.clone()));
    });
    found
}

/// Calls `check` with each address of ours and its value in `value`, at any depth.
fn walk(value: &Value, check: &mut impl FnMut(&str, &Value)) {
    match value {
        Value::Object(object) => {
            if let Some(Value::Object(metadata)) = object.get("metadata") {
                for (key, told) in metadata.iter().filter(|(key, _)| key.starts_with(BASE)) {
                    check(key, told);
                }
            }
            if let (Some(Value::String(uri)), Some(params)) =
                (object.get("uri"), object.get("params"))
                && uri.starts_with(BASE)
            {
                check(uri, params);
            }
            for inner in object.values() {
                walk(inner, check);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(item, check);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Returns `value` with every key under our base taken out of every `metadata`, and a `metadata`
/// left empty by that taken out: what an answer says beside our extensions.
fn bare(value: &Value) -> Value {
    match value {
        Value::Object(object) => {
            let mut kept = Map::new();
            for (key, value) in object {
                let mut value = bare(value);
                if key == "metadata"
                    && let Some(metadata) = value.as_object_mut()
                {
                    metadata.retain(|key, _| !key.starts_with(BASE));
                    if metadata.is_empty() {
                        continue;
                    }
                }
                kept.insert(key.clone(), value);
            }
            Value::Object(kept)
        }
        Value::Array(items) => Value::Array(items.iter().map(bare).collect()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

/// Returns `answer`'s head but for its length and its `A2A-Extensions`, and its body's JSON.
fn parts(answer: &Answer) -> (Vec<String>, Value) {
    let (head, _) = answer.0.split_once("\r\n\r\n").unwrap();
    let head = (head.lines())
        .filter(|line| {
            let line = line.to_ascii_lowercase();
            !line.starts_with("content-length:") && !line.starts_with("a2a-extensions:")
        })
        .map(str::to_owned)
        .collect();
    (head, serde_json::from_str(answer.body()).unwrap())
}

/// What a call was told: its status; its head's lines after the first, as written; its
/// `A2A-Extensions`; its body's JSON, or a stream's events in order; and an answer's every byte.
#[derive(Debug, PartialEq)]
struct Told {
    /// Its status.
    status: u16,
    /// Its head's lines after the first.
    head: Vec<String>,
    /// The value of its `A2A-Extensions`, none where it has none.
    echoed: Option<String>,
    /// Its body's JSON, or the list of a stream's events.
    body: Value,
    /// An answer's every byte; none for a stream, whose keep-alive comments fall where time lets.
    raw: Option<String>,
}

impl Told {
    /// What `answer`, read whole, told.
    fn of(answer: &Answer) -> Self {
        let (head, _) = answer.0.split_once("\r\n\r\n").unwrap();
        Self::read(head, answer.json(), Some(answer.0.clone()))
    }

    /// What the stream `call` opens told, read to its end.
    fn streamed(call: &Call) -> Self {
        let mut stream = Streamed::of(call.held());
        let events = stream.ended();
        Self::read(&stream.head(), Value::Array(events), None)
    }

    /// What a head `head` and a body `body` tell.
    fn read(head: &str, body: Value, raw: Option<String>) -> Self {
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        let head: Vec<String> = head.lines().skip(1).map(str::to_owned).collect();
        let echoed = (head.iter())
            .filter_map(|line| line.split_once(": "))
            .find(|(name, _)| name.eq_ignore_ascii_case("a2a-extensions"))
            .map(|(_, value)| value.to_owned());
        Self {
            status,
            head,
            echoed,
            body,
            raw,
        }
    }

    /// Its head's lines but its length and its `A2A-Extensions`, which naming an extension changes.
    fn kept(&self) -> Vec<&String> {
        (self.head.iter())
            .filter(|line| {
                let line = line.to_ascii_lowercase();
                !line.starts_with("content-length:") && !line.starts_with("a2a-extensions:")
            })
            .collect()
    }
}

/// The reads of `task-1` and the lists of bo's tasks, on both bindings, made on `edge`.
fn calls(edge: &Edge) -> Vec<(&'static str, Call)> {
    let task = json!({ "id": "task-1" });
    vec![
        ("GetTask, JSON-RPC", edge.rpc(BO, "GetTask", &task)),
        (
            "GetTask, HTTP+JSON",
            edge.call("GET", &format!("{BO}/tasks/task-1")),
        ),
        ("ListTasks, JSON-RPC", edge.rpc(BO, "ListTasks", &json!({}))),
        (
            "ListTasks, HTTP+JSON",
            edge.call("GET", &format!("{BO}/tasks")),
        ),
    ]
}

/// Returns the receipt of the send `m1`, which opened `task-1` and deferred the wake it asked.
fn decided() -> Acted {
    let mut decided = receipt("m1", &[("message", "m1"), ("task", "task-1")]);
    if let Acted::Receipt(receipt) = &mut decided {
        receipt.wake = Some(Wake::new(WakeDecision::Deferred));
    }
    decided
}

/// Returns the machine every operation is answered over: `task-1` asked a question by bo, its send
/// `m1` answered with [`decided`], and its cancel answered, each as often as asked.
fn every() -> Scripted {
    asked(0)
        .acting("m1", vec![decided()])
        .acting("cancel", vec![receipt("cancel", &[])])
}

/// Returns the machine a stream is answered over: the send `m1` answered with [`decided`], and
/// `task-1` waiting, then answered `4` by bo and completed, which ends its stream.
fn streaming() -> Scripted {
    ended_machine().acting("m1", vec![decided()])
}

/// What each operation is told on fresh edges, naming `named`: `task-1` read and listed, a message
/// sent and `task-1` canceled, over each binding, as [`every`] scripts them; then a message
/// streamed over each binding and `task-1` subscribed to over JSON-RPC, as [`streaming`] scripts
/// them, each stream read to its end. HTTP+JSON's subscription is `reads.rs`'s.
fn table(named: Option<&str>) -> Vec<(&'static str, Told)> {
    let name = |call: Call| match named {
        Some(named) => call.with("a2a-extensions", named),
        None => call,
    };
    let send = asking(&json!({}));
    let edge = Edge::start(every(), development());
    let mut called = calls(&edge);
    called.push(("SendMessage, JSON-RPC", edge.rpc(BO, "SendMessage", &send)));
    called.push((
        "CancelTask, HTTP+JSON",
        edge.call("POST", &format!("{BO}/tasks/task-1:cancel")),
    ));
    let cancel = json!({ "id": "task-1" });
    called.push(("CancelTask, JSON-RPC", edge.rpc(BO, "CancelTask", &cancel)));
    let mut told: Vec<(&'static str, Told)> = (called.into_iter())
        .map(|(at, call)| (at, Told::of(&name(call).send())))
        .collect();
    let rest = Edge::start(every(), development());
    let posted = (rest.call("POST", &format!("{BO}/message:send")))
        .with("content-type", "application/json")
        .carrying(&send.to_string());
    told.push(("SendMessage, HTTP+JSON", Told::of(&name(posted).send())));
    let streamed = |at: &'static str, call: fn(&Edge) -> Call| {
        let edge = Edge::start(streaming(), development());
        (at, Told::streamed(&name(call(&edge))))
    };
    told.push(streamed("SendStreamingMessage, JSON-RPC", |edge| {
        edge.rpc(BO, "SendStreamingMessage", &asking(&json!({})))
    }));
    told.push(streamed("SendStreamingMessage, HTTP+JSON", |edge| {
        (edge.call("POST", &format!("{BO}/message:stream")))
            .carrying(&asking(&json!({})).to_string())
    }));
    told.push(streamed("SubscribeToTask, JSON-RPC", |edge| {
        edge.rpc(BO, "SubscribeToTask", &json!({ "id": "task-1" }))
    }));
    told
}

/// A call that names every extension is answered as one that names none, but for what sits under
/// their addresses and the header that echoes them; one that names only addresses munus lacks is
/// answered as one that names none, byte for byte, or, streamed, event for event.
///
/// Scenario: on fresh edges, `task-1` read and listed, a message sent and the task canceled, each
/// over JSON-RPC and HTTP+JSON; a message streamed over both, and `task-1` subscribed to over
/// JSON-RPC, each to its end: with no header, with every extension named, and with a header of
/// strangers and of a `v2` of ours.
///
/// Expected behavior:
/// - with every one named, the answer is 200, echoes exactly those its operation carries (custody,
///   and send on a send, streamed or not), and is the answer with none once our keys are taken
///   out, each event of a stream the event with none;
/// - the task's custody, and the send's decision on its wake on a send's task and on a streamed
///   send's first task, are there;
/// - with strangers alone, the answer is byte for byte the one with none, a stream's events the
///   same, and nothing is echoed.
#[test]
fn a_call_that_names_none_is_answered_as_before_and_one_that_names_them_differs_by_them_alone() {
    let strangers = format!(
        "https://example.com/ext/v1, {BASE}custody/v2, {}",
        uri("Send")
    );

    let none = table(None);
    let every = table(Some(&all()));
    let strange = table(Some(&strangers));

    for ((name, none), (_, named)) in none.iter().zip(&every) {
        assert_eq!(
            (none.status, &none.echoed),
            (200, &None),
            "{name}: {none:?}"
        );
        let used = if name.starts_with("Send") {
            ["custody", "send"].map(uri).join(", ")
        } else {
            uri("custody")
        };
        assert_eq!(named.echoed.as_deref(), Some(used.as_str()), "{name}");
        assert_eq!(none.kept(), named.kept(), "{name}");
        assert_eq!(none.body, bare(&named.body), "{name}");
        assert_ne!(none.body, named.body, "{name}: naming them changed nothing");
    }
    for ((name, none), (_, strange)) in none.iter().zip(&strange) {
        assert_eq!(none, strange, "{name}");
    }
    let told = |name: &str| &every.iter().find(|(at, _)| *at == name).unwrap().1.body;
    assert_eq!(
        told("GetTask, JSON-RPC")["result"]["metadata"][uri("custody")],
        json!({ "position": "input_required", "deadline": "1970-01-02T00:01:40Z" })
    );
    let listed = &told("ListTasks, JSON-RPC")["result"]["tasks"][0];
    assert_eq!(
        listed["metadata"][uri("custody")]["position"],
        "input_required"
    );
    let decided = json!({ "wake": { "decision": "deferred" } });
    let first = &told("SendStreamingMessage, JSON-RPC")[0]["result"];
    let rest_first = &told("SendStreamingMessage, HTTP+JSON")[0];
    for task in [
        &told("SendMessage, JSON-RPC")["result"]["task"],
        &first["task"],
        &rest_first["task"],
    ] {
        assert_eq!(task["metadata"][uri("send")], decided, "{task}");
    }
}

/// Each extension named alone is told alone, and echoed alone; both named are told both, and a
/// read, which carries custody alone, is told nothing of send.
///
/// Scenario: on fresh edges over the script of every operation, a message sent over JSON-RPC
/// naming custody, then send, then both; and `task-1` read over HTTP+JSON naming send alone.
///
/// Expected behavior:
/// - custody alone: the task's metadata holds custody alone, its messages none, and the answer
///   echoes custody alone;
/// - send alone: the task's metadata holds send's decision alone, echoed alone;
/// - both: both, echoed in the order named;
/// - the read naming send: nothing of ours, and no `A2A-Extensions`.
#[test]
fn each_named_extension_is_sent_and_echoed_alone() {
    let send = |names: &[&str]| {
        let named = names.iter().map(|name| uri(name)).collect::<Vec<_>>();
        let edge = Edge::start(every(), development());
        let call = edge.rpc(BO, "SendMessage", &asking(&json!({})));
        let answer = call.with("a2a-extensions", &named.join(", ")).send();
        assert_eq!(
            answer.header("a2a-extensions"),
            Some(named.join(", ").as_str())
        );
        let task = answer.json()["result"]["task"].clone();
        let told = ours(&task).into_iter().map(|(key, _)| key);
        assert_eq!(told.collect::<Vec<_>>(), named, "{task}");
        task
    };

    let custody = send(&["custody"]);
    let decided = send(&["send"]);
    send(&["custody", "send"]);
    let edge = Edge::start(asked(0), development());
    let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
    let read = call.with("a2a-extensions", &uri("send")).send();

    assert_eq!(
        custody["metadata"][uri("custody")]["position"],
        "input_required"
    );
    assert_eq!(
        decided["metadata"][uri("send")],
        json!({ "wake": { "decision": "deferred" } })
    );
    assert_eq!(read.header("a2a-extensions"), None);
    assert_eq!(bare(&read.json()), read.json());
}

/// A version of ours munus lacks is ignored, and none other is used in its place.
///
/// Scenario: `task-1` read naming `custody/v2`, and naming custody's address in capitals.
///
/// Expected behavior:
/// - both answers are the answer naming nothing, with no `A2A-Extensions`.
#[test]
fn a_version_munus_lacks_is_ignored_and_none_falls_back() {
    let edge = Edge::start(asked(0), development());
    let read = |named: Option<&str>| {
        let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
        match named {
            Some(named) => call.with("a2a-extensions", named),
            None => call,
        }
        .send()
    };

    let none = read(None);
    let later = read(Some(&format!("{BASE}custody/v2")));
    let shouted = read(Some(&uri("custody").to_uppercase()));

    assert_eq!(later, none);
    assert_eq!(shouted, none);
}

/// Every card declares munus's two extensions, none required, whoever may read it.
///
/// Scenario: bo's runtime says it may be woken; its card read where cards are anyone's, and where
/// they are for those let in, with the token.
///
/// Expected behavior:
/// - both declare custody and then send, and nothing else, each `required: false`, each under the
///   base;
/// - the two are the same declarations but for send's `params`, which `cards.rs` holds.
#[test]
fn every_extension_is_declared_and_none_required() {
    let machine = || Scripted::default().carding("agent/bo", r#"{"wakeable":true}"#);
    let read = |cards: Cards| {
        let facing = munus_api_a2a::Facing {
            cards,
            ..development()
        };
        let edge = Edge::start(machine(), facing);
        let answer = edge
            .call("GET", &format!("{BO}/.well-known/agent-card.json"))
            .send();
        assert_eq!(answer.status(), 200, "{answer:?}");
        answer.json()["capabilities"]["extensions"].clone()
    };

    let public = read(Cards::Anyone);
    let mut let_in = read(Cards::LetIn);

    assert_eq!(public, declared(None));
    let addresses = (public.as_array().unwrap().iter()).map(|declared| declared["uri"].clone());
    assert_eq!(addresses.collect::<Vec<_>>(), [uri("custody"), uri("send")]);
    for declared in public.as_array().unwrap() {
        assert_eq!(declared["required"], false);
        assert!(declared["uri"].as_str().unwrap().starts_with(BASE));
    }
    let_in[1].as_object_mut().unwrap().remove("params");
    assert_eq!(let_in, public);
}
