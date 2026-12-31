// SPDX-License-Identifier: Apache-2.0
//! A seat's news on the wire: what each item says beside its word, its fact and its mark, in the
//! examples that every language reads as valid; and that a client of the version before it was
//! added still reads each shape it enters.

use munus_wire::{NewsItem, Seen, Text};
use serde_json::json;

use super::SEEN_VALID;
use crate::compat::breaks;
use crate::derived;
use crate::fixtures::written_back;
use crate::shapes::spelt;

/// The fields of `item` that only some items have, in the order written, each by its name: what a
/// joined message and a task's ending say.
fn said(item: &NewsItem) -> Vec<(&'static str, String)> {
    let text = |field: &Option<Text>| field.as_ref().map(|text| text.as_str().to_owned());
    let fields = [
        ("about", text(&item.about)),
        ("from", text(&item.from)),
        ("to", text(&item.to)),
        ("ending", item.ending.as_ref().map(spelt)),
        ("detail", item.detail.as_ref().map(spelt)),
        ("message", text(&item.message)),
        ("answer", text(&item.answer)),
    ];
    (fields.into_iter())
        .filter_map(|(name, value)| value.map(|value| (name, value)))
        .collect()
}

/// Each item of a seat's news says its word, its fact and its mark, a joined message the task it
/// joined, and a task's ending how the task ended, between whom, by its messages; every other
/// nothing more.
///
/// Scenario: the seats' news among the valid examples of what is seen: a page cut at `m4` of a
/// message that joined `t1`, the ending of `t1` by that answer, and a task set aside; what stands
/// of a task that was canceled, and of a word this version does not know; and none (§4.6; §13, the
/// read `{news}`).
///
/// Expected behavior:
/// - the first says the joined message's `about` alone; the ending's seats, `completed` by
///   `answer`, its first message and the answer; and nothing more of the task set aside;
/// - the canceled task's ending has no `detail` and no `answer`, and the later word says nothing
///   more;
/// - the third holds no item;
/// - each item has its mark, in the order served.
#[test]
fn every_item_of_a_seat_s_news_says_what_came_back() {
    let seen: Vec<Seen> = written_back(SEEN_VALID).unwrap();
    let news: Vec<Vec<NewsItem>> = (seen.into_iter())
        .filter_map(|seen| {
            if let Seen::News(news) = seen {
                Some(news.items)
            } else {
                None
            }
        })
        .collect();

    let ids: Vec<Vec<[String; 3]>> = (news.iter())
        .map(|items| {
            (items.iter())
                .map(|item| {
                    let [fact, mark] =
                        [&item.fact, &item.mark].map(|text| text.as_str().to_owned());
                    [spelt(&item.word), fact, mark]
                })
                .collect()
        })
        .collect();
    let said: Vec<Vec<_>> = (news.iter())
        .map(|items| items.iter().map(said).collect())
        .collect();

    let of = |ids: &[[&str; 3]]| -> Vec<[String; 3]> {
        ids.iter().map(|id| id.map(str::to_owned)).collect()
    };
    let says = |fields: &[(&'static str, &str)]| -> Vec<(&'static str, String)> {
        (fields.iter())
            .map(|(name, value)| (*name, (*value).to_owned()))
            .collect()
    };
    assert_eq!(
        ids,
        [
            of(&[
                ["joined", "m2", "n1"],
                ["ending", "t1", "n2"],
                ["aside", "t3", "n4"]
            ]),
            of(&[["ending", "t2", "n5"], ["a_later_word", "g1", "n6"]]),
            Vec::new()
        ]
    );
    let (ana, bo) = (("from", "agent/ana"), ("to", "agent/bo"));
    let answered = [
        ana,
        bo,
        ("ending", "completed"),
        ("detail", "answer"),
        ("message", "m1"),
        ("answer", "m2"),
    ];
    let canceled = [ana, bo, ("ending", "canceled"), ("message", "m3")];
    assert_eq!(
        said,
        [
            vec![says(&[("about", "t1")]), says(&answered), Vec::new()],
            vec![says(&canceled), Vec::new()],
            Vec::new()
        ]
    );
}

/// A seat's news enters each shape that names it as no break, and a client of the version before
/// reads it as what it does not know.
///
/// Scenario: the schemas that the types of a signal, of what one is answered with, of a read's
/// thing and of what is seen derive, each against itself with the member `news` taken out and its
/// key left out of the catch-all, and with the task a cursor counts for left out, as a client of
/// the version before reads them (§4.6; §13, the read `{news}`).
///
/// Expected behavior:
/// - each schema before against the derived one: no break;
/// - each version before's catch-all admits the key `news`.
#[test]
fn a_seat_s_news_enters_each_shape_that_names_it_as_no_break() {
    let shapes: [(&str, &[&str]); 4] = [
        ("signal", &[]),
        ("signalled", &[]),
        ("read", &["$defs", "Thing"]),
        ("seen", &[]),
    ];

    for (name, sum) in shapes {
        let derived = derived::schema(name).unwrap();
        let mut before = derived.clone();
        let at = sum.iter().fold(&mut before, |value, key| &mut value[*key]);
        let members = at["anyOf"][0]["oneOf"].as_array_mut().unwrap();
        let held = members.len();
        members.retain(|member| member["required"] != json!(["news"]));
        assert_eq!(members.len() + 1, held, "{name}");
        let known = at["anyOf"][1]["propertyNames"]["not"]["enum"]
            .as_array_mut()
            .unwrap();
        known.retain(|key| key != "news");
        let left = at["anyOf"][1]["propertyNames"]["not"]["enum"].clone();
        if name == "signalled" {
            let kept = before["$defs"]["CursorKept"]["properties"].as_object_mut();
            assert!(kept.unwrap().remove("task").is_some());
        }

        assert_eq!(breaks(&before, &derived), Vec::<String>::new(), "{name}");
        assert!(!left.as_array().unwrap().contains(&json!("news")), "{name}");
    }
}
