// SPDX-License-Identifier: Apache-2.0
//! Each page's examples are what the edge tells: for each extension, the values it gives over the
//! scenarios its page shows are its page's examples, neither more nor fewer. The tests of `xtask`
//! hold each example to its schema, so between them each value told meets its schema.

use std::path::Path;

use machine::Acted;
use munus_api_a2a::Facing;
use serde_json::{Value, json};
use wire::{Text, Wake, WakeDecision};

use super::{all, ours, uri};
use crate::edge::{BO, Edge, development};
use crate::scripted::{Scripted, receipt};
use crate::sends::{acts, asked, asking};
use crate::tasks::machine;

/// Returns the values of `name` in the examples of its page, `docs/a2a/<name>/v1.md`, sorted.
fn examples(name: &str) -> Vec<Value> {
    let pages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../../docs/a2a");
    let page = std::fs::read_to_string(pages.join(name).join("v1.md")).unwrap();
    let blocks = (page.split("```json\n").skip(1))
        .map(|rest| rest.split("```").next().unwrap_or_default())
        .map(|block| serde_json::from_str::<Value>(block).unwrap());
    sorted(&blocks.collect::<Vec<_>>(), name)
}

/// Returns the values of `name` that `told` holds, sorted and each once.
fn sorted(told: &[Value], name: &str) -> Vec<Value> {
    let mut found: Vec<Value> = (told.iter().flat_map(ours))
        .filter(|(key, _)| *key == uri(name))
        .map(|(_, value)| value)
        .collect();
    found.sort_by_key(canonical);
    found.dedup();
    found
}

/// Returns `value` as text with each object's keys in order, so that values equal as JSON sort as
/// one whatever order their keys came in: a card's `params` are a map with no order of its own.
fn canonical(value: &Value) -> String {
    match value {
        Value::Object(object) => {
            let mut fields: Vec<_> = object.iter().collect();
            fields.sort_by_key(|(key, _)| *key);
            let fields = (fields.into_iter())
                .map(|(key, inner)| format!("{}:{}", Value::from(key.as_str()), canonical(inner)));
            format!("{{{}}}", fields.collect::<Vec<_>>().join(","))
        }
        Value::Array(items) => {
            let items = items.iter().map(canonical).collect::<Vec<_>>();
            format!("[{}]", items.join(","))
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.to_string(),
    }
}

/// What `task-1`, whose fields `task` says more of, is answered with every extension named.
fn read(scripted: Scripted) -> Value {
    let edge = Edge::start(scripted, development());
    let call = edge.call("GET", &format!("{BO}/tasks/task-1"));
    call.with("a2a-extensions", &all()).send().json()
}

/// The answer to a send whose receipt decided `wake`, with every extension named.
fn sent(wake: Wake) -> Value {
    let mut decided = receipt("m1", &[("message", "m1"), ("task", "task-1")]);
    if let Acted::Receipt(receipt) = &mut decided {
        receipt.wake = Some(wake);
    }
    let edge = Edge::start(asked(0).acting("m1", vec![decided]), development());
    let call = edge.rpc(BO, "SendMessage", &asking(&json!({})));
    call.with("a2a-extensions", &all()).send().json()
}

/// For each extension, the values the edge tells over the scenarios its page shows are the
/// page's examples.
///
/// Scenario: with every extension named, `task-1` read waiting, closed by a report, and canceled,
/// each its deadline 09:00 on 17 December 2026; a send whose wake is granted, and one whose wake
/// the card defers; the send of the page's request; and bo's card read by a caller let in.
///
/// Expected behavior:
/// - custody's and send's values, send's on the card too, are their pages' examples;
/// - the page's request reaches the act as its deadline in seconds.
#[test]
fn each_value_the_edge_tells_is_its_page_s_example() {
    let deadline = json!({ "deadline": "1797498000" });
    let at = |more: Value| {
        let mut task = deadline.clone();
        task.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        read(machine(&task, &[]))
    };
    let custody = [
        at(json!({ "position": "waiting" })),
        at(
            json!({ "position": "closed", "ending": "completed", "detail": "report", "ended_at": "130" }),
        ),
        at(json!({ "position": "closed", "ending": "canceled", "ended_at": "130" })),
    ];
    let mut deferred = Wake::new(WakeDecision::Deferred);
    deferred.why = Text::new("card").ok();
    let send = [sent(Wake::new(WakeDecision::Granted)), sent(deferred)];
    let request = examples("send")
        .into_iter()
        .find(|value| value.get("deadline").is_some());
    let mut params = asking(&json!({}));
    params["metadata"] = json!({ uri("send"): request.clone().unwrap() });
    let edge = Edge::start(asked(0), development());
    (edge.rpc(BO, "SendMessage", &params))
        .with("a2a-extensions", &all())
        .send();
    let facing = Facing {
        cards: munus_api_a2a::Cards::LetIn,
        ..development()
    };
    let carding = Scripted::default().carding("agent/bo", r#"{"wakeable":true}"#);
    let card = Edge::start(carding, facing);
    let card = (card.call("GET", &format!("{BO}/.well-known/agent-card.json")))
        .send()
        .json();

    assert_eq!(sorted(&custody, "custody"), examples("custody"));
    let mut told = sorted(&send, "send");
    told.extend(request);
    told.extend(sorted(&[card], "send"));
    told.sort_by_key(canonical);
    assert_eq!(told, examples("send"));
    assert_eq!(
        acts(&edge)[0]["declared"][1],
        json!(["deadline", "1797498000"])
    );
}
