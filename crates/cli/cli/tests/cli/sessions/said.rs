// SPDX-License-Identifier: Apache-2.0
//! What an answer says reaches the session that asked, against the client's scripted server: beside
//! the ending a wait prints, by a second read; and after a read of the task, by the next action it
//! names. A task that ended otherwise, has not ended, or asks, gives none and costs no second read;
//! and an answer that cannot be read for good costs the waiter the answer, never the ending.
//! And the pages that a read and a wait print of a long list (`said/paged.rs`), and what came back to
//! the session's seat, its news, with the cursor that reports it (`said/news.rs`).

mod news;
mod paged;

use serde_json::{Value, json};

use super::acts::scripted::{Scripted, Step};
use super::seen::at;
use super::{Failed, answered};

/// What the server says of `task-1` once bo answered it with `message-2`.
fn answered_task() -> Value {
    json!({ "task": {
        "position": "closed", "ending": "completed", "detail": "answer", "unattended": false,
        "message": "message-1", "joined_messages": ["message-2"], "answer": "message-2",
        "from": "agent/ana", "to": "agent/bo", "opened_at": "0", "ended_at": "0", "deadline": "1209600"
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
///   `message-2`;
/// - the time the leaf declares holds the longest wait, 300 seconds, and the time of a read.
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
    let leaf = |path: &str| {
        (tree.commands().iter())
            .map(munus_cli::Command::leaf)
            .find(|leaf| leaf.path.as_str() == path)
            .ok_or("a leaf that reads")
    };
    let (wait, read) = (leaf("wait")?, leaf("read")?);
    let limit = |leaf: &wire::Leaf| leaf.timeout_seconds.map(std::num::NonZeroU32::get);
    let (declared, read) = (
        limit(wait).ok_or("`wait` has a time limit")?,
        limit(read).ok_or("`read` has a time limit")?,
    );
    assert!(declared >= 300 + read, "{declared}");
    let schema = jsonschema::validator_for(&json!(wait.result))?;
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

/// A wait on an id that names no task waits on the message of that id, and one that names neither
/// is refused with what to wait on instead, never answered as a wait on nothing.
///
/// Scenario: the client's scripted server, which answers a wait on a task of the id as nothing,
/// then one on the message of that id as ended by the answer `message-2`, then reads it; `munus
/// wait message-1`. Then a server that answers both waits as nothing; `munus wait` with a send's
/// own id, `0123456789abcdef0123456789abcdef`.
///
/// Expected behavior:
/// - the first echoes the id it was given as `id`, since it names a task or a message alike, and
///   prints the ending, led by its counts, one task closed and completed, and the answer, having
///   asked the server to wait on the task `message-1`, then on the message
///   `message-1`, then read `message-2`;
/// - the second is refused `nothing_to_wait_on`, of the code `not_found`, its `id` the one given,
///   its fix naming the receipt's `opened`, its task, or its message where the send stated a list,
///   after a wait on each kind.
#[test]
fn a_wait_takes_a_message_and_refuses_an_id_that_names_nothing() -> Result<(), Failed> {
    let nothing = json!({ "waited": "nothing", "seen": [] });
    let server = Scripted::start(vec![
        says(&nothing),
        says(&ended(&answered_task())),
        says(&json!({ "message": message() })),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;
    let line = answered(&tree, &["wait", "message-1"])?;

    let counts = json!({ "tasks": 1, "position": { "closed": 1 }, "ending": { "completed": 1 } });
    let printed = json!({
        "waited": "ended", "counts": counts, "seen": [answered_task()], "answer": message()
    });
    assert_eq!(line["args"], json!({ "id": "message-1" }), "{line}");
    assert_eq!(line["result"], printed, "{line}");
    let asked: Vec<Value> = (heard(&server)?.into_iter())
        .map(|(_, body)| body["of"].clone())
        .collect();
    assert_eq!(
        asked,
        [
            json!({ "task": "message-1" }),
            json!({ "message": "message-1" }),
            json!({ "message": "message-2" })
        ]
    );

    let id = "0123456789abcdef0123456789abcdef";
    let server = Scripted::start(vec![says(&nothing), says(&nothing)]);
    let (_place, tree) = at(&server, (&[], &[], false))?;
    let refused = answered(&tree, &["wait", id])?;

    assert_eq!(
        refused["error"]["reason"], "nothing_to_wait_on",
        "{refused}"
    );
    assert_eq!(refused["error"]["code"], "not_found", "{refused}");
    assert_eq!(refused["error"]["details"]["id"], id, "{refused}");
    let fix = refused["fix"].as_str().unwrap_or_default();
    assert!(
        fix.contains("names in `opened`") && fix.contains("its message where it stated a list"),
        "{fix}"
    );
    assert_eq!(heard(&server)?.len(), 2, "{refused}");
    Ok(())
}

/// A failure of the first wait is the line's own, never taken for an id that names nothing, and
/// no wait on a message follows it.
///
/// Scenario: a scripted server that answers every wait `busy`, 503, as a problem; then one that
/// answers 401, a token not let in; each with `munus wait task-1`.
///
/// Expected behavior:
/// - the first is refused `busy`, the second `unauthenticated`; neither `nothing_to_wait_on`;
/// - each server heard waits on the task `task-1` alone, never on a message.
#[test]
fn a_failure_of_the_first_wait_stays_itself() -> Result<(), Failed> {
    let busy = wire::Problem::new(wire::Refusal::busy(), 503, None)?;
    let busy = serde_json::to_string(&busy)?;
    let cases = [
        (Step::Answer(503, busy), "busy"),
        (Step::Answer(401, String::new()), "unauthenticated"),
    ];
    for (step, reason) in cases {
        let steps = (0..4).map(|_| step.clone()).collect();
        let server = Scripted::start(steps);
        let (_place, tree) = at(&server, (&[], &[], false))?;

        let refused = answered(&tree, &["wait", "task-1"])?;

        assert_eq!(refused["error"]["reason"], reason, "{refused}");
        let asked: Vec<Value> = (heard(&server)?.into_iter())
            .map(|(_, body)| body["of"].clone())
            .collect();
        assert!(!asked.is_empty(), "{refused}");
        assert!(
            asked.iter().all(|of| *of == json!({ "task": "task-1" })),
            "{asked:?}"
        );
    }
    Ok(())
}

/// A message that opened no task, such as an answer, is refused as an id that names nothing, with
/// the same bytes as a message the session is not shown.
///
/// Scenario: a scripted server that answers a wait on the task `message-2` as nothing and one on
/// the message `message-2` as ended, seeing nothing, as an answer that opened no task is; then a
/// server that answers both waits as nothing, as for a message the session is not shown; each with
/// `munus wait message-2`.
///
/// Expected behavior:
/// - each is refused `nothing_to_wait_on`, its `id` `message-2`, after two waits;
/// - the two lines are the same, so the session learns nothing of what it may not see.
#[test]
fn a_message_that_opened_no_task_is_refused_as_one_not_shown() -> Result<(), Failed> {
    let nothing = json!({ "waited": "nothing", "seen": [] });
    let mut printed = Vec::new();
    for second in [json!({ "waited": "ended", "seen": [] }), nothing.clone()] {
        let server = Scripted::start(vec![says(&nothing), says(&second)]);
        let (_place, tree) = at(&server, (&[], &[], false))?;
        let refused = answered(&tree, &["wait", "message-2"])?;

        assert_eq!(
            refused["error"]["reason"], "nothing_to_wait_on",
            "{refused}"
        );
        assert_eq!(refused["error"]["details"]["id"], "message-2", "{refused}");
        assert_eq!(heard(&server)?.len(), 2, "{refused}");
        printed.push(refused);
    }
    assert_eq!(printed.first(), printed.last());
    Ok(())
}

/// A message that opened several tasks prints each one's ending as `seen` has it, and no answer,
/// since one answer printed for several would mislead; with one task, its answer.
///
/// Scenario: a scripted server that answers a wait on the task `message-1` as nothing, and one on
/// the message as ended, seeing two tasks, each ended by an answer, as a send to two seats that
/// another client made is seen; `munus wait message-1`.
///
/// Expected behavior:
/// - the line prints the two tasks as the server saw them, led by their counts, both closed and
///   completed, and no `answer`;
/// - the server heard two waits and no read of a message.
#[test]
fn a_message_that_opened_several_tasks_prints_each_ending_and_no_answer() -> Result<(), Failed> {
    let mut other = answered_task();
    other["task"]["to"] = json!("agent/cy");
    other["task"]["answer"] = json!("message-3");
    other["task"]["joined_messages"] = json!(["message-3"]);
    let both = json!({ "waited": "ended", "seen": [answered_task(), other] });
    let server = Scripted::start(vec![
        says(&json!({ "waited": "nothing", "seen": [] })),
        says(&both),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let line = answered(&tree, &["wait", "message-1"])?;

    let counts = json!({ "tasks": 2, "position": { "closed": 2 }, "ending": { "completed": 2 } });
    let printed = json!({ "waited": "ended", "counts": counts, "seen": both["seen"] });
    assert_eq!(line["result"], printed, "{line}");
    assert_eq!(heard(&server)?.len(), 2, "{line}");
    Ok(())
}

/// A wait on a message leads with the counts of what it lists, so that its reader need not count
/// the rows: how many tasks, how many at each position, and of those closed how many by each
/// ending; they are counted from the rows the line prints, and its readable form gives them first.
///
/// Scenario: the client's scripted server, which answers a wait on a task of the id as nothing, then
/// the wait on `message-1` as four tasks by their ids: two completed by an answer, one refused, one
/// waiting; `ana`'s session at its address; `munus wait message-1`, then the same with `--human`.
///
/// Expected behavior:
/// - the line prints `waited`, then `counts`, then `seen` as the server answered it: 4 tasks, 3
///   closed and 1 waiting, 2 completed and 1 refused, each count the number of rows that say so;
/// - its readable form gives `counts:` before `seen:`;
/// - that is what the leaf's schema describes.
#[test]
fn a_wait_on_a_message_leads_with_the_counts_of_what_it_lists() -> Result<(), Failed> {
    let task = |id: &str, position: &str, ending: Option<&str>| {
        let mut task =
            json!({ "id": id, "position": position, "unattended": false, "to": "agent/bo" });
        if let Some(ending) = ending {
            task["ending"] = json!(ending);
        }
        json!({ "task": task })
    };
    let seen = json!([
        task("task-1", "closed", Some("completed")),
        task("task-2", "closed", Some("refused")),
        task("task-3", "waiting", None),
        task("task-4", "closed", Some("completed")),
    ]);
    let waited = json!({ "waited": "not_ended", "seen": seen });
    let nothing = says(&json!({ "waited": "nothing", "seen": [] }));
    let server = Scripted::start(vec![nothing.clone(), says(&waited), nothing, says(&waited)]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let line = answered(&tree, &["wait", "message-1"])?;
    let words = ["wait", "message-1", "--human"].map(str::to_owned);
    let settings = munus_cli::Settings::default();
    let human = munus_cli::answer(&tree, &words, &settings, &munus_cli::SystemClock)?;
    let mut out = Vec::new();
    let off = munus_cli::Colour::Off;
    munus_cli::print(
        &human,
        &mut munus_cli::Streams::new((&mut out, off), (&mut Vec::new(), off)),
    )?;
    let human = String::from_utf8(out)?;

    let result = &line["result"];
    let keys: Vec<&String> = result
        .as_object()
        .into_iter()
        .flat_map(|result| result.keys())
        .collect();
    assert_eq!(keys, ["waited", "counts", "seen"], "{line}");
    let counts = json!({ "tasks": 4, "position": { "closed": 3, "waiting": 1 }, "ending": { "completed": 2, "refused": 1 } });
    assert_eq!(result["counts"], counts, "{line}");
    assert_eq!(result["seen"], seen, "{line}");
    let rows = |key: &str, word: &str| {
        (seen.as_array().into_iter().flatten())
            .filter(|one| one["task"][key] == word)
            .count()
    };
    for (key, counted) in [
        ("position", &counts["position"]),
        ("ending", &counts["ending"]),
    ] {
        for (word, count) in counted.as_object().into_iter().flatten() {
            assert_eq!(count.as_u64(), Some(rows(key, word) as u64), "{key} {word}");
        }
    }
    let at = |key: &str| human.find(&format!("{key}:"));
    assert!(
        at("counts").is_some() && at("counts") < at("seen"),
        "{human}"
    );
    let wait = (tree.commands().iter())
        .map(munus_cli::Command::leaf)
        .find(|leaf| leaf.path.as_str() == "wait")
        .ok_or("the leaf `wait`")?;
    let schema = jsonschema::validator_for(&json!(wait.result))?;
    assert!(schema.is_valid(result), "{line}");
    let mut miscounted = result.clone();
    miscounted["counts"]["tasks"] = json!("4");
    assert!(!schema.is_valid(&miscounted), "{miscounted}");
    Ok(())
}

/// A wait until asked is sent with `until=asked` and prints that its task asks, with no second read.
///
/// Scenario: the client's scripted server, which answers a wait on `task-1` that it asks, the task
/// `input_required`; `ana`'s session at its address; `munus wait task-1 --until asked --seconds 5`.
///
/// Expected behavior:
/// - the line prints what the wait answered, `asked`, which the leaf's schema describes;
/// - the server heard one call, a wait on the task as ana's seat, its route
///   `waits?seconds=5&until=asked`.
#[test]
fn a_wait_until_asked_prints_that_its_task_asks() -> Result<(), Failed> {
    let asks = json!({ "task": {
        "position": "input_required", "unattended": false, "message": "message-1",
        "joined_messages": ["message-2"], "from": "agent/ana", "to": "agent/bo", "opened_at": "0",
        "deadline": "1209600", "reply_by": "3600", "taken_on_at": "0"
    } });
    let asked = json!({ "waited": "asked", "seen": [asks] });
    let server = Scripted::start(vec![says(&asked)]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let line = answered(
        &tree,
        &["wait", "task-1", "--until", "asked", "--seconds", "5"],
    )?;

    assert_eq!(line["result"], asked, "{line}");
    let wait = (tree.commands().iter())
        .map(munus_cli::Command::leaf)
        .find(|leaf| leaf.path.as_str() == "wait")
        .ok_or("the leaf that waits")?;
    let schema = jsonschema::validator_for(&json!(wait.result))?;
    assert!(schema.is_valid(&line["result"]), "{line}");
    let calls: Vec<(String, Value)> = (heard(&server)?.into_iter())
        .map(|(route, body)| (route, json!([body["as"], body["of"]])))
        .collect();
    let ana = json!({ "seat": "agent/ana" });
    assert_eq!(
        calls,
        [(
            "waits?seconds=5&until=asked".to_owned(),
            json!([ana, { "task": "task-1" }])
        )]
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
        let mut task = json!({ "position": "closed", "ending": ending, "unattended": false, "joined_messages": ["message-2"] });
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

/// A wait whose answer cannot be read for good prints the ending, so that no receiver can keep it
/// from the asker, and names the read that says why.
///
/// Scenario: a server that answers the wait on `task-1` as ended by `message-2`, then the read of it,
/// each time another way: refused 501, `not_built`; not let in, 401; with a page that is no answer;
/// with a text that nests 126 arrays, deeper than the client reads, and 125, which it reads and the
/// line cannot hold; and 124, the deepest a line holds. `munus wait task-1` each time in ana's
/// session, whose client makes one attempt of each call; and, after the first, the line it names, at
/// a server that refuses it the same.
///
/// Expected behavior:
/// - each but the last prints the ending, as the wait was answered, with no `answer`, and names one
///   next action, `munus read message message-2`;
/// - the line it names is refused `not_built`, the refusal the wait met;
/// - the last prints the answer beside the ending, and names none.
#[test]
fn a_wait_whose_answer_cannot_be_read_for_good_prints_the_ending() -> Result<(), Failed> {
    let nested = |depth: usize| {
        let mut message = message();
        message["text"] = (1..depth).fold(json!([]), |within, _| json!([within]));
        json!({ "message": message })
    };
    let stop = wire::Refusal::not_built(&wire::Text::new("a read of it")?);
    let refused = serde_json::to_string(&wire::Problem::new(stop, 501, None)?)?;
    let reads = [
        Step::Answer(501, refused.clone()),
        Step::Answer(401, String::new()),
        Step::Answer(404, "no such page".to_owned()),
        says(&nested(126)),
        says(&nested(125)),
    ];
    let waited = ended(&answered_task());
    let wait = |read: Step| -> Result<Value, Failed> {
        let again = Step::Answer(501, refused.clone());
        let server = Scripted::start(vec![says(&waited), read, again]);
        let (_place, tree) = at(&server, (&[], &[], false))?;
        let line = answered(&tree, &["wait", "task-1"])?;
        if let Some(next) = line["next_actions"][0]["command"].as_str() {
            assert_eq!(next, "munus read message message-2");
            let said = answered(&tree, &["read", "message", "message-2"])?;
            assert_eq!(said["error"]["reason"], "not_built", "{said}");
        }
        Ok(line)
    };

    for read in reads {
        let line = wait(read)?;
        assert_eq!(line["result"], waited, "{line}");
        let next = line["next_actions"].as_array().map(Vec::len);
        assert_eq!(next, Some(1), "{line}");
    }
    let whole = wait(says(&nested(124)))?;

    assert_eq!(whole["result"]["answer"], nested(124)["message"], "{whole}");
    assert_eq!(whole["next_actions"], json!([]), "{whole}");
    Ok(())
}

/// A read of a task that an answer ended names first the command that reads the answer, which prints
/// what it says.
///
/// Scenario: a server that answers a read of `task-1`, which ana sent, as ended by the answer
/// `message-2`, then a read with that message; `munus read task task-1` in ana's session, then the
/// line it names first. Then two reads that lead to none: of `task-1` made `--as owner`, whom the
/// server shows no message; and of `task-1` not ended.
///
/// Expected behavior:
/// - the read prints the task, and names first `munus read message message-2`, then, as ana sent
///   it, the wait on the message it copies, `munus wait message-1 --seconds 0`;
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
    assert_eq!(
        next,
        [
            "munus read message message-2",
            "munus wait message-1 --seconds 0"
        ]
    );
    assert_eq!(said["result"], json!({ "message": message() }), "{said}");
    assert_eq!(owner["next_actions"], json!([]), "{owner}");
    assert_eq!(open["next_actions"], json!([]), "{open}");
    Ok(())
}

/// A read of a task its session's seat sent names the wait on the message the task copies, whose
/// answer lists what became of each address that message was sent to; a read of a task another
/// seat sent, and one made as the owner, name none, since only a message's author is answered that
/// wait.
///
/// Scenario: a server that answers a read of `task-1` as waiting, sent by `agent/ana` and copying
/// `message-1`; a wait on a task of that id as nothing, then one on the message as its two tasks,
/// `task-1` to `agent/bo` and `task-2` to `agent/cy`, each by its id; then a read of `task-1` sent
/// by `agent/bo`, and the first read again. `munus read task task-1` in ana's session, the line it
/// names, then the same read twice, the second made `--as owner`.
///
/// Expected behavior:
/// - the read names one next action, `munus wait message-1 --seconds 0`, saying it reads now what
///   became of each address: its task, by its id, and where it stands, as a send to a list does;
/// - that line prints the wait on the message, both tasks in their order, each by its id, led by
///   their counts: two tasks, both waiting, none ended;
/// - the read of bo's task and the owner's name none.
#[test]
fn a_read_of_a_task_its_seat_sent_leads_to_the_wait_on_its_message() -> Result<(), Failed> {
    let sent = |from: &str| {
        json!({ "task": {
            "position": "waiting", "unattended": true, "message": "message-1", "from": from,
            "to": "agent/bo", "opened_at": "0", "deadline": "1209600"
        } })
    };
    let to = |task: &str, seat: &str| json!({ "task": { "id": task, "position": "waiting", "unattended": true, "to": seat } });
    let seen = json!([to("task-1", "agent/bo"), to("task-2", "agent/cy")]);
    let waited = json!({ "waited": "not_ended", "seen": seen });
    let server = Scripted::start(vec![
        says(&sent("agent/ana")),
        says(&json!({ "waited": "nothing", "seen": [] })),
        says(&waited),
        says(&sent("agent/bo")),
        says(&sent("agent/ana")),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let task = answered(&tree, &["read", "task", "task-1"])?;
    let command = task["next_actions"][0]["command"]
        .as_str()
        .unwrap_or_default();
    let words = super::super::census::words_of(command).ok_or("a line of munus")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let listed = answered(&tree, &words)?;
    let theirs = answered(&tree, &["read", "task", "task-1"])?;
    let owner = answered(&tree, &["read", "task", "task-1", "--as", "owner"])?;

    assert_eq!(
        task["next_actions"],
        json!([{
            "command": "munus wait message-1 --seconds 0",
            "description": "Read now what became of each address: its task, by its id, and where it stands"
        }]),
        "{task}"
    );
    let counts = json!({ "tasks": 2, "position": { "waiting": 2 }, "ending": {} });
    let printed = json!({ "waited": "not_ended", "counts": counts, "seen": seen });
    assert_eq!(listed["result"], printed, "{listed}");
    assert_eq!(theirs["next_actions"], json!([]), "{theirs}");
    assert_eq!(owner["next_actions"], json!([]), "{owner}");
    Ok(())
}
