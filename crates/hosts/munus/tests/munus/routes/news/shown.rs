// SPDX-License-Identifier: Apache-2.0
//! The cursor for what came back, over HTTP: it moves its seat's place to just past the item whose
//! mark it gives, and only forward; a mark that is none of the seat's now is refused; and one who
//! does not attend the seat moves nothing and learns nothing.

use serde_json::json;

use super::{Agents, answered};

/// The mark of an item past the seat's place moves the place to just past that item, and one at or
/// before it moves nothing and is refused nothing.
///
/// Scenario: bo answers two things ana asked, so that four items came back to her. She reports the
/// second's mark; then the first's; then the second's again; then the last's, reading her news
/// after each.
///
/// Expected behavior:
/// - the reports are answered `kept` 2, 2, 2 and 4: how many items of her head the place has
///   passed;
/// - her news holds the last two items after each of the first three, their marks as they were, and
///   none after the last.
#[test]
fn a_mark_moves_the_seat_s_place_forward_and_never_back() {
    let agents = Agents::new("news-reported", &["ana", "bo"]);
    answered(&agents, &["one?", "two?"]);
    let whole = agents.news("ana");
    let marks = agents.marks("ana");

    let came: Vec<_> = [1, 0, 1, 3]
        .into_iter()
        .map(|item: usize| {
            let kept = agents.shows_news("ana", "ana", &marks[item]);
            (kept, agents.news("ana"))
        })
        .collect();

    let kept = |at: &str| (200, json!({"news": {"kept": at}}));
    let left = whole[2..].to_vec();
    assert_eq!(
        came,
        [
            (kept("2"), left.clone()),
            (kept("2"), left.clone()),
            (kept("2"), left),
            (kept("4"), Vec::new()),
        ]
    );
}

/// A mark that none of the seat's news carries is refused, in words that say what to do, and moves
/// nothing.
///
/// Scenario: something came back to ana and to bo, who each attend their own seat. Ana reports the
/// mark of an item of bo's news, then a position, then a mark of her own with one character more.
///
/// Expected behavior:
/// - each is refused 400 `malformed`, saying that the mark given is none of this seat's now;
/// - ana's news and bo's stand as they were.
#[test]
fn a_mark_that_no_item_of_the_seat_s_news_carries_is_refused_and_moves_nothing() {
    let agents = Agents::new("news-astray", &["ana", "bo"]);
    answered(&agents, &["status?"]);
    let asked = agents.sends("bo", "ana", "a quote?");
    agents.takes("ana", &[&asked]);
    agents.does("ana", "answer", &json!([["task", asked]]), Some("12"));
    let before = (agents.news("ana"), agents.news("bo"));
    let (own, his) = (agents.marks("ana"), agents.marks("bo"));

    for mark in [his[0].clone(), "1".to_owned(), format!("{}0", own[0])] {
        let (status, problem) = agents.shows_news("ana", "ana", &mark);

        assert_eq!(
            (status, &problem["reason"]),
            (400, &json!("malformed")),
            "{problem}"
        );
        let said = format!(
            "`mark` is the mark that an item of this seat's `news` carries, and `{mark}` is none of \
             this seat's now: read the seat's news again, and give back the mark of the last item \
             shown"
        );
        assert_eq!(problem["details"]["said"], json!(said));
    }
    assert_eq!(before, (agents.news("ana"), agents.news("bo")));
    assert_eq!(before.1.len(), 2);
}

/// A cursor for what came back made as a seat its author does not attend moves nothing and tells
/// nothing of that seat, whatever its mark.
///
/// Scenario: something came back to ana. Cara, who attends her own seat, reports as `agent/ana` the
/// mark of ana's last item, then a text that is no mark.
///
/// Expected behavior:
/// - each is answered `{"news":{}}`;
/// - ana's news stands as it was.
#[test]
fn a_cursor_for_news_made_as_a_seat_its_author_does_not_attend_is_answered_nothing() {
    let agents = Agents::new("news-stranger", &["ana", "bo", "cara"]);
    answered(&agents, &["status?"]);
    let before = agents.news("ana");
    let marks = agents.marks("ana");

    let answers = [marks[1].as_str(), "no mark"].map(|mark| agents.shows_news("cara", "ana", mark));

    for answer in answers {
        assert_eq!(answer, (200, json!({"news": {}})));
    }
    assert_eq!(agents.news("ana"), before);
}
