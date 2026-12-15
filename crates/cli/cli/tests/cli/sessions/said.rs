// SPDX-License-Identifier: Apache-2.0
//! What an answer says reaches the session that asked, against the client's scripted server: beside
//! the ending a wait prints, by a second read; and after a read of the task, by the next action it
//! names. A task that ended otherwise, or has not ended, gives none and costs no second read.

use serde_json::{Value, json};

use super::acts::scripted::{Scripted, Step};
use super::seen::at;
use super::{Failed, answered};

/// What the server says of `task-1` once bo answered it with `message-2`.
fn answered_task() -> Value {
    json!({ "task": {
        "position": "closed", "ending": "completed", "detail": "answer", "unattended": false,
        "message": "message-1", "joined": ["message-2"], "answer": "message-2",
        "from": "agent/ana", "to": "agent/bo", "opened": "0", "ended": "0", "deadline": "1209600"
    } })
}

/// The answer, as the server shows it to ana.
fn message() -> Value {
    json!({
        "author": "agent/bo", "kind": "answer", "text": "4", "id": "message-2", "act": "b4",
        "principal": "bo", "to": "agent/ana", "about": "task-1", "thread": "task-1", "at": "0"
    })
}

/// The server's answer of `value`.
fn says(value: &Value) -> Step {
    Step::Answer(200, value.to_string())
}

/// What a wait is answered that ended seeing `task`.
fn ended(task: &Value) -> Value {
    json!({ "waited": "ended", "seen": [task] })
}

/// Each request `server` heard, as its route and what its body names.
fn heard(server: &Scripted) -> Result<Vec<(String, Value)>, Failed> {
    (server.rest().iter())
        .map(|heard| {
            let route = (heard.line.split(' ').nth(1)).and_then(|path| path.split('/').nth(4));
            let body: Value = serde_json::from_str(&heard.body)?;
            Ok((route.unwrap_or_default().to_owned(), body))
        })
        .collect()
}

/// A wait on a task that an answer ended prints what the answer says, so that an asker needs one
/// command.
///
/// Scenario: the client's scripted server, which answers a wait on `task-1` as ended by an answer,
/// `message-2`, and a read with that message, whose text is `4`; `ana`'s session at its address;
/// `munus wait task-1`.
///
/// Expected behavior:
/// - the line prints what the wait answered, and beside it `answer`, the message as it was read;
/// - that is what the leaf's schema describes;
/// - the server heard two calls, both as ana's seat: a wait on the task, then a read of
///   `message-2`.
#[test]
fn a_wait_that_an_answer_ended_prints_what_the_answer_says() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        says(&ended(&answered_task())),
        says(&json!({ "message": message() })),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let line = answered(&tree, &["wait", "task-1"])?;

    let printed = json!({ "waited": "ended", "seen": [answered_task()], "answer": message() });
    assert_eq!(line["result"], printed, "{line}");
    let wait = (tree.commands().iter())
        .find(|command| command.leaf().path.as_str() == "wait")
        .ok_or("the leaf `wait`")?;
    let schema = jsonschema::validator_for(&Value::Object(wait.leaf().result.clone()))?;
    assert!(schema.is_valid(&line["result"]), "{line}");
    let unread = json!({ "waited": "ended", "seen": [answered_task()], "answer": "4" });
    assert!(!schema.is_valid(&unread), "{unread}");
    let calls: Vec<(String, Value)> = (heard(&server)?.into_iter())
        .map(|(route, body)| (route, json!([body["as"], body["of"]])))
        .collect();
    let ana = json!({ "seat": "agent/ana" });
    assert_eq!(
        calls,
        [
            (
                "waits?seconds=60".to_owned(),
                json!([ana, { "task": "task-1" }])
            ),
            ("reads".to_owned(), json!([ana, { "message": "message-2" }])),
        ]
    );
    Ok(())
}

/// A wait prints no answer where there is none to read: the ending says why.
///
/// Scenario: `munus wait task-1` in ana's session, each time at a server that answers the wait
/// with `task-1`: completed by bo's attention; completed by his report; canceled, though
/// `message-2` joined it; waiting still; and, of an answer, with `message-2`, then the read of it
/// with nothing, as of a message its reader is not shown.
///
/// Expected behavior:
/// - each line prints what the wait answered and nothing beside it;
/// - the server heard one call of each but the last, and two of the last.
#[test]
fn a_wait_with_no_answer_to_read_prints_the_ending_alone() -> Result<(), Failed> {
    let closed = |ending: &str, detail: Option<&str>| {
        let mut task = json!({ "position": "closed", "ending": ending, "unattended": false, "joined": ["message-2"] });
        if let Some(detail) = detail {
            task["detail"] = json!(detail);
        }
        ended(&json!({ "task": task }))
    };
    let waiting = json!({ "waited": "not_ended", "seen": [{ "task": { "position": "waiting", "unattended": true } }] });
    let waits = [
        (closed("completed", Some("attention")), 1),
        (closed("completed", Some("report")), 1),
        (closed("canceled", None), 1),
        (waiting, 1),
        (ended(&answered_task()), 2),
    ];

    for (waited, calls) in waits {
        let server = Scripted::start(vec![says(&waited), says(&json!({ "nothing": {} }))]);
        let (_place, tree) = at(&server, (&[], &[], false))?;
        let line = answered(&tree, &["wait", "task-1"])?;

        assert_eq!(line["result"], waited, "{line}");
        assert_eq!(heard(&server)?.len(), calls, "{line}");
    }
    Ok(())
}

/// A wait whose second read was lost is refused whole, and the same line run again prints the
/// answer: a task that ended is waited on no longer.
///
/// Scenario: a server that answers the wait on `task-1` as ended by `message-2`, drops the read of
/// it, then answers both; `munus wait task-1` twice in ana's session, whose client makes one
/// attempt of each call.
///
/// Expected behavior:
/// - the first line is refused `unavailable`, and its literal retry is the same line;
/// - the second prints the answer's text.
#[test]
fn a_wait_whose_second_read_was_lost_is_safe_to_run_again() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        says(&ended(&answered_task())),
        Step::Drop,
        says(&ended(&answered_task())),
        says(&json!({ "message": message() })),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let first = answered(&tree, &["wait", "task-1"])?;
    let second = answered(&tree, &["wait", "task-1"])?;

    assert_eq!(first["error"]["reason"], "unavailable", "{first}");
    assert_eq!(second["result"]["answer"]["text"], "4", "{second}");
    Ok(())
}

/// A read of a task that an answer ended names the command that reads the answer, which prints what
/// it says.
///
/// Scenario: a server that answers a read of `task-1` as ended by the answer `message-2`, then a
/// read with that message; `munus read task task-1` in ana's session, then the line it names. Then
/// two reads that lead to none: of `task-1` made `--as owner`, whom the server shows no message; and
/// of `task-1` not ended.
///
/// Expected behavior:
/// - the read prints the task, and names one next action, `munus read message message-2`;
/// - that line prints the message, with its text;
/// - neither of the other two names any.
#[test]
fn a_read_of_an_answered_task_leads_to_what_the_answer_says() -> Result<(), Failed> {
    let waiting = json!({ "task": { "position": "waiting", "unattended": true } });
    let server = Scripted::start(vec![
        says(&answered_task()),
        says(&json!({ "message": message() })),
        says(&answered_task()),
        says(&waiting),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let task = answered(&tree, &["read", "task", "task-1"])?;
    let next: Vec<&str> = (task["next_actions"].as_array().into_iter().flatten())
        .filter_map(|next| next["command"].as_str())
        .collect();
    let words = super::super::census::words_of(next.first().ok_or("a next action")?)
        .ok_or("a line of munus")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let said = answered(&tree, &words)?;
    let owner = answered(&tree, &["read", "task", "task-1", "--as", "owner"])?;
    let open = answered(&tree, &["read", "task", "task-1"])?;

    assert_eq!(task["result"], answered_task(), "{task}");
    assert_eq!(next, ["munus read message message-2"]);
    assert_eq!(said["result"], json!({ "message": message() }), "{said}");
    assert_eq!(owner["next_actions"], json!([]), "{owner}");
    assert_eq!(open["next_actions"], json!([]), "{open}");
    Ok(())
}
