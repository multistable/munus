// SPDX-License-Identifier: Apache-2.0
//! The page that `munus read seat`, `munus read head` and `munus wait` ask for and print, against
//! the client's scripted server: at most a hundred items of each list, the next page by the next
//! action a cut one names; a wait on a message counted over all its tasks, whichever it prints;
//! a wait on the seat, which leads to a read of it where it prints a hundred; and the reads that
//! ask for no page.

use serde_json::{Value, json};

use super::super::acts::scripted::{Scripted, Step};
use super::super::seen::at;
use super::super::{Failed, answered};
use super::{heard, says};

/// The commands `line` offers next.
fn next(line: &Value) -> Vec<&str> {
    (line["next_actions"].as_array().into_iter().flatten())
        .filter_map(|action| action["command"].as_str())
        .collect()
}

/// The ids of the tasks `from` to `to`.
fn tasks(from: usize, to: usize) -> Vec<String> {
    (from..=to).map(|nth| format!("task-{nth}")).collect()
}

/// A wait on `message-1`, not ended, that sees the tasks `from` to `to`, an answer to each, with
/// `more` where one is given.
fn waited(from: usize, to: usize, more: Option<&str>) -> Value {
    let seen: Vec<Value> = (tasks(from, to).iter())
        .map(|id| json!({ "task": { "id": id, "position": "closed", "ending": "completed", "detail": "answer", "unattended": false, "answer": "message-9" } }))
        .collect();
    more.map_or_else(
        || json!({ "waited": "ended", "seen": seen }),
        |more| json!({ "waited": "ended", "seen": seen, "more": more }),
    )
}

/// A read of the seat or its head asks for a hundred items of each list, and a page that was cut
/// names the line that prints the next.
///
/// Scenario: a scripted server that answers a read of the seat with a page whose `more` is `m1.w9`,
/// then with the rest; then a read of the head, as the owner, with a page whose `more` is `m2.i9`;
/// `munus read seat`, the line it offers, and `munus read head --as owner`.
///
/// Expected behavior:
/// - the first offers the pull of what waits, `munus read seat --after m1.w9`, then the seat's news,
///   and the second the pull and the news;
/// - the third offers `munus read head --as owner --after m2.i9`;
/// - each read asked for a hundred, and the second alone from `m1.w9`.
#[test]
fn a_read_of_a_list_asks_for_a_hundred_and_offers_the_next_page() -> Result<(), Failed> {
    let seat = |waiting: &[&str]| json!({ "unattended": "2", "gated": "0", "waiting": waiting, "held": [] });
    let mut cut = seat(&["task-1"]);
    cut["more"] = json!("m1.w9");
    let server = Scripted::start(vec![
        says(&json!({ "seat": cut })),
        says(&json!({ "seat": seat(&["task-2"]) })),
        says(&json!({ "head": { "items": [], "more": "m2.i9" } })),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let page = answered(&tree, &["read", "seat"])?;
    let rest = answered(&tree, &["read", "seat", "--after", "m1.w9"])?;
    let head = answered(&tree, &["read", "head", "--as", "owner"])?;

    assert_eq!(page["result"]["seat"], cut, "{page}");
    assert_eq!(
        next(&page),
        [
            "munus pull",
            "munus read seat --after m1.w9",
            "munus read news"
        ]
    );
    assert_eq!(
        (next(&rest), &rest["ok"]),
        (vec!["munus pull", "munus read news"], &json!(true)),
        "{rest}"
    );
    assert_eq!(next(&head), ["munus read head --as owner --after m2.i9"]);
    let asked: Vec<(Value, Value)> = (heard(&server)?.into_iter())
        .map(|(_, body)| (body["first"].clone(), body["after"].clone()))
        .collect();
    let from = |after: Value| (json!(100), after);
    assert_eq!(
        asked,
        [from(Value::Null), from(json!("m1.w9")), from(Value::Null)]
    );
    Ok(())
}

/// A wait on the seat leads to a read of the seat where it prints a hundred tasks, and to nothing
/// where it prints fewer.
///
/// Scenario: a scripted server that answers a wait on the seat with 99 tasks waiting, then with a
/// hundred; `munus wait seat`, twice.
///
/// Expected behavior:
/// - the first offers nothing, and the second `munus read seat` alone;
/// - each asked for a hundred.
#[test]
fn a_wait_on_the_seat_that_prints_a_hundred_leads_to_its_read() -> Result<(), Failed> {
    let waits = |count: usize| {
        let waiting = tasks(1, count);
        says(&json!({ "waited": "waiting", "seen": [
            { "seat": { "unattended": "150", "gated": "0", "waiting": waiting, "held": [] } }
        ] }))
    };
    let server = Scripted::start(vec![waits(99), waits(100)]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let fewer = answered(&tree, &["wait", "seat"])?;
    let full = answered(&tree, &["wait", "seat"])?;

    assert_eq!(
        (next(&fewer), &fewer["ok"]),
        (Vec::new(), &json!(true)),
        "{fewer}"
    );
    assert_eq!(next(&full), ["munus read seat"]);
    for (_, body) in heard(&server)? {
        assert_eq!(body["first"], 100, "{body}");
    }
    Ok(())
}

/// A wait on a message prints a hundred of its tasks and leads to the rest, its counts of every
/// task on each page; and the last page, though it lists one task, reads no answer of it.
///
/// Scenario: a scripted server over a message of 101 tasks, each ended by an answer, which answers
/// a wait on the task `message-1` as nothing, one on the message with the first hundred, its `more`
/// `m3.t100`, and one that asks for no page with all; then the wait from `m3.t100` with the last,
/// and all again; `munus wait message-1 --until asked`, then the line it offers.
///
/// Expected behavior:
/// - the first counts 101 tasks, lists a hundred, and offers `munus wait message-1 --until asked
///   --seconds 0 --after m3.t100` alone;
/// - the second counts 101, lists one, prints no `answer` and offers nothing;
/// - the wait for all is held no second and gives no `first`; the second line waits on no task;
/// - each line is what the leaf's schema describes.
#[test]
fn a_wait_on_a_message_counts_every_task_on_each_page() -> Result<(), Failed> {
    let server = Scripted::start(vec![
        says(&json!({ "waited": "nothing", "seen": [] })),
        says(&waited(1, 100, Some("m3.t100"))),
        says(&waited(1, 101, None)),
        says(&waited(101, 101, None)),
        says(&waited(1, 101, None)),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let page = answered(&tree, &["wait", "message-1", "--until", "asked"])?;
    let offered = "munus wait message-1 --until asked --seconds 0 --after m3.t100";
    assert_eq!(next(&page), [offered], "{page}");
    let words: Vec<&str> = offered.split(' ').skip(1).collect();
    let last = answered(&tree, &words)?;

    let wait = (tree.commands().iter().map(munus_cli::Command::leaf))
        .find(|leaf| leaf.path.as_str() == "wait")
        .ok_or("the leaf `wait`")?;
    let schema = jsonschema::validator_for(&json!(wait.result))?;
    let counts =
        json!({ "tasks": 101, "position": { "closed": 101 }, "ending": { "completed": 101 } });
    for (line, listed) in [(&page, 100), (&last, 1)] {
        assert_eq!(line["result"]["counts"], counts, "{line}");
        assert_eq!(
            line["result"]["seen"].as_array().map(Vec::len),
            Some(listed)
        );
        assert!(schema.is_valid(&line["result"]), "{line}");
    }
    assert_eq!(
        (next(&last), last["result"].get("answer")),
        (Vec::new(), None)
    );
    let message = json!({ "message": "message-1" });
    let asked: Vec<Value> = (heard(&server)?.into_iter())
        .map(|(route, body)| json!([route, body["of"], body["first"], body["after"]]))
        .collect();
    assert_eq!(
        json!(asked),
        json!([
            ["waits?seconds=60&until=asked", { "task": "message-1" }, 100, null],
            ["waits?seconds=60&until=asked", message, 100, null],
            ["waits?seconds=0&until=asked", message, null, null],
            ["waits?seconds=0&until=asked", message, 100, "m3.t100"],
            ["waits?seconds=0&until=asked", message, null, null],
        ])
    );
    Ok(())
}

/// A page after a message's last task lists none and is no refusal: the message has tasks.
///
/// Scenario: a scripted server that answers the wait from `m3.t2` with no task, and the wait for
/// all with two; `munus wait message-1 --after m3.t2`.
///
/// Expected behavior:
/// - the line prints no task, its counts two, and offers nothing.
#[test]
fn a_page_past_the_last_task_is_empty_and_counts_them_all() -> Result<(), Failed> {
    let server = Scripted::start(vec![says(&waited(1, 0, None)), says(&waited(1, 2, None))]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let line = answered(&tree, &["wait", "message-1", "--after", "m3.t2"])?;

    assert_eq!(line["result"]["seen"], json!([]), "{line}");
    assert_eq!(line["result"]["counts"]["tasks"], 2, "{line}");
    assert_eq!(line["next_actions"], json!([]), "{line}");
    Ok(())
}

/// A read whose answer holds no list asks for no page, unless its line gives `--after`, which the
/// server then refuses.
///
/// Scenario: a scripted server that answers a read of `task-1`, then refuses the next `malformed`;
/// `munus read task task-1`, then the same with `--after m1.w9`.
///
/// Expected behavior:
/// - the first read holds what it reads and what it is made as, and no more; the second holds
///   `after` too, and is refused `malformed`.
#[test]
fn a_read_of_no_list_asks_for_no_page() -> Result<(), Failed> {
    let said = wire::Text::new("`after` is no `more` of this read")?;
    let refused = wire::Problem::new(wire::Refusal::malformed(&said), 400, None)?;
    let server = Scripted::start(vec![
        says(&json!({ "task": { "position": "waiting", "unattended": true } })),
        Step::Answer(400, serde_json::to_string(&refused)?),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let read = answered(&tree, &["read", "task", "task-1"])?;
    let after = answered(&tree, &["read", "task", "task-1", "--after", "m1.w9"])?;

    assert_eq!(read["ok"], true, "{read}");
    assert_eq!(after["error"]["reason"], "malformed", "{after}");
    let bodies: Vec<Value> = heard(&server)?.into_iter().map(|(_, body)| body).collect();
    let of = json!({ "as": { "seat": "agent/ana" }, "of": { "task": "task-1" } });
    assert_eq!(bodies[0], of);
    assert_eq!(bodies[1]["after"], "m1.w9");
    Ok(())
}
