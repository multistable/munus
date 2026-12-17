// SPDX-License-Identifier: Apache-2.0
//! What custody and provenance tell of a task read and streamed: where it stands and how it
//! ended, and who said each message, never more than the read shows.

use serde_json::{Value, json};

use super::{all, bare, uri};
use crate::edge::{BO, Edge, development};
use crate::sends::{GUEST, asked};
use crate::streams::{Streamed, ended_machine};
use crate::tasks::machine;

/// Custody says where a task stands and how it ended, in the wire's own words, and its deadline.
///
/// Scenario: `task-1` at each open position, its deadline 86500; and closed four ways: completed by
/// a report, refused as gone, canceled, and expired.
///
/// Expected behavior:
/// - each open one: its position and its deadline, no `ending`;
/// - each closed one: `closed`, its `ending`, and its `detail` where it has one.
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
    for (ending, detail) in [
        ("completed", Some("report")),
        ("refused", Some("gone")),
        ("canceled", None),
        ("expired", None),
    ] {
        let told = custody(ended(ending, detail));
        assert_eq!(
            (&told["position"], &told["ending"], &told.get("detail")),
            (
                &json!("closed"),
                &json!(ending),
                &detail.map(|d| json!(d)).as_ref()
            ),
            "{ending}"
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

/// Each message's provenance is that of the message it was written of, even where two senders gave
/// their messages the same id.
///
/// Scenario: in `task-1`, bo asks `m2`, its own id `act-m2`; then a third party, `agent/cy`, joins
/// with `m3`, giving it the same id `act-m2`; the task read with provenance named.
///
/// Expected behavior:
/// - both messages are in the history, each under the id its sender gave it, `act-m2`;
/// - bo's keeps bo's seat, cy's keeps cy's, whatever order they were read in.
#[test]
fn two_messages_given_one_id_by_their_senders_each_keep_their_own_provenance() {
    let cy = json!({ "message": {
        "author": "agent/cy", "text": "it is 4", "id": "m3", "act": "act-m2",
        "thread": "task-1", "at": "140"
    }});
    let machine = machine(
        &json!({}),
        &[
            ("m2", "agent/bo", 130, "in which base?"),
            ("m3", "agent/cy", 140, "it is 4"),
        ],
    )
    .showing(GUEST, r#"{"message":"m3"}"#, &cy.to_string());
    let edge = Edge::start(machine, development());

    let task = (edge.call("GET", &format!("{BO}/tasks/task-1")))
        .with("a2a-extensions", &uri("provenance"))
        .send()
        .json();

    let history = &task["history"];
    assert_eq!(
        [&history[1]["messageId"], &history[2]["messageId"]],
        [&json!("act-m2"), &json!("act-m2")]
    );
    assert_eq!(
        history[1]["metadata"][uri("provenance")],
        json!({ "seat": "agent/bo", "principal": "someone" })
    );
    assert_eq!(
        history[2]["metadata"][uri("provenance")],
        json!({ "seat": "agent/cy" })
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

/// A stream tells custody on each status it streams and provenance on its artifact, and is the
/// stream with none named but for them and its head's echo.
///
/// Scenario: `task-1`, waiting, subscribed to over HTTP+JSON, then answered `4` by bo's `m2`:
/// once naming the four, once naming none.
///
/// Expected behavior:
/// - the head echoes custody and provenance, which a subscription carries;
/// - the first task carries custody `waiting`; the artifact provenance of `agent/bo`; the
///   terminal status custody `closed`, `completed` with the detail `answer`, and no deadline; the
///   last task custody;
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

    let used = ["custody", "provenance"].map(uri).join(", ");
    assert!(
        head.to_ascii_lowercase()
            .contains(&format!("a2a-extensions: {used}")),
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
        json!({ "position": "closed", "ending": "completed", "detail": "answer" })
    );
    assert_eq!(four[3]["task"]["metadata"][&custody]["detail"], "answer");
    assert_eq!(four.iter().map(bare).collect::<Vec<_>>(), none);
}
