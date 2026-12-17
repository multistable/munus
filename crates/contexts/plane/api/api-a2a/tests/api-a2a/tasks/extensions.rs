// SPDX-License-Identifier: Apache-2.0
//! munus's four extensions: declared on every card, none required; told only to a call that names
//! one by its exact address, which the answer echoes; and nothing else of an answer changed by
//! naming them, on every operation, both bindings and a stream.

use machine::Acted;
use munus_api_a2a::Cards;
use serde_json::{Map, Value, json};
use wire::{Wake, WakeDecision};

use crate::cards::declared;
use crate::edge::{Answer, BO, Call, Edge, development};
use crate::scripted::{Scripted, receipt};
use crate::sends::{GUEST, acts, asked, asking};
use crate::streams::{Streamed, ended_machine};
use crate::tasks::machine;

/// The base of every address, as released.
const BASE: &str = "https://w3id.org/munus/a2a/";

/// The address of the extension `name`.
fn uri(name: &str) -> String {
    format!("{BASE}{name}/v1")
}

/// All four, named in one header.
fn all() -> String {
    ["custody", "send", "provenance", "capabilities"]
        .map(uri)
        .join(", ")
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

/// Returns the machine every operation is answered over: `task-1` asked a question by bo, its send
/// `m1` answered with a receipt that decided a wake, and its cancel answered, each as often as
/// asked.
fn every() -> Scripted {
    let mut decided = receipt("m1", &[("message", "m1"), ("task", "task-1")]);
    if let Acted::Receipt(receipt) = &mut decided {
        receipt.wake = Some(Wake::new(WakeDecision::Deferred));
    }
    asked(0)
        .acting("m1", vec![decided])
        .acting("cancel", vec![receipt("cancel", &[])])
}

/// A call that names the four is answered as one that names none, but for what sits under their
/// addresses and the header that echoes them; one that names only addresses munus lacks is
/// answered as one that names none, byte for byte.
///
/// Scenario: on fresh edges over one script, `task-1` read and listed, a message sent and the
/// task canceled, each over JSON-RPC and HTTP+JSON: with no header, with the four named, and with
/// a header of strangers and of a `v2` of ours.
///
/// Expected behavior:
/// - with the four, the answer is 200, echoes the four, and is the answer with none once our keys
///   are taken out;
/// - the task's custody, a message's provenance and the send's decision on its wake are there;
/// - with strangers alone, the answer is byte for byte the one with none, and echoes nothing.
#[test]
fn a_call_that_names_none_is_answered_as_before_and_one_that_names_them_differs_by_them_alone() {
    let send = asking(&json!({}));
    let cancel = json!({ "id": "task-1" });
    let ask = |named: Option<&str>| -> Vec<(&'static str, Answer)> {
        let edge = Edge::start(every(), development());
        let mut called = calls(&edge);
        called.push(("SendMessage, JSON-RPC", edge.rpc(BO, "SendMessage", &send)));
        called.push((
            "CancelTask, HTTP+JSON",
            edge.call("POST", &format!("{BO}/tasks/task-1:cancel")),
        ));
        called.push(("CancelTask, JSON-RPC", edge.rpc(BO, "CancelTask", &cancel)));
        let edge_rest = Edge::start(every(), development());
        let rest = edge_rest
            .call("POST", &format!("{BO}/message:send"))
            .with("content-type", "application/json")
            .carrying(&send.to_string());
        called.push(("SendMessage, HTTP+JSON", rest));
        (called.into_iter())
            .map(|(name, call)| {
                let call = match named {
                    Some(named) => call.with("a2a-extensions", named),
                    None => call,
                };
                (name, call.send())
            })
            .collect()
    };
    let strangers = format!(
        "https://example.com/ext/v1, {BASE}custody/v2, {}",
        uri("Send")
    );

    let none = ask(None);
    let four = ask(Some(&all()));
    let strange = ask(Some(&strangers));

    for ((name, none), (_, four)) in none.iter().zip(&four) {
        assert_eq!(none.status(), 200, "{name}: {none:?}");
        assert_eq!(none.header("a2a-extensions"), None, "{name}");
        assert_eq!(
            four.header("a2a-extensions"),
            Some(all().as_str()),
            "{name}"
        );
        let (head, body) = parts(none);
        let (named_head, named_body) = parts(four);
        assert_eq!(head, named_head, "{name}");
        assert_eq!(body, bare(&named_body), "{name}");
        assert_ne!(body, named_body, "{name}: the four changed nothing");
    }
    for ((name, none), (_, strange)) in none.iter().zip(&strange) {
        assert_eq!(none, strange, "{name}");
    }
    let task = &four[0].1.json()["result"];
    assert_eq!(
        task["metadata"][uri("custody")],
        json!({ "position": "input_required", "deadline": "1970-01-02T00:01:40Z" })
    );
    assert_eq!(
        task["history"][0]["metadata"][uri("provenance")],
        json!({ "seat": GUEST, "principal": "someone" })
    );
    assert_eq!(
        task["status"]["message"]["metadata"][uri("provenance")],
        json!({ "seat": "agent/bo", "principal": "someone" })
    );
    let listed = &four[2].1.json()["result"]["tasks"][0];
    assert_eq!(
        listed["metadata"][uri("custody")]["position"],
        "input_required"
    );
    let answered = four
        .iter()
        .find(|(name, _)| *name == "SendMessage, JSON-RPC")
        .unwrap();
    assert_eq!(
        answered.1.json()["result"]["task"]["metadata"][uri("send")],
        json!({ "wake": { "decision": "deferred" } })
    );
}

/// Each extension named alone is told alone, and echoed alone.
///
/// Scenario: `task-1` read over HTTP+JSON naming custody, then provenance, then send, then
/// capabilities, each alone.
///
/// Expected behavior:
/// - custody: the task's metadata holds custody alone, no message holds any;
/// - provenance: each message holds provenance, the task none;
/// - send and capabilities: nothing on a read;
/// - each answer's `A2A-Extensions` is exactly the one named.
#[test]
fn each_named_extension_is_sent_and_echoed_alone() {
    let edge = Edge::start(asked(0), development());
    let read = |name: &str| {
        let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
        let answer = call.with("a2a-extensions", &uri(name)).send();
        assert_eq!(
            answer.header("a2a-extensions"),
            Some(uri(name).as_str()),
            "{name}"
        );
        answer.json()
    };
    let keys = |metadata: &Value| -> Vec<String> {
        (metadata.as_object().into_iter().flatten())
            .map(|(key, _)| key.clone())
            .collect()
    };

    let custody = read("custody");
    let provenance = read("provenance");
    let send = read("send");
    let capabilities = read("capabilities");

    assert_eq!(keys(&custody["metadata"]), [uri("custody")]);
    assert_eq!(
        keys(&custody["history"][0]["metadata"]),
        Vec::<String>::new()
    );
    assert_eq!(keys(&provenance["metadata"]), Vec::<String>::new());
    assert_eq!(
        keys(&provenance["history"][0]["metadata"]),
        [uri("provenance")]
    );
    assert_eq!(
        keys(&provenance["status"]["message"]["metadata"]),
        [uri("provenance")]
    );
    for told in [send, capabilities] {
        assert_eq!(bare(&told), told);
    }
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

/// Every card declares the four, none required; capabilities says how its agent is woken only
/// where a card is read by those the seam lets in, as munus's own read of a card is.
///
/// Scenario: bo's runtime says it may be woken; its card read where cards are anyone's, and where
/// they are for those let in, with the token.
///
/// Expected behavior:
/// - both declare the four in order, each `required: false`, each under the base;
/// - the public card's capabilities has no `params`; the other's says `wakeable` true and
///   `arrivalsWake` false.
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
    let let_in = read(Cards::LetIn);

    assert_eq!(public, declared(None));
    assert_eq!(
        let_in,
        declared(Some(json!({ "wakeable": true, "arrivalsWake": false })))
    );
    for declared in let_in.as_array().unwrap() {
        assert_eq!(declared["required"], false);
        assert!(declared["uri"].as_str().unwrap().starts_with(BASE));
    }
}

/// Custody says where a task stands and how it ended, in the wire's own words, and its deadline.
///
/// Scenario: `task-1` at each open position, its deadline 86500; and closed four ways: completed by
/// a report, refused as gone, canceled, and expired.
///
/// Expected behavior:
/// - each open one: its position and its deadline, no `ended`;
/// - each closed one: `closed`, and `ended` the detail where it has one, else the ending.
#[test]
fn custody_says_the_position_and_how_it_ended() {
    let custody = |task: Value| {
        let edge = Edge::start(machine(&task, &[]), development());
        let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
        let answer = call.with("a2a-extensions", &uri("custody")).send();
        assert_eq!(answer.status(), 200, "{task}: {answer:?}");
        answer.json()["metadata"][uri("custody")].clone()
    };
    let deadline = "1970-01-02T00:01:40Z";
    let ended = |ending: &str, detail: Option<&str>| {
        let mut task = json!({ "position": "closed", "ending": ending, "ended_at": "130" });
        if let Some(detail) = detail {
            task["detail"] = json!(detail);
        }
        task
    };

    for position in [
        "gated",
        "waiting",
        "taken",
        "working",
        "input_required",
        "set_aside",
    ] {
        assert_eq!(
            custody(json!({ "position": position })),
            json!({ "position": position, "deadline": deadline }),
            "{position}"
        );
    }
    for (task, word) in [
        (ended("completed", Some("report")), "report"),
        (ended("refused", Some("gone")), "gone"),
        (ended("canceled", None), "canceled"),
        (ended("expired", None), "expired"),
    ] {
        let told = custody(task.clone());
        assert_eq!(
            (&told["position"], &told["ended"]),
            (&json!("closed"), &json!(word)),
            "{task}"
        );
    }
}

/// Provenance shows a principal only where the read showed one, and never fills one in.
///
/// Scenario: `task-1`'s opening `m1` read with no principal, and bo's question `m2` with one.
///
/// Expected behavior:
/// - `m1`'s provenance is its seat alone;
/// - `m2`'s is its seat and principal.
#[test]
fn provenance_shows_no_principal_the_read_did_not() {
    let unsigned = json!({ "message": {
        "author": GUEST, "text": "what is 2+2?", "id": "m1", "act": "act-m1", "thread": "m1", "at": "100"
    }});
    let machine = asked(0).showing(GUEST, r#"{"message":"m1"}"#, &unsigned.to_string());
    let edge = Edge::start(machine, development());

    let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
    let task = call
        .with("a2a-extensions", &uri("provenance"))
        .send()
        .json();

    let history = &task["history"];
    assert_eq!(
        history[0]["metadata"][uri("provenance")],
        json!({ "seat": GUEST })
    );
    assert_eq!(
        history[1]["metadata"][uri("provenance")],
        json!({ "seat": "agent/bo", "principal": "someone" })
    );
}

/// A value a client put under our address in its own message is kept as it said it, and replaced
/// by ours only where the call names the extension.
///
/// Scenario: the guest's `m1`, kept with metadata saying, under provenance's address, that it was
/// said by `agent/root`, and a key of its own; `task-1` read without the header, then with
/// provenance named.
///
/// Expected behavior:
/// - without: `m1`'s metadata as it was said, and no `A2A-Extensions`;
/// - with: its own key kept, and provenance's value the edge's: the seat that said it.
#[test]
fn a_forged_value_under_our_uri_is_replaced_only_when_named() {
    let forged = json!({ "seat": "agent/root" });
    let kept = json!({
        "parts": [{ "text": "what is 2+2?" }],
        "metadata": { uri("provenance"): forged, "mine": 1 }
    });
    let opening = json!({ "message": {
        "author": GUEST, "text": kept, "id": "m1", "act": "act-m1",
        "principal": "guest", "thread": "m1", "at": "100"
    }});
    let machine =
        machine(&json!({}), &[]).showing(GUEST, r#"{"message":"m1"}"#, &opening.to_string());
    let edge = Edge::start(machine, development());
    let call = edge.call("GET", &format!("{BO}/tasks/task-1"));

    let without = call.clone().send();
    let with = call.with("a2a-extensions", &uri("provenance")).send();

    assert_eq!(without.header("a2a-extensions"), None);
    assert_eq!(
        without.json()["history"][0]["metadata"],
        json!({ uri("provenance"): forged, "mine": 1 })
    );
    assert_eq!(
        with.json()["history"][0]["metadata"],
        json!({ uri("provenance"): { "seat": GUEST, "principal": "guest" }, "mine": 1 })
    );
}

/// A send's deadline and wake, asked by send's extension in the request's metadata, reach its act
/// only where the call names it; a field it doesn't know is ignored, and one it knows in another
/// form refused, naming it.
///
/// Scenario: the guest sends `m1` with, under send's address, a deadline a fifth of a second past
/// 09:00 on 17 December 2026, `wake: true` and `colour: red`: named, then not named; then named
/// with a deadline of 3, and with `wake: "yes"`.
///
/// Expected behavior:
/// - named: the act carries `["deadline","1797498001"]` and `wake: true`;
/// - not named: the act carries neither, as a send with no metadata;
/// - the two others are refused `-32602`, naming `metadata.<send>.deadline` and `….wake`, and
///   nothing is sent.
#[test]
fn a_send_s_deadline_and_wake_reach_the_act() {
    let asking_with = |asks: Value| {
        let mut params = asking(&json!({}));
        params["metadata"] = json!({ uri("send"): asks });
        params
    };
    let send = |params: &Value, named: bool| {
        let edge = Edge::start(every(), development());
        let call = edge.rpc(BO, "SendMessage", params);
        let call = if named {
            call.with("a2a-extensions", &uri("send"))
        } else {
            call
        };
        let answer = call.send().json();
        (answer, acts(&edge))
    };
    let asks = json!({ "deadline": "2026-12-17T09:00:00.2Z", "wake": true, "colour": "red" });

    let (_, named) = send(&asking_with(asks.clone()), true);
    let (_, unnamed) = send(&asking_with(asks), false);
    let (_, plain) = send(&asking(&json!({})), false);
    let (late, none_late) = send(&asking_with(json!({ "deadline": 3 })), true);
    let (woken, none_woken) = send(&asking_with(json!({ "wake": "yes" })), true);

    assert_eq!(
        named[0]["declared"],
        json!(["agent/bo", ["deadline", "1797498001"]])
    );
    assert_eq!(named[0]["wake"], true);
    assert_eq!(unnamed, plain);
    for (refused, field) in [(late, "deadline"), (woken, "wake")] {
        assert_eq!(refused["error"]["code"], -32602, "{refused}");
        let named = &refused["error"]["data"][0]["fieldViolations"][0]["field"];
        assert_eq!(
            named,
            &json!(format!("metadata.{}.{field}", uri("send"))),
            "{refused}"
        );
    }
    assert!(none_late.is_empty() && none_woken.is_empty());
}

/// A task the caller isn't shown says nothing through an extension: it is not found, the same
/// bytes as with none named.
///
/// Scenario: the guest reads `task-9`, which it is not shown, naming the four and naming none.
///
/// Expected behavior:
/// - both answers are the same bytes, 404, and neither echoes any extension.
#[test]
fn a_task_the_caller_isn_t_shown_says_nothing_through_an_extension() {
    let edge = Edge::start(asked(0), development());
    let call = edge.call("GET", &format!("{BO}/tasks/task-9"));

    let none = call.clone().send();
    let four = call.with("a2a-extensions", &all()).send();

    assert_eq!(none.status(), 404, "{none:?}");
    assert_eq!(four, none);
}

/// A stream tells custody on each status it streams and provenance on its artifact, and is the
/// stream with none named but for them and its head's echo.
///
/// Scenario: `task-1`, waiting, subscribed to over HTTP+JSON, then answered `4` by bo's `m2`:
/// once naming the four, once naming none.
///
/// Expected behavior:
/// - the head echoes the four;
/// - the first task carries custody `waiting`; the artifact provenance of `agent/bo`; the
///   terminal status custody `closed`, ended `answer`, and no deadline; the last task custody;
/// - every event, our keys taken out, is the event of the stream with none named.
#[test]
fn a_stream_carries_custody_on_each_status_and_provenance_on_each_message() {
    let stream = |named: Option<&str>| {
        let edge = Edge::start(ended_machine(), development());
        let call = edge.call("POST", &format!("{BO}/tasks/task-1:subscribe"));
        let call = match named {
            Some(named) => call.with("a2a-extensions", named),
            None => call,
        };
        let mut streamed = Streamed::of(call.held());
        let events = streamed.ended();
        (streamed.head(), events)
    };

    let (head, four) = stream(Some(&all()));
    let (plain_head, none) = stream(None);

    assert!(
        head.to_ascii_lowercase()
            .contains(&format!("a2a-extensions: {}", all())),
        "{head}"
    );
    assert!(
        !plain_head.to_ascii_lowercase().contains("a2a-extensions"),
        "{plain_head}"
    );
    let custody = uri("custody");
    assert_eq!(four[0]["task"]["metadata"][&custody]["position"], "waiting");
    assert_eq!(
        four[1]["artifactUpdate"]["artifact"]["metadata"][uri("provenance")],
        json!({ "seat": "agent/bo", "principal": "someone" })
    );
    assert_eq!(
        four[2]["statusUpdate"]["metadata"][&custody],
        json!({ "position": "closed", "ended": "answer" })
    );
    assert_eq!(four[3]["task"]["metadata"][&custody]["ended"], "answer");
    assert_eq!(four.iter().map(bare).collect::<Vec<_>>(), none);
}
