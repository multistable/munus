// SPDX-License-Identifier: Apache-2.0
//! Calls held open, and their share of the edge's connections: a send held until its task ends or
//! asks takes a place, and one that finds none is refused busy, before anything is sent.

use munus_api_a2a::Bounds;
use serde_json::{Value, json};

use crate::edge::{BO, Edge, development};
use crate::scripted::receipt;
use crate::sends::{acts, error, sending, waits};
use crate::tasks::machine;

/// Sends held until their tasks end or ask take a share of the edge's connections, and one that
/// finds it full is refused at once, busy, worth trying again, before anything is sent; a card, a
/// task and a send answered at once are still answered.
///
/// Scenario: an edge of four connections, whose share of held calls is three, over a machine that
/// opens `task-1` for every send and never answers a wait on it; the guest sends `m1`, `m2` and `m3`,
/// each held, on connections it does not read. Then it sends `m4` over JSON-RPC, and `m5` over
/// HTTP+JSON; reads bo's card and `task-1`; and sends `m6`, asking to be answered at once.
///
/// Expected behavior:
/// - `m4` is refused in a 200, its error `BUSY`, and `m5` 503, its error `BUSY`, each with
///   `Retry-After: 1`, the message saying what the caller did and what to do, and nothing of a
///   wait;
/// - the card is answered 200, and `task-1` and `m6` the task;
/// - the acts made are `m1`, `m2`, `m3` and `m6`: neither refused send was made.
#[test]
fn held_sends_take_a_share_of_the_connections_and_leave_the_rest_answered() {
    let machine = machine(&json!({}), &[])
        .acting(
            "send",
            vec![receipt("send", &[("message", "m"), ("task", "task-1")])],
        )
        .holding("task-1");
    let bounds = Bounds {
        connections: 4,
        ..munus_api_a2a::BOUNDS
    };
    let edge = Edge::bounded(machine, development(), bounds);
    let numbered = |n: u32| {
        sending(
            &json!([{ "text": format!("sum {n}") }]),
            &json!({ "messageId": format!("m{n}") }),
        )
    };
    let held: Vec<_> = (1..=3)
        .map(|n| edge.rpc(BO, "SendMessage", &numbered(n)).held())
        .collect();
    let waiting = |edge: &Edge| waits(edge).len() == 3;
    held_until(&edge, 3);

    let rpc = edge.rpc(BO, "SendMessage", &numbered(4)).send();
    let http = (edge.call("POST", &format!("{BO}/message:send")))
        .carrying(&numbered(5).to_string())
        .send();
    let card = edge
        .call("GET", &format!("{BO}/.well-known/agent-card.json"))
        .send();
    let task = edge.rpc(BO, "GetTask", &json!({ "id": "task-1" })).send();
    let mut quick = numbered(6);
    quick["configuration"] = json!({ "returnImmediately": true });
    let at_once = edge.rpc(BO, "SendMessage", &quick).send();
    drop(held);

    assert!(waiting(&edge));
    assert_eq!(
        (rpc.status(), error(&rpc)),
        (200, (-32603, json!("BUSY"))),
        "{}",
        rpc.body()
    );
    let reason = http.json()["error"]["details"][0]["reason"].clone();
    assert_eq!(
        (http.status(), reason),
        (503, json!("BUSY")),
        "{}",
        http.body()
    );
    let said = rpc.json()["error"]["message"].as_str().unwrap().to_owned();
    assert!(
        said.starts_with("This agent holds as many calls open as it can now."),
        "{said}"
    );
    assert!(!said.contains("wait"), "{said}");
    assert_eq!(
        (rpc.header("retry-after"), http.header("retry-after")),
        (Some("1"), Some("1"))
    );
    assert_eq!(card.status(), 200);
    assert_eq!(task.json()["result"]["id"], "task-1", "{}", task.body());
    assert_eq!(
        at_once.json()["result"]["task"]["id"],
        "task-1",
        "{}",
        at_once.body()
    );
    let ids: Vec<Value> = acts(&edge).iter().map(|act| act["id"].clone()).collect();
    assert_eq!(ids, ["m1", "m2", "m3", "m6"].map(|id| json!(id)));
}

/// Returns once the machine of `edge` was asked `count` waits, or after three seconds.
fn held_until(edge: &Edge, count: usize) {
    // A channel no one sends on paces the looks, a hundredth of a second apart.
    let (_pace, paced) = std::sync::mpsc::channel::<()>();
    for _ in 0..300 {
        if waits(edge).len() >= count {
            return;
        }
        let _paced = paced.recv_timeout(std::time::Duration::from_millis(10));
    }
}

/// An edge whose bounds nobody set holds 48 sends of its 64 connections, `listen`'s share, and
/// refuses the 49th busy.
///
/// Scenario: an edge made with the edge's own bounds, over a machine that opens `task-1` for every
/// send and never answers a wait on it; the guest sends 48 messages, each held, on connections it
/// does not read; then a 49th.
///
/// Expected behavior:
/// - the 48 are held, each its wait;
/// - the 49th is refused `BUSY`, and is not made.
#[test]
fn the_edge_s_own_share_of_held_calls_is_48() {
    let machine = machine(&json!({}), &[])
        .acting(
            "send",
            vec![receipt("send", &[("message", "m"), ("task", "task-1")])],
        )
        .holding("task-1");
    let edge = Edge::start(machine, development());
    let numbered = |n: u32| {
        sending(
            &json!([{ "text": format!("sum {n}") }]),
            &json!({ "messageId": format!("m{n}") }),
        )
    };
    let held: Vec<_> = (1..=48)
        .map(|n| edge.rpc(BO, "SendMessage", &numbered(n)).held())
        .collect();
    held_until(&edge, 48);

    let past = edge.rpc(BO, "SendMessage", &numbered(49)).send();
    let waited = waits(&edge).len();
    drop(held);

    assert_eq!(waited, 48);
    assert_eq!(error(&past), (-32603, json!("BUSY")), "{}", past.body());
    assert!(acts(&edge).iter().all(|act| act["id"] != "m49"));
}
