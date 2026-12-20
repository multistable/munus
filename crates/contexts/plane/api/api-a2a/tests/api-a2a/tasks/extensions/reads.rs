// SPDX-License-Identifier: Apache-2.0
//! What custody tells of a task read and streamed: where it stands and how it ended, never more
//! than the read shows.

use serde_json::{Value, json};

use super::{all, bare, uri};
use crate::edge::{BO, Edge, development};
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

/// A stream tells custody on each status it streams, and is the stream with none named but for it
/// and its head's echo.
///
/// Scenario: `task-1`, waiting, subscribed to over HTTP+JSON, then answered `4` by bo's `m2`:
/// once naming every extension, once naming none.
///
/// Expected behavior:
/// - the head echoes custody alone, which a subscription carries;
/// - the first task carries custody `waiting`; the artifact none of ours; the terminal status
///   custody `closed`, `completed` with the detail `answer`, and no deadline; the last task
///   custody;
/// - every event, our keys taken out, is the event of the stream with none named.
#[test]
fn a_stream_carries_custody_on_each_status() {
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

    let (head, named) = stream(Some(&all()));
    let (plain_head, none) = stream(None);

    let used = uri("custody");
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
    assert_eq!(
        named[0]["task"]["metadata"][&custody]["position"],
        "waiting"
    );
    assert_eq!(bare(&named[1]), named[1]);
    assert_eq!(
        named[2]["statusUpdate"]["metadata"][&custody],
        json!({ "position": "closed", "ending": "completed", "detail": "answer" })
    );
    assert_eq!(named[3]["task"]["metadata"][&custody]["detail"], "answer");
    assert_eq!(named.iter().map(bare).collect::<Vec<_>>(), none);
}
