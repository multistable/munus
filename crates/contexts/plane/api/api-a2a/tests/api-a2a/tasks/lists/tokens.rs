// SPDX-License-Identifier: Apache-2.0
//! A page's token: refused, with the same words, where it was altered or made for another caller,
//! agent or filters; and one written by hand, with a digest that holds, lists only its writer's own.

use serde_json::{Value, json};

use super::{GUEST, ids, list, listed, with};
use crate::edge::{BO, Edge, development};
use crate::scripted::Scripted;

/// The guest's three tasks at bo and ana's three, each at its own second.
fn edge() -> Edge {
    let guest = [
        ("task-1", "waiting", 100, None),
        ("task-2", "waiting", 110, None),
        ("task-3", "waiting", 120, None),
    ];
    let ana = [
        ("task-4", "waiting", 105, None),
        ("task-5", "waiting", 115, None),
        ("task-6", "waiting", 125, None),
    ];
    let machine = with(with(Scripted::default(), GUEST, &guest), "a2a/ana", &ana);
    Edge::start(machine, development())
}

/// The token of the guest's first page of one, listed with `query` besides.
fn first_token(edge: &Edge, query: &str) -> String {
    let first = list(edge, &format!("?pageSize=1{query}"));
    first["nextPageToken"].as_str().unwrap().to_owned()
}

/// Returns `bytes` in lowercase hexadecimal.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let digit = |nibble: u8| char::from_digit(u32::from(nibble), 16).unwrap();
        hex.extend([digit(byte >> 4), digit(byte & 0xf)]);
        hex
    })
}

/// A token altered, or used by another caller, at another agent or with other filters, is refused
/// with the same bytes, naming `pageToken`, and says nothing of why.
///
/// Scenario: the guest's first page of one gives a token. A digit of it changed; ana's use of it;
/// the guest's use of it at `agent/dee`; and the guest's use of it with a state named.
///
/// Expected behavior:
/// - each is answered 400, `INVALID_ARGUMENT` on `pageToken`, the four the same
///   bytes; and over JSON-RPC alike.
#[test]
fn a_token_is_refused_where_altered_or_of_another_caller_agent_or_filters() {
    let edge = edge();
    let token = first_token(&edge, "");
    let mut altered = token.clone().into_bytes();
    let last = altered.last_mut().unwrap();
    *last = if *last == b'0' { b'1' } else { b'0' };
    let altered = String::from_utf8(altered).unwrap();
    let dee = "/a2a/dev/agent/dee";

    let answers = [
        listed(&edge, "guest", &format!("?pageToken={altered}")),
        listed(&edge, "ana", &format!("?pageToken={token}")),
        (edge.call("GET", &format!("{dee}/tasks?pageToken={token}")))
            .with("munus-principal", "guest")
            .send(),
        listed(
            &edge,
            "guest",
            &format!("?status=TASK_STATE_SUBMITTED&pageToken={token}"),
        ),
    ];
    let rpc = (edge.rpc(BO, "ListTasks", &json!({ "pageToken": altered })))
        .with("munus-principal", "guest")
        .send()
        .json();

    for answer in &answers {
        assert_eq!(answer, &answers[0]);
    }
    let error = answers[0].json();
    assert_eq!(answers[0].status(), 400);
    assert_eq!(
        error["error"]["details"][0]["fieldViolations"][0]["field"],
        "pageToken"
    );
    assert_eq!(
        rpc["error"]["data"][0]["fieldViolations"][0]["field"],
        "pageToken"
    );
}

/// A token written by hand, at another caller's place in the order and with a digest that holds for
/// its writer, lists only its writer's own tasks after that place: a token protects nothing, since
/// every page is read with its caller's own rights.
///
/// Scenario: ana's tasks stand at 105, 115 and 125, the guest's at 100, 110 and 120. The guest
/// writes the token of a page ending at ana's `task-6`, at 125, with its own digest, and lists from
/// it.
///
/// Expected behavior:
/// - the guest's three tasks, and none of ana's; counted 3.
#[test]
fn a_token_forged_with_a_correct_digest_lists_only_the_forger_s_own() {
    let edge = edge();
    let bound = json!(["guest", GUEST, "agent/bo", null, null, null, 125, "task-6"]);
    let digest = hex(&hmac_sha256::Hash::hash(bound.to_string().as_bytes()));
    let forged = format!("l1.125.{}.{digest}", hex(b"task-6"));

    let answer = list(&edge, &format!("?pageToken={forged}"));

    assert_eq!(ids(&answer), ["task-3", "task-2", "task-1"]);
    assert_eq!(answer["totalSize"], Value::from(3));
}

/// A token holds no name in the clear: neither the caller's, the agent's nor the task's.
///
/// Scenario: the guest's first page of one, in the conversation named by none.
///
/// Expected behavior:
/// - its token holds none of `guest`, `agent`, `bo` and `task-`.
#[test]
fn a_token_holds_no_name_in_the_clear() {
    let edge = edge();

    let token = first_token(&edge, "");

    assert!(token.starts_with("l1."), "{token}");
    for name in ["guest", "agent", "bo", "task-"] {
        assert!(!token.contains(name), "{token}");
    }
}
