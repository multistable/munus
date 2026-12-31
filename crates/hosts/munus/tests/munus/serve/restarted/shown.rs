// SPDX-License-Identifier: Apache-2.0
//! What was shown at a seat across a stop and a restore: a stop keeps the seat's place, and a
//! restore starts every place before anything, so that no mark from before it is taken for one of
//! the seat's now.

use client::{Class, Failure};
use store::{Era, Operator};
use store_embedded::File;
use wire::{
    AgentSeat, MadeAs, News, NewsItem, Open, Read, Reason, Seen, Signal, Signalled, Text, Thing,
};

use super::restored::{Kept, Still, ran};
use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev, registration};

/// The text `text`.
fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// The items of the news of ana's seat, as she reads it.
fn news(running: &Running) -> Vec<NewsItem> {
    let seat = text("agent/ana");
    let read = Read::new(MadeAs::Seat(seat.clone()), Thing::News(seat));
    let Seen::News(news) = running.client("ana").read(&dev(), &read).unwrap() else {
        panic!("a seat's news was seen as something else");
    };
    news.items
}

/// What ana is answered to a cursor for what came back whose mark is `mark`.
fn shows(running: &Running, mark: &Text) -> Result<Signalled, Failure> {
    let news = News::new(AgentSeat::new(text("agent/ana")), mark.clone());
    running.client("ana").signal(&dev(), &Signal::News(news))
}

/// A stop keeps the place shown at a seat; a restore starts it before anything, and a mark from
/// before the restore is refused, moving nothing.
///
/// Scenario: the built program on a directory of the test's own. The owner declares `agent`, ana
/// and bo register, ana sends bo `status?`, and he takes it and answers it, so that two items came
/// back to her. She reports the first shown. The server is stopped by `SIGINT` and started again,
/// and she reads her news. It is stopped again, its store backed up and restored through its port,
/// and started: ana registers again, reads her news, reports the second item by the mark she was
/// given before the restore, then by the mark she is given now (§4.6; §9, clause 4).
///
/// Expected behavior:
/// - the first report is answered the position 1, and after the first stop the second item alone is
///   news, its mark as it was;
/// - after the restore both items are news again, each by another mark;
/// - the old mark is refused `malformed`, and the new one is answered the position 2.
#[test]
fn a_stop_keeps_the_place_shown_at_a_seat_and_a_restore_starts_it_before_anything() {
    let data = missing("munus-shown");
    let words = ["--port", "0", "--data", data.to_str().unwrap()];
    let mut first = Running::start(&words);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "bo"] {
        first.client(who).act(&dev(), &registration(who)).unwrap();
    }
    for (who, line) in [
        (
            "ana",
            r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#,
        ),
        (
            "bo",
            r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#,
        ),
        (
            "bo",
            r#"{"id":"b2","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"green"}"#,
        ),
    ] {
        first.client(who).act(&dev(), &act(line)).unwrap();
    }
    let came = news(&first);
    let kept = shows(&first, &came[0].mark).unwrap();
    assert!(first.signalled("INT").is_some(), "{}", first.err());

    let mut second = Running::start(&words);
    let after_the_stop = news(&second);
    assert!(second.signalled("INT").is_some(), "{}", second.err());
    let store = File::at(&data.join("ledger"), Still).unwrap();
    let mut backup = Kept::default();
    ran(store.open().unwrap().backup(&mut backup)).unwrap();
    ran(store.open().unwrap().restore(&mut backup, Era(1))).unwrap();
    drop(store);

    let third = Running::start(&words);
    let again =
        r#"{"id":"r-ana-again","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#;
    third.client("ana").act(&dev(), &act(again)).unwrap();
    let after_the_restore = news(&third);
    let stale = shows(&third, &came[1].mark).unwrap_err();
    let whole = shows(&third, &after_the_restore[1].mark).unwrap();

    let line = |kept: &Signalled| serde_json::to_string(kept).unwrap();
    assert_eq!(came.len(), 2);
    assert_eq!(line(&kept), r#"{"news":{"kept":"1"}}"#);
    assert_eq!(after_the_stop, came[1..]);
    let facts =
        |items: &[NewsItem]| -> Vec<Text> { items.iter().map(|item| item.fact.clone()).collect() };
    assert_eq!(facts(&after_the_restore), facts(&came));
    for (now, before) in after_the_restore.iter().zip(&came) {
        assert_ne!(now.mark, before.mark);
    }
    let Class::Refused(problem) = stale.class() else {
        panic!("{stale:?}");
    };
    assert_eq!(problem.refusal().reason(), &Open::Known(Reason::Malformed));
    assert_eq!(line(&whole), r#"{"news":{"kept":"2"}}"#);
}
