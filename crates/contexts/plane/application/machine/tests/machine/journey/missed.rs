// SPDX-License-Identifier: Apache-2.0
//! What the kernel's lookup met where a check refuses it, and the refusal is not built, as the
//! machine says it: a refusal not built, in the case of what was met and the kernel's words; and
//! that a machine tells its host of a store put back alone, never of any other failure.

use kernel::acts::{Asking, Canceling, Made, Stated};
use kernel::saying::ask::{Addition, Member};
use kernel::saying::send::{Send, Topic};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kernel::shape::ledger::{Id, Revision};
use kernel::shape::parties::Capacity;
use kernel::shape::seats::Seat;
use munus_machine::{Admission, Case, Failed, Refuses};
use store::{Advance, Count, Error};
use store_suite::Point;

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
    Failed::Refuses(Refuses {
        case,
        words: words.to_owned(),
    })
}

/// Each lookup that meets what its check refuses comes out of the machine as a refusal not built,
/// in the case of what it met and in the kernel's words, and writes nothing.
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
            Err(refused(Case::Task, "an act on a task that does not exist")),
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
