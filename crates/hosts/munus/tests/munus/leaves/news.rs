// SPDX-License-Identifier: Apache-2.0
//! What came back to a seat, through the built program against a running munus: `munus read news`
//! lists it, a page at a time, and leads to what its first item names and last to the cursor for
//! its last; `munus pull` and `munus read seat` lead to it, with work there or none;
//! `munus cursor --news` passes it, once, and refuses a mark that is none of the seat's;
//! and neither a cursor of nothing nor one of two things is made (§4.6).

use serde_json::{Value, json};

use super::paged::{LIMITS, PATIENT};
use super::planned::{ran, seated};
use super::started_again::Fleet;
use super::{Place, opened, served, served_as};
use crate::serve::running::{act, dev};

/// The words after `munus` of each command `line` offers next, in order.
pub(super) fn leads(line: &Value) -> Vec<Vec<&str>> {
    (line["next_actions"].as_array().into_iter().flatten())
        .filter_map(|next| next["command"].as_str())
        .map(|command| command.split(' ').skip(1).collect())
        .collect()
}

/// The items that `line`, of `munus read news`, prints.
fn items(line: &Value) -> &[Value] {
    let items = line["result"]["news"]["items"].as_array();
    items.map_or_default(Vec::as_slice)
}

/// The mark of the item `nth` that `line` prints.
fn mark(line: &Value, nth: usize) -> &str {
    items(line)[nth]["mark"].as_str().unwrap_or_default()
}

/// `mark` with its last character changed: a place that no item of the news stands at.
fn changed(mark: &str) -> String {
    let (kept, last) = mark.split_at(mark.len() - 1);
    format!("{kept}{}", if last == "9" { "8" } else { "9" })
}

/// What came back while its agent was away is read, then shown, then reported, by the lines the
/// program offers; reported again it moves nothing, and a mark that is none of the seat's is
/// refused with what to do.
///
/// Scenario: a running munus; `ana` asks `bo` two things; `bo` answers the first `green` and
/// refuses the second; `ana` runs `munus read news`, the first line it offers, then its last;
/// `munus read news` again; then `munus cursor --news` with that mark again, with the first item's,
/// and with that mark's last character changed (§4.6).
///
/// Expected behavior:
/// - the news holds the answer, then the first task's ending and the second's, how each ended and
///   which message answered it, each with a mark; it leads to the read of the answer, which prints
///   `green`, and to the cursor for the third item, and to nothing more;
/// - the cursor prints `{"news":{"kept":"3"}}`; the news is then `[]` and leads to nothing;
/// - the same mark, and one before it, print `kept` as it stands, `3`;
/// - the changed mark is refused `malformed`, of the code `invalid_input`, its words saying to read
///   the news again and give back the mark of the last item shown; it leads to `munus read news`,
///   and nothing comes back.
#[test]
fn what_came_back_is_read_then_reported_once() {
    let fleet = Fleet::started("news");
    let (first, second) = (fleet.sent("status?"), fleet.sent("and the other?"));
    fleet.pulled();
    fleet.ran("bo", &["answer", &first, "--text", "green"]);
    fleet.ran("bo", &["refuse", &second, "--reason", "declined"]);

    let news = ran(&fleet.place, "ana", &["read", "news"]);
    let next = leads(&news);
    let answer = ran(&fleet.place, "ana", &next[0]);
    let reported = ran(&fleet.place, "ana", &next[1]);
    let none = ran(&fleet.place, "ana", &["read", "news"]);
    let again =
        [mark(&news, 2), mark(&news, 0)].map(|mark| fleet.ran("ana", &["cursor", "--news", mark]));
    let wrong = changed(mark(&news, 2));
    let refused = ran(&fleet.place, "ana", &["cursor", "--news", &wrong]);
    let after = ran(&fleet.place, "ana", &["read", "news"]);

    let [joined, answered, declined] = items(&news) else {
        panic!("three items: {news}");
    };
    let message = joined["fact"].as_str().unwrap_or_default();
    assert_eq!(
        (&joined["word"], &joined["about"]),
        (&json!("joined"), &json!(first))
    );
    let ending = |item: &Value| {
        ["word", "fact", "ending", "detail", "answer"].map(|name| item[name].clone())
    };
    assert_eq!(
        json!([ending(answered), ending(declined)]),
        json!([
            ["ending", first, "completed", "answer", message],
            ["ending", second, "refused", "declined", null]
        ])
    );
    let report = vec!["cursor", "--news", mark(&news, 2)];
    assert_eq!(next, [vec!["read", "message", message], report], "{news}");
    assert_eq!(answer["result"]["message"]["text"], "green", "{answer}");
    let kept = json!({ "news": { "kept": "3" } });
    assert_eq!(reported["result"], kept, "{reported}");
    assert_eq!(again, [kept.clone(), kept]);
    for line in [&none, &after] {
        assert_eq!(line["result"], json!({ "news": { "items": [] } }), "{line}");
        assert_eq!(leads(line), Vec::<Vec<&str>>::new(), "{line}");
    }
    let said = format!(
        "`mark` is the mark that an item of this seat's `news` carries, and `{wrong}` is none of this seat's now: read the seat's news again, and give back the mark of the last item shown"
    );
    let error = &refused["error"];
    assert_eq!(
        json!([error["reason"], error["code"], error["details"]]),
        json!(["malformed", "invalid_input", { "said": said }]),
        "{refused}"
    );
    assert_eq!(leads(&refused), [["read", "news"]], "{refused}");
}

/// An agent learns of its news where it looks for its work: each pull and each read of its seat
/// leads there, last, with work there or none.
///
/// Scenario: a running munus; `ana` asks `bo` a thing; `bo` runs `munus read seat` and `munus pull`,
/// then answers it, and runs both again; `ana`, who has no work, runs `munus pull`, and what it
/// offers (§4.6).
///
/// Expected behavior:
/// - `bo`'s first pair shows the task, and the second shows none; the read that shows it waiting
///   leads to `munus pull`, then to `munus read news`, and each other line to the news alone;
/// - `ana`'s pull shows nothing and leads to her news, which holds the answer and the ending.
#[test]
fn a_pull_and_a_read_of_the_seat_lead_to_the_news() {
    let fleet = Fleet::started("news-led-to");
    let task = fleet.sent("status?");
    let both = || [&["read", "seat"][..], &["pull"]].map(|words| ran(&fleet.place, "bo", words));

    let working = both();
    fleet.ran("bo", &["answer", &task, "--text", "green"]);
    let idle = both();
    let pulled = ran(&fleet.place, "ana", &["pull"]);
    let news = ran(&fleet.place, "ana", &leads(&pulled)[0]);

    let shown = |lines: &[Value; 2]| {
        [
            lines[0]["result"]["seat"]["waiting"].clone(),
            lines[1]["result"]["pull"]["shown"][0]["task"].clone(),
        ]
    };
    assert_eq!(shown(&working), [json!([task]), json!(task)]);
    assert_eq!(shown(&idle), [json!([]), Value::Null]);
    let [seat, took] = &working;
    assert_eq!(leads(seat), [vec!["pull"], vec!["read", "news"]], "{seat}");
    for line in [took].into_iter().chain(&idle).chain([&pulled]) {
        assert_eq!(leads(line), [["read", "news"]], "{line}");
    }
    let words: Vec<&Value> = items(&news).iter().map(|item| &item["word"]).collect();
    assert_eq!(words, ["joined", "ending"], "{news}");
}

/// A seat with more news than a page holds is printed a hundred items at a time, and a cursor for
/// one page passes that page and no more.
///
/// Scenario: a running munus with limits past 51; `ana` asks `bo` 51 things and `bo` answers each,
/// two items of news apiece; `ana` runs `munus read news` and the line it offers second; then the
/// first page's last line, `munus read news`, and the last line of that (§4.6, §13).
///
/// Expected behavior:
/// - the first page holds 100 items, and leads to the read of the first answer, to the next page
///   and to the cursor for its hundredth; the second holds 2, and leads to a read and a cursor;
/// - the first page's cursor passes 100, and the news is then the two of the second page, by the
///   same marks; their cursor passes 102.
#[test]
fn more_news_than_a_page_holds_is_printed_and_reported_a_page_at_a_time() {
    let place = Place::made("news-paged");
    let serving = served_as(&place, (0, &[]), &[("MUNUS_CHARTER_LIMITS", LIMITS)]);
    let (running, _) = seated(&place, &["ana", "bo"], serving);
    let clients = ["ana", "bo"].map(|who| running.client(who).deadline(PATIENT));
    let does = |who: usize, line: Value| {
        let receipt = clients[who].act(&dev(), &act(&line.to_string())).unwrap();
        json!({ "result": serde_json::to_value(receipt).unwrap() })
    };
    for nth in 1..=51 {
        let task = opened(&does(
            0,
            json!({ "id": format!("s{nth}"), "act": "send", "as": { "seat": "agent/ana" }, "declared": ["agent/bo"], "content": format!("question {nth}") }),
        ));
        does(
            1,
            json!({ "id": format!("t{nth}"), "act": "take", "as": { "seat": "agent/bo" }, "declared": [["task", task]] }),
        );
        does(
            1,
            json!({ "id": format!("a{nth}"), "act": "answer", "as": { "seat": "agent/bo" }, "declared": [["task", task]], "content": "done" }),
        );
    }

    let page = ran(&place, "ana", &["read", "news"]);
    let next = leads(&page);
    let rest = ran(&place, "ana", &next[1]);
    let passed = ran(&place, "ana", &next[2]);
    let left = ran(&place, "ana", &["read", "news"]);
    let all = ran(&place, "ana", &leads(&left)[1]);

    let more = page["result"]["news"]["more"].as_str().unwrap_or_default();
    let first = items(&page)[0]["fact"].as_str().unwrap_or_default();
    assert_eq!(
        next,
        [
            vec!["read", "message", first],
            vec!["read", "news", "--after", more],
            vec!["cursor", "--news", mark(&page, 99)]
        ],
        "{page}"
    );
    assert_eq!((items(&page).len(), items(&rest).len()), (100, 2));
    let offered: Vec<&str> = leads(&rest).iter().map(|words| words[0]).collect();
    assert_eq!(offered, ["read", "cursor"], "{rest}");
    assert_eq!(items(&left), items(&rest));
    let kept = [&passed, &all].map(|line| &line["result"]["news"]["kept"]);
    assert_eq!(kept, [&json!("100"), &json!("102")]);
}

/// A line that asks for what is no news of the session's, or reports nothing or two things, is
/// refused, with its reason's own words.
///
/// Scenario: a running munus, where the principal that owns the space starts a session; `munus read
/// news --as owner`, `munus read news message-1`, `munus cursor`, and `munus cursor task-1 --news
/// n1.1-1`.
///
/// Expected behavior:
/// - the first is refused `not_built`, as a read of the head of an agent's seat made so is;
/// - the others are refused `invalid_usage`, `usage` the template of the read, and the cursor's two
///   forms; the last alone names an option to leave out, `--news`.
#[test]
fn a_read_or_a_cursor_that_names_no_one_thing_is_refused() {
    let place = Place::made("news-refused");
    let (_running, _) = seated(&place, &["owner"], served(&place));

    let lines: [&[&str]; 4] = [
        &["read", "news", "--as", "owner"],
        &["read", "news", "message-1"],
        &["cursor"],
        &["cursor", "task-1", "--news", "n1.1-1"],
    ];
    let refused = lines.map(|words| {
        let line = ran(&place, "owner", words);
        let details = &line["error"]["details"];
        json!([line["error"]["reason"], details["usage"], details["option"]])
    });

    let read = "munus read <thing> [<id>] [--as <as>] [--after <after>]";
    let cursor = "munus cursor <task>, or munus cursor --news <news>";
    assert_eq!(
        refused,
        [
            json!(["not_built", null, null]),
            json!(["invalid_usage", read, null]),
            json!(["invalid_usage", cursor, null]),
            json!(["invalid_usage", cursor, "--news"])
        ]
    );
}
