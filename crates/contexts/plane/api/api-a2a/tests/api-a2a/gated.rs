// SPDX-License-Identifier: Apache-2.0
//! A send that a rule of the space's owner gates: answered a message of the agent's that says what
//! is true of it, over both bindings; and its retry, which the kernel cannot yet answer, refused in
//! A2A's terms with its reason.

use machine::{Acted, Failed};
use serde_json::{Value, json};
use wire::Receipt;

use crate::edge::{BO, Edge, development};
use crate::sends::{acts, asking, error, waits};
use crate::tasks::machine;

/// The receipt of the send `m1`, gated: recorded, and no task open.
pub fn gated() -> Acted {
    let receipt = json!({
        "id": "m1", "digest": format!("sha256:{}", "0".repeat(64)), "outcome": "gated",
        "opened": [{ "kind": "gated", "fact": "gated-1" }]
    });
    Acted::Receipt(serde_json::from_value::<Receipt>(receipt).unwrap())
}

/// A send that a rule of the space's owner gates is answered a message of the agent's: it waits for
/// an approval, it is recorded, and no task is open; nothing is held, and no task is read. Its
/// retry, which the kernel answers not built, is refused `UnsupportedOperationError`, its reason
/// `not_built` and the kernel's words.
///
/// Scenario: a machine that answers the send `m1` gated, then fails its retry not built; the guest
/// sends `m1` over JSON-RPC, then over HTTP+JSON under a conversation of its own name, then again
/// over JSON-RPC.
///
/// Expected behavior:
/// - the first two are answered a `message`, the agent's, `m1:waiting`, saying the owner's rule,
///   that it is recorded and that no task is open; the second's conversation is the one it named;
/// - neither waited, and the machine was asked to make the send each time;
/// - the third is refused `-32004`, its reason `not_built`, with the kernel's words.
#[test]
fn a_send_an_owner_s_rule_gates_is_answered_what_is_true_of_it() {
    let retry = Failed::NotBuilt(
        "a retry of a gated act, which may have passed since (§8.1, step 2)".to_owned(),
    );
    let machine = machine(&json!({}), &[])
        .acting("m1", vec![gated(), gated()])
        .failing_act("m1", retry);
    let edge = Edge::start(machine, development());

    let rpc = edge.rpc(BO, "SendMessage", &asking(&json!({}))).send();
    let named = asking(&json!({ "contextId": "trip" }));
    let http = (edge.call("POST", &format!("{BO}/message:send")))
        .carrying(&named.to_string())
        .send();
    let again = edge.rpc(BO, "SendMessage", &asking(&json!({}))).send();

    let message = rpc.json()["result"]["message"].clone();
    assert_eq!(
        (message["messageId"].clone(), message["role"].clone()),
        (json!("m1:waiting"), json!("ROLE_AGENT")),
        "{}",
        rpc.body()
    );
    let said = message["parts"][0]["text"].as_str().unwrap();
    for words in [
        "owner has a rule",
        "waits for an approval",
        "recorded",
        "no task is open",
    ] {
        assert!(said.contains(words), "{said}");
    }
    let named_message = http.json()["message"].clone();
    assert_eq!(
        (http.status(), named_message["contextId"].clone()),
        (200, json!("trip"))
    );
    assert_eq!(named_message["parts"], message["parts"]);
    assert_eq!(waits(&edge), Vec::<String>::new());
    assert_eq!(acts(&edge).len(), 3);
    assert_eq!(error(&again), (-32004, json!("UNSUPPORTED_OPERATION")));
    let metadata = &again.json()["error"]["data"][0]["metadata"];
    assert_eq!(metadata["reason"], "not_built");
    let words: Value = metadata["said"].clone();
    assert!(
        words.as_str().unwrap().contains("a retry of a gated act"),
        "{words}"
    );
}
