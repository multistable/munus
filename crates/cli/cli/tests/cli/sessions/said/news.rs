// SPDX-License-Identifier: Apache-2.0
//! The read of a seat's news and the cursor that reports it, against the client's scripted server:
//! where each page of the news leads, first to what its first item names and last to the cursor for
//! its last; what each word of an item is read by; the one of a task and a mark that a cursor
//! takes, and what it leaves of the session's file; and a mark refused in the server's own words.
//! What follows where the seat is `nothing` to its own session is in `news/nothing.rs`.

mod nothing;

use munus_cli::session::Sessions;
use serde_json::{Value, json};

use super::super::acts::scripted::{Scripted, Step};
use super::super::seen::at;
use super::super::{Failed, KEY, answered};
use super::{heard, says};

/// The commands `line` offers next, each with why.
fn leads(line: &Value) -> Vec<(&str, &str)> {
    (line["next_actions"].as_array().into_iter().flatten())
        .filter_map(|action| Some((action["command"].as_str()?, action["description"].as_str()?)))
        .collect()
}

/// The commands `line` offers next.
fn next(line: &Value) -> Vec<&str> {
    leads(line)
        .into_iter()
        .map(|(command, _)| command)
        .collect()
}

/// A seat's news as the server says it: `items`, with `more` where one is given.
fn news(items: &[Value], more: Option<&str>) -> Value {
    match more {
        Some(more) => json!({ "news": { "items": items, "more": more } }),
        None => json!({ "news": { "items": items } }),
    }
}

/// A message that joined a task, as an item of a seat's news.
fn joined(message: &str, mark: &str) -> Value {
    json!({ "word": "joined", "fact": message, "about": "task-9", "mark": mark })
}

/// A read of the news asks for a hundred items, and leads to the read of the first, then to the
/// next page where it was cut, and last to the cursor for the last printed, whose words say to run
/// it only once what every item names was read.
///
/// Scenario: a scripted server that answers a read of the news with two messages that joined a task
/// and `more`, `m4.i2`; then with the rest, one more; then with none; `munus read news`, the line
/// for the next page, and `munus read news` again (§4.6).
///
/// Expected behavior:
/// - the first offers, in this order, `munus read message message-12`, `munus read news --after
///   m4.i2` and `munus cursor --news n1.1-4`, the mark of the second item; the second the read of
///   its item and the cursor for it; the third nothing;
/// - the cursor's words name the order: after what each item printed names, on each page, was read;
/// - each read named the seat's news and asked for a hundred, the second alone from `m4.i2`;
/// - each line is what the leaf's schema describes.
#[test]
fn a_page_of_the_news_leads_to_its_first_item_then_on_then_to_the_cursor() -> Result<(), Failed> {
    let first = [
        joined("message-12", "n1.1-3"),
        joined("message-13", "n1.1-4"),
    ];
    let server = Scripted::start(vec![
        says(&news(&first, Some("m4.i2"))),
        says(&news(&[joined("message-14", "n1.1-6")], None)),
        says(&news(&[], None)),
    ]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let page = answered(&tree, &["read", "news"])?;
    let rest = answered(&tree, &["read", "news", "--after", "m4.i2"])?;
    let none = answered(&tree, &["read", "news"])?;

    let read = |message| format!("munus read message {message}");
    let [message, after, shown] = leads(&page)[..] else {
        return Err(format!("three next actions: {page}").into());
    };
    assert_eq!(
        message,
        (
            read("message-12").as_str(),
            "Read the message that the first item names"
        )
    );
    assert_eq!(after.0, "munus read news --after m4.i2");
    assert_eq!(
        shown,
        (
            "munus cursor --news n1.1-4",
            "Run this only once what each item printed names, here and on the pages before, was read as the first is, by its id: an item does not say what its message says, and this reports them all as shown, so run sooner it passes answers that nobody read"
        )
    );
    assert_eq!(
        next(&rest),
        [read("message-14").as_str(), "munus cursor --news n1.1-6"]
    );
    assert_eq!(none["result"], news(&[], None), "{none}");
    assert_eq!(next(&none), Vec::<&str>::new(), "{none}");
    let leaf = (tree.commands().iter().map(munus_cli::Command::leaf))
        .find(|leaf| leaf.path.as_str() == "read")
        .ok_or("the leaf `read`")?;
    let schema = jsonschema::validator_for(&json!(leaf.result))?;
    for line in [&page, &rest, &none] {
        assert!(schema.is_valid(&line["result"]), "{line}");
    }
    let asked: Vec<Value> = (heard(&server)?.into_iter())
        .map(|(route, body)| json!([route, body["of"], body["first"], body["after"]]))
        .collect();
    let of = json!({ "news": "agent/ana" });
    assert_eq!(
        json!(asked),
        json!([
            ["reads", of, 100, null],
            ["reads", of, 100, "m4.i2"],
            ["reads", of, 100, null]
        ])
    );
    Ok(())
}

/// A read that shows the seat leads to its news, last, whatever is there, since no answer of it says
/// whether news waits; and first to the pull of the work, where any waits there.
///
/// Scenario: a scripted server that answers a read of the seat with a task waiting and one held;
/// with one held alone; with none; and cut, a task waiting, its `more` `m1.w9` (§4.6, §6.7).
///
/// Expected behavior:
/// - where a task waits, the first next action is `munus pull`, whose words say what it
///   takes, and which task it passes over; where none does, no pull is offered;
/// - the next page follows it, where one was cut;
/// - each offers `munus read news`, last, in the words that say what it gives, that it may be empty
///   or `nothing`, and that it moves nothing;
/// - the server heard the four reads of the seat and no other call.
#[test]
fn every_read_of_the_seat_leads_last_to_its_news() -> Result<(), Failed> {
    let seat = |waiting: &[&str], held: &[&str]| json!({ "unattended": waiting.len().to_string(), "gated": "0", "waiting": waiting, "held": held, "sent": [] });
    let mut cut = seat(&["task-1"], &[]);
    cut["more"] = json!("m1.w9");
    let table = [
        (
            json!({ "seat": seat(&["task-1"], &["task-2"]) }),
            &["munus pull"][..],
        ),
        (json!({ "seat": seat(&[], &["task-2"]) }), &[]),
        (json!({ "seat": seat(&[], &[]) }), &[]),
        (
            json!({ "seat": cut }),
            &["munus pull", "munus read seat --after m1.w9"],
        ),
    ];
    let server = Scripted::start(table.iter().map(|(seen, _)| says(seen)).collect());
    let (_place, tree) = at(&server, (&[], &[], false))?;

    for (seen, before) in &table {
        let line = answered(&tree, &["read", "seat"])?;

        assert_eq!(&line["result"], seen, "{line}");
        let wanted: Vec<&str> = before.iter().copied().chain(["munus read news"]).collect();
        assert_eq!(next(&line), wanted, "{line}");
        let words: Vec<(&str, &str)> = (leads(&line).into_iter())
            .filter(|(command, _)| !command.contains("--after"))
            .collect();
        let pull = (
            "munus pull",
            "Take each task that waits at the seat, and show each with what it says; one that this session took before is passed over, unless `munus take <task>` took it again first",
        );
        let news = (
            "munus read news",
            "Read the seat's news: what came back to it, answers, questions and endings among it, and is not yet reported as shown; it may be empty, it is `nothing` where the session no longer holds its seat, and the read moves nothing",
        );
        let of_both = [pull, news];
        assert_eq!(words, of_both[usize::from(before.is_empty())..], "{line}");
    }
    let asked: Vec<Value> = (heard(&server)?.into_iter())
        .map(|(route, body)| json!([route, body["of"]]))
        .collect();
    let of = json!(["reads", { "seat": "agent/ana" }]);
    assert_eq!(asked, vec![of; table.len()]);
    Ok(())
}

/// The first item is read by what it is: a message by the message, a task that ended by the message
/// that answered it, else by the task; and what no read shows, or does not say what it is, is
/// offered no read, the cursor alone.
///
/// Scenario: a scripted server that answers `munus read news` with one item, once for each word a
/// seat's news holds, a task's ending answered and refused, an ending that says no more, as a gated
/// act's, and a word this version does not know (§4.6).
///
/// Expected behavior:
/// - each offers the read in the table, where it has one, and last `munus cursor --news n1.1-1`;
/// - the read's words name what it reads: a message, the answer that made an ending, a task or a
///   door.
#[test]
fn the_first_item_is_read_by_what_it_is() -> Result<(), Failed> {
    let item = |word: &str, fact: &str| json!({ "word": word, "fact": fact, "mark": "n1.1-1" });
    let ended = |ending: Value| {
        let mut item = item("ending", "task-9");
        let fields = ending.as_object().cloned().unwrap_or_default();
        let ends = json!({ "from": "agent/ana", "to": "agent/bo", "message": "message-10" });
        for (name, value) in ends
            .as_object()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .chain(fields)
        {
            item[name] = value;
        }
        item
    };
    let table = [
        (
            joined("message-12", "n1.1-1"),
            Some(("message message-12", "message")),
        ),
        (
            ended(json!({ "ending": "completed", "detail": "answer", "answer": "message-12" })),
            Some(("message message-12", "answer")),
        ),
        (
            ended(json!({ "ending": "refused", "detail": "declined" })),
            Some(("task task-9", "task")),
        ),
        (item("ending", "gated-act-3"), None),
        (item("aside", "task-9"), Some(("task task-9", "task"))),
        (item("unanswered", "task-9"), Some(("task task-9", "task"))),
        (item("unreached", "hold-2"), Some(("door hold-2", "door"))),
        (item("crossing", "hold-5"), None),
        (item("record_below_floor", "record-1"), None),
        (item("notice", "notice-1"), None),
        (item("a_word_to_come", "fact-1"), None),
    ];
    let answers = (table.iter()).map(|(item, _)| says(&news(std::slice::from_ref(item), None)));
    let server = Scripted::start(answers.collect());
    let (_place, tree) = at(&server, (&[], &[], false))?;

    for (item, read) in &table {
        let line = answered(&tree, &["read", "news"])?;

        let wanted: Vec<String> = (read.iter().map(|(read, _)| format!("munus read {read}")))
            .chain(["munus cursor --news n1.1-1".to_owned()])
            .collect();
        assert_eq!(next(&line), wanted, "{item}");
        if let Some((_, what)) = read {
            let why = format!("Read the {what} that the first item names");
            assert_eq!(leads(&line).first().map(|(_, why)| *why), Some(&*why));
        }
    }
    Ok(())
}

/// An id that no line holds is offered in no line, and the rest is offered as before.
///
/// Scenario: a scripted server that answers `munus read news` with a joined message whose id has
/// 128 characters, the longest word of a line; then with one of 129, longer than any that a munus
/// makes; then with a mark of 129.
///
/// Expected behavior:
/// - the first leads to the read of the message and to the cursor; the second to the cursor alone;
///   the third to the read alone.
#[test]
fn an_id_longer_than_a_word_of_a_line_is_offered_in_none() -> Result<(), Failed> {
    let (longest, longer) = ("m".repeat(128), "m".repeat(129));
    let items = [
        joined(&longest, "n1.1-1"),
        joined(&longer, "n1.1-1"),
        joined("message-12", &longer),
    ];
    let answers = (items.iter()).map(|item| says(&news(std::slice::from_ref(item), None)));
    let server = Scripted::start(answers.collect());
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let mut offered = Vec::new();
    for _ in &items {
        let line = answered(&tree, &["read", "news"])?;
        offered.push(json!(next(&line)));
    }

    let cursor = "munus cursor --news n1.1-1";
    assert_eq!(
        offered,
        [
            json!([format!("munus read message {longest}"), cursor]),
            json!([cursor]),
            json!(["munus read message message-12"])
        ]
    );
    Ok(())
}

/// A cursor reports a task or a mark, one of the two, and prints what the server kept of it; a line
/// that names neither, or both, is refused before any call; and none changes the session's file.
///
/// Scenario: a session in its open turn, which printed `task-3`, at a scripted server that answers
/// a cursor for the news with `kept`, `7`, and one for a task with the task too; `munus cursor
/// --news n1.1-7`, `munus cursor task-3`, `munus cursor`, and `munus cursor task-3 --news n1.1-7`
/// (§4.6).
///
/// Expected behavior:
/// - the first prints `{"news":{"kept":"7"}}`, the second `{"cursor":{"kept":"7","task":"task-3"}}`,
///   each what the leaf's schema describes;
/// - the last two are refused `invalid_usage`, its `usage` the two forms that the leaf takes; the
///   last names `--news` too, as the option to leave out;
/// - the server heard two signals, `news` with the mark and `cursor` with the task, each made as
///   the session's seat;
/// - the session's file is after each what it was before, to the byte: `task-3` stays to report at
///   the attend.
#[test]
fn a_cursor_reports_a_task_or_a_mark_and_keeps_nothing() -> Result<(), Failed> {
    let kept = json!({ "news": { "kept": "7" } });
    let of_a_task = json!({ "cursor": { "kept": "7", "task": "task-3" } });
    let server = Scripted::start(vec![says(&kept), says(&of_a_task)]);
    let (place, tree) = at(&server, (&["task-3"], &["task-3"], true))?;
    let file = || std::fs::read(Sessions::of(&place.state()).file(KEY));
    let before = file()?;

    let lines: [&[&str]; 4] = [
        &["cursor", "--news", "n1.1-7"],
        &["cursor", "task-3"],
        &["cursor"],
        &["cursor", "task-3", "--news", "n1.1-7"],
    ];
    let mut printed = Vec::new();
    for words in lines {
        printed.push(answered(&tree, words)?);
        assert_eq!(file()?, before, "{words:?}");
    }

    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.shown, ["task-3"]);
    let leaf = (tree.commands().iter().map(munus_cli::Command::leaf))
        .find(|leaf| leaf.path.as_str() == "cursor")
        .ok_or("the leaf `cursor`")?;
    let schema = jsonschema::validator_for(&json!(leaf.result))?;
    for (line, answer) in printed.iter().zip([&kept, &of_a_task]) {
        assert_eq!(&line["result"], answer, "{line}");
        assert!(schema.is_valid(&line["result"]), "{line}");
    }
    let forms = "munus cursor <task>, or munus cursor --news <news>";
    let refused = [
        json!({ "usage": forms }),
        json!({ "usage": forms, "option": "--news" }),
    ];
    for (line, details) in printed.iter().skip(2).zip(refused) {
        assert_eq!(line["error"]["reason"], "invalid_usage", "{line}");
        assert_eq!(line["error"]["details"], details, "{line}");
    }
    let ana = json!({ "seat": "agent/ana" });
    let signals: Vec<Value> = heard(&server)?.into_iter().map(|(_, body)| body).collect();
    assert_eq!(
        signals,
        [
            json!({ "news": { "as": ana, "mark": "n1.1-7" } }),
            json!({ "cursor": { "as": ana, "task": "task-3" } })
        ]
    );
    Ok(())
}

/// A mark that is none of the seat's is refused in the server's own words, which say to read the
/// news again, and the line leads there; a task refused so leads to the leaf's help, as before.
///
/// Scenario: a scripted server that refuses a cursor for the news `malformed`, as munus does a mark
/// that no item of the seat's news carries, and then one for a task so too; `munus cursor --news
/// n1.1-7`, and `munus cursor task-3`.
///
/// Expected behavior:
/// - the first line's `error` is `malformed`, of the code `invalid_input`, and gives the server's
///   words, in `said`, and its fix as they were, and no detail of its own;
/// - its one next action is `munus read news`, whose words say why, and to report the last item's
///   mark once every item was read;
/// - the second's is `munus cursor --help`.
#[test]
fn a_mark_of_no_item_is_refused_in_the_server_s_words_and_leads_to_the_news() -> Result<(), Failed>
{
    let said = "`mark` is the mark that an item of this seat's `news` carries, and `n1.1-7` is none of this seat's now: read the seat's news again, and give back the mark of the last item shown";
    let refusal = wire::Refusal::malformed(&wire::Text::new(said)?);
    let problem = serde_json::to_value(wire::Problem::new(refusal, 400, None)?)?;
    let refused = || Step::Answer(400, problem.to_string());
    let server = Scripted::start(vec![refused(), refused()]);
    let (_place, tree) = at(&server, (&[], &[], false))?;

    let line = answered(&tree, &["cursor", "--news", "n1.1-7"])?;
    let of_a_task = answered(&tree, &["cursor", "task-3"])?;

    for field in ["reason", "code", "details"] {
        assert_eq!(line["error"][field], problem[field], "{field}: {line}");
    }
    assert_eq!(line["fix"], problem["fix"], "{line}");
    assert_eq!(line["error"]["reason"], "malformed", "{line}");
    assert_eq!(line["error"]["code"], "invalid_input", "{line}");
    assert_eq!(line["error"]["details"]["said"], said, "{line}");
    assert_eq!(
        leads(&line),
        [(
            "munus read news",
            "The mark is none of the seat's news now: read the news again, and once every item was read, report the mark of the last"
        )]
    );
    assert_eq!(of_a_task["error"]["reason"], "malformed", "{of_a_task}");
    assert_eq!(next(&of_a_task), ["munus cursor --help"]);
    Ok(())
}
