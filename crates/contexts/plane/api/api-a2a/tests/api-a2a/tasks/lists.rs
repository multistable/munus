// SPDX-License-Identifier: Apache-2.0
//! A caller's tasks at an agent, listed (A2A 1.0, §3.1.4): only its own, newest status first then by
//! id, filtered, counted, paged by a token bound to it, each written as `GetTask` writes it.

mod tokens;

use serde_json::{Value, json};

use crate::edge::{Answer, BO, Edge, development};
use crate::scripted::Scripted;

/// The guest's seat, which every call makes unless it names another principal.
pub const GUEST: &str = "a2a/guest";

/// A task of `seat`'s at bo: its id, where it stands, the second its status came to that, and the
/// conversation its sender named, where it named one.
pub type Made<'a> = (&'a str, &'a str, u64, Option<&'a str>);

/// The same machine, showing `seat` each of `tasks`, sent to bo, with its opening message, the
/// question it waits on and its answer, as it has them.
pub fn with(machine: Scripted, seat: &str, tasks: &[Made<'_>]) -> Scripted {
    tasks
        .iter()
        .fold(machine, |machine, &(id, position, at, context)| {
            let opening = format!("m-{id}");
            let mut task = json!({
                "position": position, "unattended": false, "message": opening, "from": seat,
                "to": "agent/bo", "opened_at": "10", "deadline": "86500"
            });
            let mut said = vec![(opening.clone(), seat.to_owned(), 10, "hello")];
            match position {
                "waiting" => task["opened_at"] = json!(at.to_string()),
                "working" => task["taken_on_at"] = json!(at.to_string()),
                "input_required" => {
                    task["joined_messages"] = json!([format!("q-{id}")]);
                    said.push((format!("q-{id}"), "agent/bo".to_owned(), at, "which?"));
                }
                _ => {
                    task["position"] = json!("closed");
                    task["ending"] = json!("completed");
                    task["detail"] = json!("answer");
                    task["ended_at"] = json!(at.to_string());
                    task["joined_messages"] = json!([format!("a-{id}")]);
                    task["answer"] = json!(format!("a-{id}"));
                    said.push((format!("a-{id}"), "agent/bo".to_owned(), at, "done"));
                }
            }
            let machine = machine.showing(
                seat,
                &json!({ "task": id }).to_string(),
                &json!({ "task": task }).to_string(),
            );
            said.into_iter().fold(machine, |machine, (message, author, at, text)| {
            let mut seen = json!({
                "author": author, "text": text, "id": message, "act": format!("act-{message}"),
                "principal": "someone", "thread": opening, "at": at.to_string()
            });
            if let (Some(context), true) = (context, message == opening) {
                seen["context"] = json!(context);
            }
            machine.showing(
                seat,
                &json!({ "message": message }).to_string(),
                &json!({ "message": seen }).to_string(),
            )
        })
        })
}

/// Lists the tasks at bo over HTTP+JSON with `query`, as the principal `who`.
pub fn listed(edge: &Edge, who: &str, query: &str) -> Answer {
    let call = edge.call("GET", &format!("{BO}/tasks{query}"));
    call.with("munus-principal", who).send()
}

/// The answer of a list at bo over HTTP+JSON with `query`, as the guest, which is answered.
pub fn list(edge: &Edge, query: &str) -> Value {
    let answer = listed(edge, "guest", query);
    assert_eq!(answer.status(), 200, "{answer:?}");
    answer.json()
}

/// The ids of the tasks `answer` lists, in its order.
pub fn ids(answer: &Value) -> Vec<String> {
    (answer["tasks"].as_array().unwrap().iter())
        .map(|task| task["id"].as_str().unwrap().to_owned())
        .collect()
}

/// A list is ordered by the time `GetTask` gives each task's status, newest first, then by its id,
/// descending, by bytes; never by when it was opened.
///
/// Scenario: the guest's tasks at bo: `task-1` waiting since 100; `task-9` at work since 130;
/// `task-10`, opened first, at 10, and answered at 130; `task-2` asked a question at 120.
///
/// Expected behavior:
/// - `task-9`, `task-10`, `task-2`, `task-1`, each with the time of its status;
///   `totalSize` 4, `pageSize` 50 and an empty `nextPageToken`.
#[test]
fn a_list_is_newest_status_first_then_by_id() {
    let tasks = [
        ("task-1", "waiting", 100, None),
        ("task-9", "working", 130, None),
        ("task-10", "completed", 130, None),
        ("task-2", "input_required", 120, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());

    let answer = list(&edge, "");

    assert_eq!(ids(&answer), ["task-9", "task-10", "task-2", "task-1"]);
    let times: Vec<&Value> = (answer["tasks"].as_array().unwrap().iter())
        .map(|task| &task["status"]["timestamp"])
        .collect();
    let due = ["00:02:10", "00:02:10", "00:02:00", "00:01:40"]
        .map(|time| json!(format!("1970-01-01T{time}Z")));
    assert_eq!(times, due.iter().collect::<Vec<_>>());
    assert_eq!(
        (
            &answer["totalSize"],
            &answer["pageSize"],
            &answer["nextPageToken"]
        ),
        (&json!(4), &json!(50), &json!(""))
    );
}

/// Two tasks in one second at a page's edge are each listed once, on one page or the next.
///
/// Scenario: four tasks whose statuses came at 140, 130, 130 and 120, listed two to a page, the
/// second page from the first's token.
///
/// Expected behavior:
/// - the pages are `task-4`, `task-3`, then `task-2`, `task-1`: nothing twice and
///   nothing missing; the second page's token is empty.
#[test]
fn two_tasks_in_one_second_at_a_page_s_edge_are_each_listed_once() {
    let tasks = [
        ("task-4", "waiting", 140, None),
        ("task-3", "waiting", 130, None),
        ("task-2", "waiting", 130, None),
        ("task-1", "waiting", 120, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());

    let first = list(&edge, "?pageSize=2");
    let token = first["nextPageToken"].as_str().unwrap();
    let second = list(&edge, &format!("?pageSize=2&pageToken={token}"));

    assert_eq!(ids(&first), ["task-4", "task-3"]);
    assert_eq!(ids(&second), ["task-2", "task-1"]);
    assert_eq!(second["nextPageToken"], "");
    assert_eq!(
        (&first["totalSize"], &second["totalSize"]),
        (&json!(4), &json!(4))
    );
}

/// A task that changes between two pages of one pass is listed at most once, and every task that
/// does not change exactly once.
///
/// Scenario: tasks at 140, 130, 120 and 110; the first page of two is read; then the one listed at
/// 140 and the one not yet listed at 110 each change at 150, and the second page is read from the
/// first's token.
///
/// Expected behavior:
/// - the first page is `task-4`, `task-3`; the second `task-2` alone: neither task
///   that changed, and the unchanged ones each once over the pass.
#[test]
fn a_task_that_moves_between_pages_is_listed_at_most_once() {
    let before = [
        ("task-4", "waiting", 140, None),
        ("task-3", "waiting", 130, None),
        ("task-2", "waiting", 120, None),
        ("task-1", "waiting", 110, None),
    ];
    let mut after = before;
    after[0].2 = 150;
    after[3].2 = 150;
    let first_edge = Edge::start(with(Scripted::default(), GUEST, &before), development());
    let later_edge = Edge::start(with(Scripted::default(), GUEST, &after), development());

    let first = list(&first_edge, "?pageSize=2");
    let token = first["nextPageToken"].as_str().unwrap();
    let second = list(&later_edge, &format!("?pageSize=2&pageToken={token}"));

    assert_eq!(ids(&first), ["task-4", "task-3"]);
    assert_eq!(ids(&second), ["task-2"]);
    assert_eq!(second["nextPageToken"], "");
}

/// Each filter keeps the tasks it names, alone and with the others, and `totalSize` counts them.
///
/// Scenario: five tasks: two in the conversation `trip` (one done at 130, one at work since 120);
/// one done at 110 in `home`; one asked at 140 and one waiting since 100, in their own threads. The
/// guest lists by `trip`; by the state completed; by the time 2 minutes past, at its second; by
/// `trip`, completed and that time together.
///
/// Expected behavior:
/// - `task-1`, `task-2`; `task-1`, `task-3`; `task-4`, `task-1`, `task-2`; and
///   `task-1`; each `totalSize` the count of its list.
#[test]
fn each_filter_alone_and_together() {
    let tasks = [
        ("task-1", "completed", 130, Some("trip")),
        ("task-2", "working", 120, Some("trip")),
        ("task-3", "completed", 110, Some("home")),
        ("task-4", "input_required", 140, None),
        ("task-5", "waiting", 100, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());
    let time = "statusTimestampAfter=1970-01-01T00:02:00Z";
    let completed = "status=TASK_STATE_COMPLETED";

    let lists = [
        "?contextId=trip".to_owned(),
        format!("?{completed}"),
        format!("?{time}"),
        format!("?contextId=trip&{completed}&{time}"),
    ]
    .map(|query| list(&edge, &query));

    let due: [&[&str]; 4] = [
        &["task-1", "task-2"],
        &["task-1", "task-3"],
        &["task-4", "task-1", "task-2"],
        &["task-1"],
    ];
    for (answer, due) in lists.iter().zip(due) {
        assert_eq!(ids(answer), due);
        assert_eq!(answer["totalSize"], json!(due.len()));
    }
}

/// A conversation nobody used, and one only another caller used, list nothing, and alike.
///
/// Scenario: the guest has a task in `trip`, ana one in `secret`. The guest lists by `nowhere`, and
/// by `secret`.
///
/// Expected behavior:
/// - both answer 200 with the same bytes, no task, an empty token, the page size 50
///   and `totalSize` 0.
#[test]
fn a_context_nobody_used_lists_nothing() {
    let machine = with(
        Scripted::default(),
        GUEST,
        &[("task-1", "waiting", 100, Some("trip"))],
    );
    let machine = with(
        machine,
        "a2a/ana",
        &[("task-2", "waiting", 100, Some("secret"))],
    );
    let edge = Edge::start(machine, development());

    let nowhere = listed(&edge, "guest", "?contextId=nowhere");
    let secret = listed(&edge, "guest", "?contextId=secret");

    assert_eq!(nowhere, secret);
    assert_eq!(
        nowhere.json(),
        json!({"tasks": [], "nextPageToken": "", "pageSize": 50, "totalSize": 0})
    );
}

/// Each caller lists and counts its own tasks at an agent, and never another's (CORE-LIST-001).
///
/// Scenario: the guest has two tasks at bo, ana three; each lists.
///
/// Expected behavior:
/// - the guest's two, counted 2; ana's three, counted 3.
#[test]
fn another_caller_s_tasks_are_never_listed_nor_counted() {
    let machine = with(
        Scripted::default(),
        GUEST,
        &[
            ("task-1", "waiting", 100, None),
            ("task-2", "waiting", 110, None),
        ],
    );
    let anas = [
        ("task-3", "waiting", 120, None),
        ("task-4", "waiting", 130, None),
        ("task-5", "waiting", 140, None),
    ];
    let edge = Edge::start(with(machine, "a2a/ana", &anas), development());

    let guest = list(&edge, "");
    let ana = listed(&edge, "ana", "").json();

    assert_eq!(
        (ids(&guest), &guest["totalSize"]),
        (vec!["task-2".to_owned(), "task-1".to_owned()], &json!(2))
    );
    assert_eq!(ids(&ana), ["task-5", "task-4", "task-3"]);
    assert_eq!(ana["totalSize"], 3);
}

/// A task its caller sent but is not shown is neither listed nor counted.
///
/// Scenario: the machine shows the guest `task-1`; `task-2`, sent by the guest's seat, it shows only
/// to ana, as after the seat was the guest's no longer.
///
/// Expected behavior:
/// - the guest lists `task-1` alone, counted 1.
#[test]
fn a_task_the_caller_is_not_shown_is_neither_listed_nor_counted() {
    let machine = with(
        Scripted::default(),
        GUEST,
        &[("task-1", "waiting", 100, None)],
    );
    let task = json!({"task": {"position": "waiting", "unattended": false, "message": "m-task-2",
        "from": GUEST, "to": "agent/bo", "opened_at": "120"}});
    let machine = machine.showing("a2a/ana", r#"{"task":"task-2"}"#, &task.to_string());
    let edge = Edge::start(machine, development());

    let answer = list(&edge, "");

    assert_eq!(
        (ids(&answer), &answer["totalSize"]),
        (vec!["task-1".to_owned()], &json!(1))
    );
}

/// The last page, and a list of nothing, carry an empty `nextPageToken` (CORE-LIST-004).
///
/// Scenario: three tasks listed a hundred to a page; and a list of a state none is in.
///
/// Expected behavior:
/// - both answers hold `nextPageToken`, empty; the first holds the three.
#[test]
fn the_last_page_and_an_empty_list_carry_an_empty_token() {
    let tasks = [
        ("task-1", "waiting", 100, None),
        ("task-2", "waiting", 110, None),
        ("task-3", "waiting", 120, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());

    let whole = list(&edge, "?pageSize=100");
    let none = list(&edge, "?status=TASK_STATE_CANCELED");

    assert_eq!(
        (ids(&whole).len(), &whole["nextPageToken"]),
        (3, &json!(""))
    );
    assert_eq!((ids(&none).len(), &none["nextPageToken"]), (0, &json!("")));
}

/// A task carries its artifacts only where the call asks for them (CORE-LIST-005).
///
/// Scenario: an answered task and a waiting one, listed with `includeArtifacts` unset, false and
/// true.
///
/// Expected behavior:
/// - no task has the field unset or false; asked, the answered one has its answer,
///   and the waiting one an empty list.
#[test]
fn artifacts_only_when_asked() {
    let tasks = [
        ("task-1", "completed", 120, None),
        ("task-2", "waiting", 100, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());

    let artifacts = ["", "?includeArtifacts=false", "?includeArtifacts=true"].map(|query| {
        let answer = list(&edge, query);
        (answer["tasks"].as_array().unwrap().iter())
            .map(|task| task.get("artifacts").cloned())
            .collect::<Vec<_>>()
    });

    assert_eq!(artifacts[0], [None, None]);
    assert_eq!(artifacts[1], [None, None]);
    let asked = &artifacts[2];
    assert_eq!(asked[0].as_ref().unwrap()[0]["artifactId"], "a-task-1");
    assert_eq!(asked[1], Some(json!([])));
}

/// Each field that does not read is refused, naming it.
///
/// Scenario: a page size of 0, 101 and `x`; a history length of -1; the state `TASK_STATE_RUNNING`;
/// a time that is no time; a context of 257 characters; `includeArtifacts` of `yes`.
///
/// Expected behavior:
/// - each is answered 400, `INVALID_ARGUMENT`, naming its field.
#[test]
fn a_bad_field_is_refused_naming_it() {
    let edge = Edge::start(with(Scripted::default(), GUEST, &[]), development());
    let long = "c".repeat(257);
    let bad = [
        ("pageSize=0", "pageSize"),
        ("pageSize=101", "pageSize"),
        ("pageSize=x", "pageSize"),
        ("historyLength=-1", "historyLength"),
        ("status=TASK_STATE_RUNNING", "status"),
        ("statusTimestampAfter=yesterday", "statusTimestampAfter"),
        (&format!("contextId={long}"), "contextId"),
        ("includeArtifacts=yes", "includeArtifacts"),
    ];

    for (query, field) in bad {
        let answer = listed(&edge, "guest", &format!("?{query}"));
        let error = answer.json();
        assert_eq!(answer.status(), 400, "{query}");
        assert_eq!(
            error["error"]["details"][0]["fieldViolations"][0]["field"], field,
            "{query}"
        );
    }
}

/// Both bindings list alike.
///
/// Scenario: the same lists over JSON-RPC and HTTP+JSON: every task, then the submitted ones, a
/// page of one.
///
/// Expected behavior:
/// - each JSON-RPC `result` equals the HTTP+JSON answer.
#[test]
fn both_bindings_give_one_list() {
    let tasks = [
        ("task-1", "completed", 120, None),
        ("task-2", "waiting", 100, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());

    let calls = [
        ("", json!({})),
        (
            "?status=TASK_STATE_SUBMITTED&pageSize=1",
            json!({"status": "TASK_STATE_SUBMITTED", "pageSize": 1}),
        ),
    ];
    for (query, params) in &calls {
        let rest = list(&edge, query);
        let rpc = edge.rpc(BO, "ListTasks", params).send().json();
        assert_eq!(rpc["result"], rest, "{query}");
    }
}

/// A task listed is written as `GetTask` writes it, but for its artifacts, given only when asked.
///
/// Scenario: tasks at every kind of standing: waiting, at work, asked a question and answered, each
/// listed with its artifacts and its history of 1, and each read by `GetTask` with the same history.
///
/// Expected behavior:
/// - each listed task equals the task `GetTask` answers.
#[test]
fn a_listed_task_is_written_as_get_task_writes_it() {
    let tasks = [
        ("task-1", "waiting", 100, Some("trip")),
        ("task-2", "working", 110, None),
        ("task-3", "input_required", 120, None),
        ("task-4", "completed", 130, None),
    ];
    let edge = Edge::start(with(Scripted::default(), GUEST, &tasks), development());

    let answer = list(&edge, "?includeArtifacts=true&historyLength=1");

    for task in answer["tasks"].as_array().unwrap() {
        let id = task["id"].as_str().unwrap();
        let read = edge
            .call("GET", &format!("{BO}/tasks/{id}?historyLength=1"))
            .send()
            .json();
        let mut read = read;
        if read.get("artifacts").is_none() {
            read["artifacts"] = json!([]);
        }
        assert_eq!(task, &read, "{id}");
    }
}

/// A list reads the caller's tasks once, then its page in one more call, whatever it filters by.
///
/// Scenario: three tasks in `trip` and two in no conversation; the guest lists by `trip`.
///
/// Expected behavior:
/// - the machine is asked twice: the tasks the guest sent to bo, with the names of
///   their conversations, then the page's three tasks with their messages.
#[test]
fn a_context_filter_reads_the_candidates_openings_in_one_batch() {
    let tasks = [
        ("task-1", "waiting", 100, Some("trip")),
        ("task-2", "waiting", 110, Some("trip")),
        ("task-3", "waiting", 120, Some("trip")),
        ("task-4", "waiting", 130, None),
        ("task-5", "waiting", 140, None),
    ];
    let machine = std::sync::Arc::new(with(Scripted::default(), GUEST, &tasks));
    let identity =
        std::sync::Arc::new(machine::Development::new(crate::edge::TOKEN).unstated("guest"));
    let edge = Edge::over(std::sync::Arc::clone(&machine), development(), identity);

    let answer = list(&edge, "?contextId=trip");

    assert_eq!(ids(&answer), ["task-3", "task-2", "task-1"]);
    let asked: Vec<String> = machine.asked().into_iter().map(|(_, what)| what).collect();
    assert_eq!(
        asked,
        [
            r#"{"as":{"seat":"a2a/guest"},"of":{"seat":"agent/bo"}} named true"#,
            r#"page ["task-3","task-2","task-1"]"#,
        ]
    );
}
