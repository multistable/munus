// SPDX-License-Identifier: Apache-2.0
//! A read that asks for a page (`first`, `after`): at most `first` items of each of its lists, with
//! `more` where one was cut, from which the next page goes on; an `after` that is no `more` of the
//! same read, refused; and a read that asks for none, answered each list whole.

use munus_machine::{Case, Failed, Worded};
use serde_json::{Value, json};

use super::held::sent;
use crate::journey::spoken::who;
use crate::showing::landed;
use crate::space::{World, agent, answered, take};

/// What bo reads of `of`, his own seat or its head, with `page`, the read's `first` and `after`.
pub fn paged(world: &World, of: &str, page: &Value) -> Result<Value, Failed> {
    let mut read = json!({ "as": { "seat": "agent/bo" }, "of": { of: "agent/bo" } });
    for (key, value) in page.as_object().unwrap() {
        read[key] = value.clone();
    }
    let read = serde_json::from_value(read).unwrap();
    let seen = answered(world.machine.viewed(&who("bo"), &read))?.unwrap();
    Ok(serde_json::to_value(&seen).unwrap()[of].take())
}

/// The ids of the tasks `from` to `to`, in the order of their numbers.
pub fn tasks(from: usize, to: usize) -> Value {
    (from..=to).map(|nth| format!("task-{nth}")).collect()
}

/// A read of a seat that gives `first` holds at most that many of what waits, and is read on from
/// its `more` to the end, where it carries none.
///
/// Scenario: ana sent bo 101 tasks; he reads his seat with `first` 100, then on from its `more`;
/// then he takes `task-1`, and reads with `first` 100 again.
///
/// Expected behavior:
/// - the first page holds `task-1` to `task-100`, and carries `more`;
/// - the second holds `task-101` alone, and carries none;
/// - with exactly 100 waiting, one page holds them all, and carries none.
#[test]
fn a_read_of_a_seat_holds_first_of_what_waits_and_is_read_on_from_its_more() {
    let mut world = sent("paged-seat", 101);

    let page = paged(&world, "seat", &json!({ "first": 100 })).unwrap();
    let more = page["more"].clone();
    let rest = paged(&world, "seat", &json!({ "first": 100, "after": more })).unwrap();
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let whole = paged(&world, "seat", &json!({ "first": 100 })).unwrap();

    assert_eq!(page["waiting"], tasks(1, 100));
    assert!(page["more"].is_string(), "{page}");
    assert_eq!(rest["waiting"], tasks(101, 101));
    assert_eq!(whole["waiting"], tasks(2, 101));
    assert_eq!((rest.get("more"), whole.get("more")), (None, None));
}

/// Each list of a seat is cut and read on for itself: one the page did not cut is empty on the
/// next, and a page may give another `first`, or none.
///
/// Scenario: ana sent bo nine tasks, and he took the first four; he reads his seat with `first` 3,
/// on from there with `first` 1, and on from that with no `first`; then with `first` 4, and on
/// from there.
///
/// Expected behavior:
/// - with 3: `task-5` to `task-7` wait and `task-1` to `task-3` are held; then `task-8` waits and
///   `task-4` is held; then `task-9` waits, and none is held, that list not cut before;
/// - with 4: the four held, all of them, and `task-5` to `task-8`; then `task-9` waits, and none
///   is held.
#[test]
fn each_list_of_a_seat_is_read_on_from_where_it_was_cut() {
    let mut world = sent("paged-lists", 9);
    for nth in 1..=4 {
        landed(world.act("bo", Some(agent("bo")), take(&format!("task-{nth}"))));
    }
    let lists = |page: &Value| (page["waiting"].clone(), page["held"].clone());

    let one = paged(&world, "seat", &json!({ "first": 3 })).unwrap();
    let two = paged(
        &world,
        "seat",
        &json!({ "first": 1, "after": one["more"].clone() }),
    )
    .unwrap();
    let three = paged(&world, "seat", &json!({ "after": two["more"].clone() })).unwrap();
    let four = paged(&world, "seat", &json!({ "first": 4 })).unwrap();
    let five = paged(&world, "seat", &json!({ "after": four["more"].clone() })).unwrap();

    assert_eq!(lists(&one), (tasks(5, 7), tasks(1, 3)));
    assert_eq!(lists(&two), (tasks(8, 8), tasks(4, 4)));
    assert_eq!(lists(&three), (tasks(9, 9), json!([])));
    assert_eq!(lists(&four), (tasks(5, 8), tasks(1, 4)));
    assert_eq!(lists(&five), (tasks(9, 9), json!([])));
    assert_eq!((three.get("more"), five.get("more")), (None, None));
}

/// A read of a head that gives `first` holds at most that many of the things served, and is read
/// on from its `more`, each thing once and in the order served.
///
/// Scenario: ana sent bo five tasks; he reads his seat's head whole, then with `first` 2, on to
/// the end.
///
/// Expected behavior:
/// - the pages hold two, two and one, which joined are the whole;
/// - the last carries no `more`.
#[test]
fn a_read_of_a_head_is_read_on_to_its_end_each_thing_once() {
    let world = sent("paged-head", 5);

    let whole = paged(&world, "head", &json!({})).unwrap();
    let mut pages = vec![paged(&world, "head", &json!({ "first": 2 })).unwrap()];
    while let Some(more) = pages.last().unwrap().get("more").cloned() {
        pages.push(paged(&world, "head", &json!({ "first": 2, "after": more })).unwrap());
    }

    let items = |page: &Value| page["items"].as_array().unwrap().clone();
    let counts: Vec<usize> = pages.iter().map(|page| items(page).len()).collect();
    assert_eq!(counts, [2, 2, 1]);
    assert_eq!(
        Value::from(pages.iter().flat_map(items).collect::<Vec<_>>()),
        whole["items"]
    );
}

/// A read that gives no `first` is answered each list whole, with no `more`, however long the
/// list.
///
/// Scenario: ana sent bo 300 tasks; he took the first hundred and one, and reads his seat and its
/// head with neither `first` nor `after`.
///
/// Expected behavior:
/// - the seat reads its two counts, each task that waits in `waiting`, each held in `held`, and
///   `sent` empty, as he sent none; the head reads `items` alone, a thing for each task.
#[test]
fn a_read_that_gives_no_first_is_answered_each_list_whole() {
    let mut world = sent("unpaged", 300);
    for nth in 1..=101 {
        landed(world.act("bo", Some(agent("bo")), take(&format!("task-{nth}"))));
    }

    let seat = paged(&world, "seat", &json!({})).unwrap();
    let head = paged(&world, "head", &json!({})).unwrap();

    let whole = json!({
        "unattended": "300", "gated": "0", "waiting": tasks(102, 300), "held": tasks(1, 101),
        "sent": []
    });
    assert_eq!(seat.to_string(), whole.to_string());
    let served: Vec<Value> = (1..=300)
        .map(|nth| json!({ "word": "task", "fact": format!("task-{nth}") }))
        .collect();
    assert_eq!(head.to_string(), json!({ "items": served }).to_string());
}

/// An `after` that does not read as a `more` of the same read is refused as `malformed`, in words
/// that name it, and reads nothing.
///
/// Scenario: ana sent bo three tasks; he reads his seat and its head with `first` 1, and gives each
/// an `after`: the other's `more`; its own cut short by one character, with a zero before its place,
/// in capitals, and with its list named twice; and a word.
///
/// Expected behavior:
/// - each is refused in the case of a form, worded `malformed`, its words naming `after`.
#[test]
fn an_after_that_is_no_more_of_the_same_read_is_refused_malformed() {
    let world = sent("paged-wrong", 3);
    let more = |of: &str| {
        let page = paged(&world, of, &json!({ "first": 1 })).unwrap();
        page["more"].as_str().unwrap_or_default().to_owned()
    };
    let (seat, head) = (more("seat"), more("head"));
    let (_, place) = seat.split_once('.').unwrap_or_default();
    let twice = format!("{seat}.{place}");
    let mut short = seat.clone();
    short.pop();

    for (of, after) in [
        ("seat", head),
        ("head", seat.clone()),
        ("seat", short),
        ("seat", seat.replace(".w", ".w0")),
        ("seat", seat.to_uppercase()),
        ("seat", twice),
        ("seat", "task-1".to_owned()),
    ] {
        let after = if after.is_empty() {
            "none".to_owned()
        } else {
            after
        };
        let came = paged(&world, of, &json!({ "after": after }));
        let Err(Failed::Refuses(refuses)) = came else {
            panic!("{of} after {after}: {came:?}");
        };
        assert_eq!(
            (refuses.case, refuses.worded),
            (Case::Form, Worded::Malformed)
        );
        assert!(refuses.words.contains("`after`"), "{}", refuses.words);
    }
}
