// SPDX-License-Identifier: Apache-2.0
//! What a read of a seat says it sent that is still open (`sent`): each such task in the order they
//! were opened, whatever their ids, a page at a time where the read asks for one; and a wait on a
//! seat, which says nothing of it.

use std::collections::BTreeMap;

use kernel::shape::rules::Bound;
use munus_machine::{Admission, Awaited, BLOCK, Case, Failed, Standing, Worded};
use serde_json::{Value, json};

use super::held;
use super::paged::tasks;
use crate::journey::spoken::moved::lands;
use crate::journey::spoken::{act, who};
use crate::moving::Point;
use crate::showing::landed;
use crate::space::{
    World, agent, answered, declare, lines, made, name, principal, register, send, take,
};

/// What `by` reads of its own seat with `page`, the read's `first` and `after`, where it sees it.
pub(super) fn own_seat(world: &World, by: &str, page: &Value) -> Result<Value, Failed> {
    Ok(own_seat_if_seen(world, by, page)?.unwrap())
}

/// What `by` reads of its own seat with `page`, as [`own_seat`]; none where it sees nothing there.
fn own_seat_if_seen(world: &World, by: &str, page: &Value) -> Result<Option<Value>, Failed> {
    let seat = format!("agent/{by}");
    let mut read = json!({ "as": { "seat": seat }, "of": { "seat": seat } });
    for (key, value) in page.as_object().unwrap() {
        read[key] = value.clone();
    }
    let read = serde_json::from_value(read).unwrap();
    let seen = answered(world.machine.viewed(&who(by), &read))?;
    Ok(seen.map(|seen| serde_json::to_value(&seen).unwrap()["seat"].take()))
}

/// The act `word` of `declared` as `agent/<seat>` under the id `id`, as the wire writes it; a send
/// says its own id.
fn line(seat: &str, id: &str, word: &str, declared: &str) -> String {
    let content = match word {
        "send" => format!(r#","content":"{id}""#),
        _ => String::new(),
    };
    format!(
        r#"{{"id":"{id}","act":"{word}","as":{{"seat":"agent/{seat}"}},"declared":[{declared}]{content}}}"#
    )
}

/// The ids of the tasks `page` names in its `sent`.
fn ids(page: &Value) -> Vec<&str> {
    let sent = page["sent"].as_array().unwrap().iter();
    sent.map(|task| task["id"].as_str().unwrap()).collect()
}

/// The space where ana sent bo three tasks in one second, the second of them through another machine
/// on the same store, whose ids begin past the first machine's: `task-1`, then `task-65`, then
/// `task-2`.
fn by_two_machines(name: &str) -> World {
    let mut world = held::sent(name, 1);
    let other = made(
        "ana",
        Some(agent("ana")),
        "elsewhere",
        send(agent("bo"), "by another machine"),
    );
    let sent = answered((world.another()).admit(&principal("ana"), &other, b"content"));
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "the last")));
    world
}

/// A read of a seat names each open task the seat sent, in the order they were opened, with the seat
/// it is addressed to, where it stands and when it was opened; one that ended is not named, and
/// neither is one the seat was sent.
///
/// Scenario: ana sent bo ten tasks in one second; bo took `task-2`, and took and answered `task-3`;
/// each reads their own seat.
///
/// Expected behavior:
/// - ana's names nine: `task-1`, `task-2`, then `task-4` to `task-10`, the tenth last;
/// - its first is to `agent/bo`, `waiting` and opened at 0, and its second is `taken`;
/// - bo's names none.
#[test]
fn a_seat_read_names_the_open_tasks_it_sent_in_the_order_they_were_opened() {
    let mut world = held::sent("own-sent", 10);
    for task in ["task-2", "task-3"] {
        landed(world.act("bo", Some(agent("bo")), take(task)));
    }
    held::made(&world, "bo", "b1", "answer", r#"["task","task-3"]"#);

    let ana = own_seat(&world, "ana", &json!({})).unwrap();
    let bo = own_seat(&world, "bo", &json!({})).unwrap();

    let open: Vec<String> = ([1, 2].into_iter().chain(4..=10))
        .map(|nth| format!("task-{nth}"))
        .collect();
    assert_eq!(ids(&ana), open);
    assert_eq!(
        ana["sent"][0],
        json!({ "id": "task-1", "to": "agent/bo", "position": "waiting", "opened_at": "0" })
    );
    assert_eq!(ana["sent"][1]["position"], "taken");
    assert_eq!(bo["sent"], json!([]));
}

/// The standing lines of [`lines`], and a cap of `unattended` tasks at a seat that nobody took.
pub(super) fn capped(unattended: u32) -> Vec<Standing> {
    let caps = Standing::defaults().into_iter().filter_map(|mut standing| {
        if standing.guard == name("unattended") {
            standing.line.bound = Bound::Count(unattended);
            return Some(standing);
        }
        (standing.guard == name("gated")).then_some(standing)
    });
    lines().into_iter().chain(caps).collect()
}

/// Each open task a seat sent is named where it stands and when it was opened, whatever its
/// position, and none of them again on a page that goes on for another list alone.
///
/// Scenario: a cap of seven unattended tasks at a seat, which dan's seven fill at `agent/cy`; ana
/// sends bo five tasks, at 10, 20 and so on to 50, then one to `agent/cy` at 60. Bo gives the first
/// back twelve times, reports on the second, asks a question on the third and takes the fourth. Then
/// he sends ana seven tasks. She reads her seat with `first` 6, and on from its `more`.
///
/// Expected behavior:
/// - the first page names the six in the order sent, each with its own time and seat: `set_aside`,
///   `working`, `input_required`, `taken`, `waiting` and `gated`; and six of the seven that wait;
/// - the next names the seventh that waits, and nothing sent.
#[test]
fn a_task_sent_is_named_at_each_position_with_its_time_and_not_again_on_the_next_page() {
    let mut world = World::new("own-sent-positions", capped(7));
    landed(world.act("owner", None, declare()));
    for who in ["bo", "ana", "dan"] {
        landed(world.act(who, None, register(who)));
    }
    let sends = |by: &str, id: &str, to: &str| {
        lands(
            &world,
            by,
            &line(by, id, "send", &format!(r#""agent/{to}""#)),
        );
    };
    for nth in 1..=7 {
        sends("dan", &format!("d{nth}"), "cy");
    }
    for (nth, to) in (1..).zip(["bo", "bo", "bo", "bo", "bo", "cy"]) {
        world.at(nth * 10);
        sends("ana", &format!("a{nth}"), to);
    }
    let bo = |id: &str, word: &str, task: &str| {
        lands(
            &world,
            "bo",
            &line("bo", id, word, &format!(r#"["task","{task}"]"#)),
        );
    };
    for nth in 1..=12 {
        bo(&format!("t{nth}"), "take", "task-8");
        bo(&format!("g{nth}"), "release", "task-8");
    }
    for task in ["task-9", "task-10", "task-11"] {
        bo(task, "take", task);
    }
    bo("r1", "report", "task-9");
    let asked = r#""agent/ana",["about",["task","task-10"]],["reply_by","5000"]"#;
    lands(&world, "bo", &line("bo", "q1", "send", asked));
    for nth in 1..=7 {
        sends("bo", &format!("b{nth}"), "ana");
    }

    let page = own_seat(&world, "ana", &json!({ "first": 6 })).unwrap();
    let after = json!({ "first": 6, "after": page["more"] });
    let next = own_seat(&world, "ana", &after).unwrap();

    let sent = json!([
        { "id": "task-8", "to": "agent/bo", "position": "set_aside", "opened_at": "10" },
        { "id": "task-9", "to": "agent/bo", "position": "working", "opened_at": "20" },
        { "id": "task-10", "to": "agent/bo", "position": "input_required", "opened_at": "30" },
        { "id": "task-11", "to": "agent/bo", "position": "taken", "opened_at": "40" },
        { "id": "task-12", "to": "agent/bo", "position": "waiting", "opened_at": "50" },
        { "id": "task-13", "to": "agent/cy", "position": "gated", "opened_at": "60" },
    ]);
    assert_eq!((&page["sent"], &page["waiting"]), (&sent, &tasks(15, 20)));
    assert_eq!(
        (&next["sent"], &next["waiting"]),
        (&json!([]), &tasks(21, 21))
    );
    assert_eq!(next.get("more"), None);
}

/// What a seat sent is read a page at a time in the order it was opened, each task once, where
/// that is not the order of the ids.
///
/// Scenario: two machines on one store make their ids in blocks apart; ana sent bo three tasks in
/// one second, by the one machine, the other, and the first again; she reads her seat whole, then
/// with `first` 1, on to the end.
///
/// Expected behavior:
/// - whole, it names `task-1`, the first id of the other machine's block, then `task-2`, and carries
///   no `more`;
/// - the pages name one each, and joined they are the whole;
/// - the last carries no `more`.
#[test]
fn what_a_seat_sent_is_read_a_page_at_a_time_in_the_order_opened_whatever_the_ids() {
    let world = by_two_machines("own-sent-paged");

    let whole = own_seat(&world, "ana", &json!({})).unwrap();
    let mut pages = vec![own_seat(&world, "ana", &json!({ "first": 1 })).unwrap()];
    while let Some(more) = pages.last().unwrap().get("more").cloned() {
        pages.push(own_seat(&world, "ana", &json!({ "first": 1, "after": more })).unwrap());
    }

    let elsewhere = format!("task-{}", BLOCK + 1);
    assert_eq!(ids(&whole), ["task-1", elsewhere.as_str(), "task-2"]);
    assert_eq!(whole.get("more"), None);
    let each_page: Vec<Vec<&str>> = pages.iter().map(ids).collect();
    assert_eq!(each_page, [["task-1"], [elsewhere.as_str()], ["task-2"]]);
}

/// An `after` that is not, to the byte, a `more` of the read is refused, where its place in `sent` is
/// written another way too.
///
/// Scenario: ana sent bo three tasks, and read her seat with `first` 1; she reads on from its `more`
/// with its last number gone, with one number more, and with a zero before its last number.
///
/// Expected behavior:
/// - each is refused in the case of a form, worded `malformed`, its words naming `after`.
#[test]
fn an_after_whose_place_in_sent_is_written_another_way_is_refused() {
    let world = by_two_machines("own-sent-after");
    let page = own_seat(&world, "ana", &json!({ "first": 1 })).unwrap();
    let more = page["more"].as_str().unwrap();
    let (short, last) = more.rsplit_once('-').unwrap();

    for after in [
        short.to_owned(),
        format!("{more}-1"),
        format!("{short}-0{last}"),
    ] {
        let read = own_seat(&world, "ana", &json!({ "first": 1, "after": after }));
        let Err(Failed::Refuses(refuses)) = read else {
            panic!("{after}: {read:?}");
        };
        let form = (Case::Form, Worded::Malformed);
        assert_eq!((refuses.case, refuses.worded), form, "{after}");
        assert!(refuses.words.contains("`after`"), "{after}");
    }
}

/// One whose registration ends while it reads its seat is never told what the seat's next holder
/// sent, whenever the end comes in: it is told what the seat sent while it held it, or it sees
/// nothing, as one whose read begins a moment later does.
///
/// Scenario: ana sent bo `task-1`, which is open; she reads her seat while, through another machine
/// on the same store, she releases it, and cy takes it and sends `agent/dan` a task as that seat. The
/// three acts are armed to come in before the first read of the store that the seat's read makes,
/// then, in a space of its own, before the second, and so on, until the read ends before they do.
///
/// Expected behavior:
/// - each read names `task-1` alone as sent, or sees nothing;
/// - some see nothing, and some are told of `task-1` though the acts came in.
#[test]
fn a_reader_whose_registration_ends_as_it_reads_is_not_told_what_the_next_holder_sent() {
    let acts = [
        ("ana", "release", r#"["hold","hold-2"]"#),
        ("cy", "take", r#""agent/ana""#),
        ("cy", "send", r#""agent/dan""#),
    ]
    .map(|(by, word, declared)| {
        let id = format!("{by}-{word}");
        (who(by), act(&line("ana", &id, word, declared)))
    });
    let mut told = Vec::new();
    for before in 0.. {
        let mut world = held::sent(&format!("own-sent-raced-{before}"), 1);
        landed(world.act("dan", None, register("dan")));
        let (other, (came, ended)) = (world.another(), std::sync::mpsc::channel());
        let acts = acts.clone();
        world.machine.store().arm(Point::Read(before), move || {
            let made =
                acts.map(|(by, act)| answered(other.act(&by, &BTreeMap::new(), &act)).is_ok());
            came.send(made).unwrap();
        });
        let seen = own_seat_if_seen(&world, "ana", &json!({})).unwrap();
        let Ok(made) = ended.try_recv() else {
            break;
        };
        assert_eq!(made, [true; 3], "{before}");
        told.push(seen.map(|seat| seat["sent"].to_string()));
    }

    let own = r#"[{"id":"task-1","to":"agent/bo","position":"waiting","opened_at":"0"}]"#;
    let mut ways: Vec<Option<&str>> = told.iter().map(Option::as_deref).collect();
    ways.sort_unstable();
    ways.dedup();
    assert_eq!(ways, [None, Some(own)], "{told:?}");
}

/// A wait on a seat says nothing of what the seat sent: the field is left out, and not empty.
///
/// Scenario: ana sent bo one task, which is open; she waits on her own seat for no time, where
/// nothing waits.
///
/// Expected behavior:
/// - the answer is `not_ended`, and the seat it holds has no `sent`.
#[test]
fn a_wait_on_a_seat_leaves_out_what_it_sent() {
    let world = held::sent("own-sent-waited", 1);
    let read = json!({ "as": { "seat": "agent/ana" }, "of": { "seat": "agent/ana" } });
    let read = serde_json::from_value(read).unwrap();

    let waited = answered(world.machine.waited(&who("ana"), &read, Some(0))).unwrap();

    let Awaited::Answered(waited) = waited else {
        panic!("{waited:?}");
    };
    let seat = json!({ "unattended": "0", "gated": "0", "waiting": [], "held": [] });
    assert_eq!(
        serde_json::to_value(&waited).unwrap(),
        json!({ "waited": "not_ended", "seen": [{ "seat": seat }] })
    );
}
