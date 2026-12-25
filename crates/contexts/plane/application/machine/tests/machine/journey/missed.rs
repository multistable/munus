// SPDX-License-Identifier: Apache-2.0
//! What the kernel's lookup met where a check refuses it, as the machine says it: a check that
//! refuses, in the case of what was met and the kernel's words; how the wire words it for the act
//! it stopped, by the registry's reason or as not built; and that a machine tells its host of a
//! store put back alone, never of any other failure.

use kernel::acts::{Answering, Asking, Assigned, Canceling, Made, Stated, Taking};
use kernel::saying::amend::Amend;
use kernel::saying::ask::{Addition, Answer, Member};
use kernel::saying::send::{Send, Topic};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kernel::shape::ledger::{Id, Revision, Time};
use kernel::shape::parties::Capacity;
use kernel::shape::seats::Seat;
use munus_machine::{Admission, Case, Failed, Refuses, Worded};
use store::{Advance, Count, Error};
use store_suite::Point;
use wire::Refusal;

use super::spoken::spoken;
use crate::space::{
    World, agent, answered, declare, lines, made, name, principal, register, send, space, take,
};

/// An id.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The machine's stop in `case`, in the kernel's `words`.
fn refused(case: Case, words: &str) -> Failed {
    Failed::Refuses(Refuses::new(case, words.to_owned()))
}

/// The machine's stop in `case`, in `words`, worded `worded`.
fn worded(case: Case, words: &str, worded: Worded) -> Failed {
    Failed::Refuses(Refuses {
        case,
        words: words.to_owned(),
        worded,
    })
}

/// The kernel's words for an act on a task that does not exist.
const NO_TASK: &str = "an act on a task that does not exist";

/// A space `name` that declares `agent`, where `bo` and `ana` took their seats.
fn seated(name: &str) -> World {
    let mut world = World::new(name, lines());
    for (who, act) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(world.act(who, None, act).is_ok());
    }
    world
}

/// Each act through the wire on a task that does not exist, and each in a form its field does not
/// take or made as `owner` where a seat must make it, is answered by the reason the act owes, the
/// same whether or not the id names a task, and writes nothing.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats. Through the
/// wire, on `task-9`, which no task has: bo's take, answer, report, completion report, refuse and
/// release; ana's cancel, and the owner's cancel as `owner`. Then bo's send as `bo`, and one to
/// `ana`, neither a seat written `<role>/<key>`; the owner's limit that sets `hops` at `many`; and
/// the owner's take of `agent/bo` (§3.3, §4.4, §8.1).
///
/// Expected behavior:
/// - the take is worded `not_holder`; the answer, the reports, the refuse and the release
///   `not_custodian`; both cancels `not_owed`, each in the case `Task`, in the kernel's words;
/// - the two seats and the line are worded `malformed`, in words that say where the call gives
///   each: `as`, `declared`, and the line `hops` in `limit`;
/// - the owner's take is worded `not_holder`, in the case `Owner`;
/// - the ledger reads as before them.
#[test]
fn each_act_on_a_task_that_does_not_exist_is_worded_by_the_reason_it_owes() {
    let world = seated("worded");
    let before = world.ledger();
    let on_task = |id: &str, act: &str, extra: &str| {
        format!(
            r#"{{"id":"{id}","act":"{act}","as":{{"seat":"agent/bo"}},"declared":[{extra}["task","task-9"]],"content":"x"}}"#
        )
    };
    let task = |reason: Refusal| worded(Case::Task, NO_TASK, Worded::Refused(Box::new(reason)));
    let form = |words: &str| worded(Case::Form, words, Worded::Malformed);
    let lines = [
        ("bo", r#"{"id":"w1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-9"]]}"#.to_owned(), task(Refusal::not_holder())),
        ("bo", on_task("w2", "answer", ""), task(Refusal::not_custodian())),
        ("bo", on_task("w3", "report", ""), task(Refusal::not_custodian())),
        ("bo", on_task("w4", "report", r#""completion","#), task(Refusal::not_custodian())),
        ("bo", r#"{"id":"w5","act":"refuse","as":{"seat":"agent/bo"},"declared":[["task","task-9"]]}"#.to_owned(), task(Refusal::not_custodian())),
        ("bo", r#"{"id":"w6","act":"release","as":{"seat":"agent/bo"},"declared":[["task","task-9"]]}"#.to_owned(), task(Refusal::not_custodian())),
        ("ana", r#"{"id":"w7","act":"cancel","as":{"seat":"agent/ana"},"declared":[["task","task-9"]]}"#.to_owned(), task(Refusal::not_owed())),
        ("owner", r#"{"id":"w8","act":"cancel","as":"owner","declared":[["task","task-9"]]}"#.to_owned(), task(Refusal::not_owed())),
        ("bo", r#"{"id":"w9","act":"send","as":{"seat":"bo"},"declared":["agent/ana"],"content":"hi"}"#.to_owned(), form("a seat in `as` is written `<role>/<key>`, which `bo` is not")),
        ("bo", r#"{"id":"w10","act":"send","as":{"seat":"agent/bo"},"declared":["ana"],"content":"hi"}"#.to_owned(), form("a seat in `declared` is written `<role>/<key>`, which `ana` is not")),
        ("owner", r#"{"id":"w11","act":"rule","as":"owner","declared":[["limit",[["hops","many"]]]]}"#.to_owned(), form("the line `hops` in `limit` takes a count, as `20`, which `many` is not")),
        ("owner", r#"{"id":"w12","act":"take","as":"owner","declared":["agent/bo"]}"#.to_owned(), worded(Case::Owner, r#"a take of a seat is made as the seat it takes, `{"seat":"<role>/<key>"}`, never as `owner`"#, Worded::Refused(Box::new(Refusal::not_holder())))),
    ];

    for (by, line, expected) in lines {
        assert_eq!(
            spoken(&world, by, &line).map(|_| ()),
            Err(expected),
            "{line}"
        );
    }
    assert_eq!(world.ledger(), before);
}

/// Returns how the machine words the kernel's stop of `stated`, made by `who` as `seat`, in
/// `world`: the stop, worded for its act, as a call through the wire would be.
fn worded_for(world: &mut World, who: &str, seat: Option<Seat>, stated: &Stated) -> Failed {
    match world.act(who, seat, stated.clone()) {
        Err(Failed::Refuses(refuses)) => Failed::Refuses(refuses.of(Some(stated))),
        other => panic!("a check that refuses was expected: {other:?}"),
    }
}

/// The acts that the wire does not read yet, each on a fact that does not exist, are worded for
/// the act as a call would be: an addition to a set, an answer of a set and a message about a fact
/// no message is about, by their reasons; an amend, a take of an amendment and a cancel of a set or
/// of a message, as not built.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats. As the kernel's
/// acts, each stop worded for its act: ana's addition of `agent/bo` to `set-9` and her answer of
/// `set-9`, which no set has; her send about `hold-1`, bo's registration; her amend of `task-9`,
/// and the owner's as `owner`; bo's take of the amendment offered of `task-9`; ana's cancels of
/// `set-9` and of `message-9`, and the owner's of `message-9` as `owner` (§4.3, §4.7, §8.1).
///
/// Expected behavior:
/// - the addition is worded `no_such_fact`, the answer `not_custodian`, each in the case `Set`;
/// - the send is worded `no_such_fact`, in the case `Thread`;
/// - the amends and the take of the amendment are worded as not built, in the case `Task`; the
///   cancel of the set, in the case `Set`; the cancels of the message, in the case `Message`;
/// - the ledger reads as before them.
#[test]
fn each_act_the_wire_does_not_read_yet_is_worded_for_its_act() {
    let mut world = seated("worded-kernel");
    let before = world.ledger();
    let addition = Stated::Ask(Asking::Addition(Addition {
        set: id("set-9"),
        members: vec![Member::Seat(agent("bo"))],
    }));
    let answer = Stated::Answer(Answering::Set(Answer {
        set: id("set-9"),
        kind: name("answer"),
    }));
    let Stated::Send(sent) = send(agent("bo"), "about your hold") else {
        panic!("a send");
    };
    let about = Stated::Send(Send {
        about: Some(Topic::Fact(id("hold-1"))),
        ..sent
    });
    let amend = || {
        Stated::Amend(Amend {
            task: id("task-9"),
            deadline: Time(7200),
        })
    };
    let of_a_set = || Stated::Cancel(Canceling::Set(id("set-9")));
    let of_a_message = || Stated::Cancel(Canceling::Message(id("message-9")));
    let ana = || Some(agent("ana"));

    let came = [
        worded_for(&mut world, "ana", ana(), &addition),
        worded_for(&mut world, "ana", ana(), &answer),
        worded_for(&mut world, "ana", ana(), &about),
        worded_for(&mut world, "ana", ana(), &amend()),
        worded_for(&mut world, "owner", None, &amend()),
        worded_for(
            &mut world,
            "bo",
            Some(agent("bo")),
            &Stated::Take(Taking::Amendment(id("task-9"))),
        ),
        worded_for(&mut world, "ana", ana(), &of_a_set()),
        worded_for(&mut world, "ana", ana(), &of_a_message()),
        worded_for(&mut world, "owner", None, &of_a_message()),
    ];

    let no_set = "an act on a set that does not exist";
    let no_message = "an act on a message that does not exist";
    assert_eq!(
        came,
        [
            worded(
                Case::Set,
                no_set,
                Worded::Refused(Box::new(Refusal::no_such_fact()))
            ),
            worded(
                Case::Set,
                no_set,
                Worded::Refused(Box::new(Refusal::not_custodian()))
            ),
            worded(
                Case::Thread,
                "a message about a fact that is no task, set or message",
                Worded::Refused(Box::new(Refusal::no_such_fact()))
            ),
            refused(Case::Task, NO_TASK),
            refused(Case::Task, NO_TASK),
            refused(Case::Task, NO_TASK),
            refused(Case::Set, no_set),
            refused(Case::Message, no_message),
            refused(Case::Message, no_message),
        ]
    );
    assert_eq!(world.ledger(), before);
}

/// Where the kernel answers an act on a task that does not exist before it meets the stop, it
/// answers the reason the stop is worded by, so that a call meets one answer either way: a redrive
/// of it, and a send about it, are refused `no_such_fact`.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats; through the
/// wire, ana's `assign` of `task-9`, which no task has, and her send to `agent/bo` about it (§4.3,
/// §4.5, §8.1).
///
/// Expected behavior:
/// - each is refused `no_such_fact`, by no guard;
/// - the stop of each act, were it met, is worded `no_such_fact` too.
#[test]
fn a_redrive_of_a_task_that_does_not_exist_and_a_send_about_it_are_answered_one_way() {
    let world = seated("worded-redrive");
    let redrive =
        r#"{"id":"r1","act":"assign","as":{"seat":"agent/ana"},"declared":[["task","task-9"]]}"#;
    let about = r#"{"id":"r2","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo",["about",["task","task-9"]]],"content":"hi"}"#;
    let Stated::Send(sent) = send(agent("bo"), "hi") else {
        panic!("a send");
    };
    let stated = [
        Stated::Assign(Assigned::Task(id("task-9"))),
        Stated::Send(Send {
            about: Some(Topic::Task(id("task-9"))),
            ..sent
        }),
    ];

    let came = [redrive, about].map(|line| spoken(&world, "ana", line));
    let stops = stated.each_ref().map(|stated| {
        Refuses::new(Case::Task, NO_TASK.to_owned())
            .of(Some(stated))
            .worded
    });

    let refused = munus_machine::Acted::Refused {
        refusal: Refusal::no_such_fact(),
        rule: None,
    };
    assert_eq!(came, [Ok(refused.clone()), Ok(refused)]);
    let no_such_fact = Worded::Refused(Box::new(Refusal::no_such_fact()));
    assert_eq!(stops, [no_such_fact.clone(), no_such_fact]);
}

/// Each lookup that meets what its check refuses comes out of the machine's admission as a check
/// that refuses, in the case of what it met and in the kernel's words, worded as not built until
/// the act it stopped words it, and writes nothing.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats. Then `bo` takes
/// `task-9`, which no task has; `ana` adds `agent/bo` to `set-9`, which no set has; the owner, as
/// no seat, cancels `message-9`, which no message has; and `ana` sends to `agent/bo` about `hold-1`,
/// bo's registration, a fact no message is about (§4.3, §8.1).
///
/// Expected behavior:
/// - the take stops in the case `Task`, "an act on a task that does not exist";
/// - the addition in the case `Set`, "an act on a set that does not exist";
/// - the cancel in the case `Message`, "an act on a message that does not exist";
/// - the send in the case `Thread`, "a message about a fact that is no task, set or message";
/// - the ledger reads as before them.
#[test]
fn each_lookup_that_meets_what_its_check_refuses_stops_in_its_case() {
    let mut world = World::new("missed", lines());
    for (who, act) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(world.act(who, None, act).is_ok());
    }
    let before = world.ledger();
    let addition = Stated::Ask(Asking::Addition(Addition {
        set: id("set-9"),
        members: vec![Member::Seat(agent("bo"))],
    }));
    let Stated::Send(sent) = send(agent("bo"), "about your hold") else {
        panic!("a send");
    };
    let about = Stated::Send(Send {
        about: Some(Topic::Fact(id("hold-1"))),
        ..sent
    });

    let stopped = [
        world.act("bo", Some(agent("bo")), take("task-9")),
        world.act("ana", Some(agent("ana")), addition),
        world.act(
            "owner",
            None,
            Stated::Cancel(Canceling::Message(id("message-9"))),
        ),
        world.act("ana", Some(agent("ana")), about),
    ]
    .map(|came| came.map(|_| ()));

    assert_eq!(
        stopped,
        [
            Err(refused(Case::Task, NO_TASK)),
            Err(refused(Case::Set, "an act on a set that does not exist")),
            Err(refused(
                Case::Message,
                "an act on a message that does not exist"
            )),
            Err(refused(
                Case::Thread,
                "a message about a fact that is no task, set or message"
            )),
        ]
    );
    assert_eq!(world.ledger(), before);
}

/// A space `name` that declares `agent`, where `bo` and `ana` took their seats, served by a machine
/// that counts what it tells of a store put back; and that count.
fn counting(name: &str) -> (World, Arc<AtomicUsize>) {
    let told = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&told);
    let mut world = World::new(name, lines()).telling_put_back(move || {
        counting.fetch_add(1, Ordering::SeqCst);
    });
    for (who, act) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(world.act(who, None, act).is_ok());
    }
    (world, told)
}

/// A machine tells its host of a store put back under it, and of nothing else: no refusal of the
/// plane, no refusal not built of any case, no act not built, no failure of the store and no commit
/// it did not answer; then each call that finds the store put back tells it, every time.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats, served by a
/// machine that counts what it tells of a store put back. Then: bo's take of `task-9`, ana's
/// addition to `set-9`, the owner's cancel of `message-9`, ana's send about `hold-1` (no task, set
/// or message, and a fact no message is about); through the wire, bo's send to `ana`, no seat
/// written so, the owner's take of `agent/bo`, and an act of no word the machine reads; bo's send
/// to `nobody/x`, a seat of no declared role, refused by the plane; the owner's declaration made in
/// a capacity, which the kernel itself stops as not built; a send whose commit the store refuses,
/// and one whose commit it does not answer. Then the store is backed up and restored under the era
/// 5, and bo and ana each send.
///
/// Expected behavior:
/// - each of the first eleven fails or is refused as it would, and nothing is told;
/// - each of the two sends after the restore fails as a store put back, and each tells it once.
#[test]
fn a_machine_tells_its_host_of_a_store_put_back_and_of_nothing_else() {
    let (mut world, told) = counting("put-back-told");
    let addition = Stated::Ask(Asking::Addition(Addition {
        set: id("set-9"),
        members: vec![Member::Seat(agent("bo"))],
    }));
    let Stated::Send(sent) = send(agent("bo"), "about your hold") else {
        panic!("a send");
    };
    let about = Stated::Send(Send {
        about: Some(Topic::Fact(id("hold-1"))),
        ..sent
    });
    let unwritten =
        r#"{"id":"w1","act":"send","as":{"seat":"agent/bo"},"declared":["ana"],"content":"hi"}"#;
    let owned = r#"{"id":"w2","act":"take","as":"owner","declared":["agent/bo"]}"#;
    let later = r#"{"id":"w3","act":"a_later_act","as":{"seat":"agent/bo"},"declared":[]}"#;

    let mut failed = vec![
        world
            .act("bo", Some(agent("bo")), take("task-9"))
            .map(|_| ()),
        world.act("ana", Some(agent("ana")), addition).map(|_| ()),
        (world.act(
            "owner",
            None,
            Stated::Cancel(Canceling::Message(id("message-9"))),
        ))
        .map(|_| ()),
        world.act("ana", Some(agent("ana")), about).map(|_| ()),
    ];
    failed.extend([unwritten, later].map(|line| spoken(&world, "bo", line).map(|_| ())));
    failed.push(spoken(&world, "owner", owned).map(|_| ()));
    let nobody = Seat {
        space: space(),
        role: name("nobody"),
        point: name("x"),
    };
    let refused = world.act("bo", Some(agent("bo")), send(nobody, "hi"));
    let capacity = Made {
        capacity: Some(Capacity::Hold(id("h1"))),
        ..made("owner", None, "in-a-capacity", declare())
    };
    let kernel = answered(
        world
            .machine
            .admit(&principal("owner"), &capacity, b"content"),
    );
    world
        .machine
        .store()
        .inner()
        .arm(Point::Refusing(Error::IdRecorded));
    let store = world.act("ana", Some(agent("ana")), send(agent("bo"), "one"));
    world.machine.store().inner().arm(Point::BeforeTheAnswer);
    let unsure = world.act("ana", Some(agent("ana")), send(agent("bo"), "two"));
    let before = told.load(Ordering::SeqCst);
    world.restored(5);
    let put_back = [
        world.act("bo", Some(agent("bo")), send(agent("ana"), "three")),
        world.act("ana", Some(agent("ana")), send(agent("bo"), "four")),
    ];

    assert!(failed.iter().all(Result::is_err), "{failed:?}");
    assert!(
        matches!(refused, Ok(Admission::Refused { .. })),
        "{refused:?}"
    );
    let in_a_capacity = Failed::NotBuilt("an act in a capacity".to_owned());
    assert_eq!(kernel.map(|_| ()), Err(in_a_capacity));
    assert_eq!(store.map(|_| ()), Err(Failed::Store(Error::IdRecorded)));
    assert!(matches!(unsure, Err(Failed::Unsure(_))), "{unsure:?}");
    assert_eq!(before, 0);
    assert!(
        put_back
            .iter()
            .all(|sent| matches!(sent, Err(Failed::PutBack(_)))),
        "{put_back:?}"
    );
    assert_eq!(told.load(Ordering::SeqCst), 2);
}

/// A restore's apply beside a serving machine is told at its step that moves the era, and not
/// before: raising the anchor's counts and its highest revision issued, which the apply does first,
/// leaves the machine serving and tells nothing; putting the copy back at the next era tells it.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats, served by a
/// machine that counts what it tells of a store put back; its store is backed up. The anchor's
/// count of tasks is raised to 100 and its highest revision issued to 1000, as the apply's second
/// step does, and ana sends `one`; then the copy is put back under the era 1, as its third step
/// does, and ana sends `two`.
///
/// Expected behavior:
/// - after the anchor is raised, the send lands and nothing is told;
/// - after the copy is put back, the send fails as a store put back, and it is told once.
#[test]
fn a_restore_s_apply_is_told_at_the_step_that_moves_the_era() {
    let (mut world, told) = counting("put-back-step");
    let kept = world.backed_up();

    world.advanced(Advance {
        counts: vec![Count {
            space: space(),
            kind: name("task"),
            next: 100,
        }],
        issued: vec![(space(), Revision(1000))],
        ..Advance::default()
    });
    let raised = world.act("ana", Some(agent("ana")), send(agent("bo"), "one"));
    let after_raised = told.load(Ordering::SeqCst);
    world.put_back(kept, 1);
    let put_back = world.act("ana", Some(agent("ana")), send(agent("bo"), "two"));

    assert!(matches!(raised, Ok(Admission::Landed { .. })), "{raised:?}");
    assert_eq!(after_raised, 0);
    assert!(matches!(put_back, Err(Failed::PutBack(_))), "{put_back:?}");
    assert_eq!(told.load(Ordering::SeqCst), 1);
}
