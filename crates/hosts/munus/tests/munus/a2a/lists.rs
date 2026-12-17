// SPDX-License-Identifier: Apache-2.0
//! A caller's tasks at an agent listed over A2A through the built program: only its own, paged to
//! the end, each as `GetTask` gives it; on the embedded store here, and on Postgres beside its other
//! journeys there.

use std::io::Write as _;
use std::net::TcpStream;

use serde_json::{Value, json};

use super::sends::{at, posted};
use super::streams::{bo_s, made, message, rpc};
use super::{BO, GUESTS, answer};
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// What `who` is answered, its status and its body, for `GET path` on A2A's port of `running`.
fn got(running: &Running, who: &str, path: &str) -> (u16, Value) {
    let (address, token) = at(running);
    let call = format!(
        "GET {path} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\na2a-version: 1.0\r\n\r\n"
    );
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    answer(&mut stream)
}

/// Readies `running` for the journey: the owner declares `agent` and `a2a`, and bo registers.
pub fn peopled(running: &Running) {
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
}

/// Ana sends bo five messages and cy one, over JSON-RPC; bo takes ana's second and asks her about
/// it, and answers her third and fourth. Then ana lists her tasks at bo two to a page, to the end,
/// with their artifacts, and cy his. Returns ana's pages, each task with what `GetTask` gives of
/// it, and cy's list.
pub fn listed_through(running: &Running) -> (Vec<Value>, Vec<(Value, Value)>, Value) {
    let edge = at(running);
    let mut tasks = Vec::new();
    for (who, n) in [
        ("ana", 1),
        ("ana", 2),
        ("ana", 3),
        ("ana", 4),
        ("ana", 5),
        ("cy", 6),
    ] {
        let sent = rpc(
            "SendMessage",
            &message(&format!("m{n}"), &format!("what is {n}+1?"), None),
        );
        let (_, answer) = posted(&edge, who, (BO, &sent));
        tasks.push(answer["result"]["task"]["id"].as_str().unwrap().to_owned());
    }
    let question = json!({ "id": "ask", "act": "send", "as": { "seat": "agent/bo" },
        "declared": ["a2a/ana", ["about", ["task", tasks[1]]], ["reply_by", "4102444800"]],
        "content": "in which base?" });
    let steps = [
        bo_s("take-2", "take", &tasks[1], &[], None),
        question,
        bo_s("take-3", "take", &tasks[2], &[], None),
        bo_s("answer-3", "answer", &tasks[2], &[], Some("4")),
        bo_s("take-4", "take", &tasks[3], &[], None),
        bo_s("answer-4", "answer", &tasks[3], &[], Some("5")),
    ];
    for step in &steps {
        assert!(made(running, "bo", step), "{step}");
    }

    let mut pages = Vec::new();
    let mut token = String::new();
    loop {
        let path = format!("{BO}/tasks?pageSize=2&includeArtifacts=true&pageToken={token}");
        let (status, page) = got(running, "ana", &path);
        assert_eq!(status, 200, "{page}");
        token = page["nextPageToken"].as_str().unwrap().to_owned();
        pages.push(page);
        if token.is_empty() {
            break;
        }
    }
    let each = (pages.iter())
        .flat_map(|page| page["tasks"].as_array().unwrap().clone())
        .map(|task| {
            let id = task["id"].as_str().unwrap();
            let (_, read) = got(running, "ana", &format!("{BO}/tasks/{id}"));
            (task, read)
        })
        .collect();
    let (_, cys) = got(running, "cy", &format!("{BO}/tasks"));
    (pages, each, cys)
}

/// Checks what [`listed_through`] gave: three pages, two, two and one, the last with an empty token,
/// each counting five; the five tasks once each, newest status first, each as `GetTask` gives it,
/// but for an artifact it lacks, given as none; and cy's one task alone.
pub fn as_get_task_gives(pages: &[Value], each: &[(Value, Value)], cys: &Value) {
    let sizes: Vec<usize> = (pages.iter())
        .map(|page| page["tasks"].as_array().unwrap().len())
        .collect();
    assert_eq!(sizes, [2, 2, 1]);
    for page in pages {
        assert_eq!(page["totalSize"], 5, "{page}");
    }
    let mut ids: Vec<&str> = each
        .iter()
        .map(|(task, _)| task["id"].as_str().unwrap())
        .collect();
    let times: Vec<&str> = (each.iter())
        .map(|(task, _)| task["status"]["timestamp"].as_str().unwrap())
        .collect();
    assert!(times.windows(2).all(|pair| pair[0] >= pair[1]), "{times:?}");
    for (task, read) in each {
        let mut read = read.clone();
        if read.get("artifacts").is_none() {
            read["artifacts"] = json!([]);
        }
        assert_eq!(task, &read);
    }
    let mut states: Vec<&str> = (each.iter())
        .map(|(task, _)| task["status"]["state"].as_str().unwrap())
        .collect();
    states.sort_unstable();
    assert_eq!(
        states,
        [
            "TASK_STATE_COMPLETED",
            "TASK_STATE_COMPLETED",
            "TASK_STATE_INPUT_REQUIRED",
            "TASK_STATE_SUBMITTED",
            "TASK_STATE_SUBMITTED"
        ]
    );
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 5);
    assert_eq!(cys["totalSize"], 1, "{cys}");
}

/// A caller lists its own tasks at an agent through the built program, page by page to the end,
/// each as `GetTask` gives it.
///
/// Scenario: `munus serve` in development on the embedded store; ana sends bo five messages and cy
/// one; bo asks ana about her second and answers her third and fourth; ana lists hers two to a page
/// with their artifacts; cy lists his ([`listed_through`]).
///
/// Expected behavior:
/// - as [`as_get_task_gives`] says.
#[test]
fn a_caller_lists_its_tasks_through_the_program() {
    let running = Running::start(&["--port", "0"]);
    peopled(&running);

    let (pages, each, cys) = listed_through(&running);

    as_get_task_gives(&pages, &each, &cys);
    assert_eq!((pages.len(), each.len()), (3, 5));
}
