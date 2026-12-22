// SPDX-License-Identifier: Apache-2.0
//! Each way an act through the machine can go besides landing: refused and counted, stopped as
//! not built, decided again where the head moved, read again where a read found it moved, and
//! unsure where the commit's answer was lost. Each writes what it says and nothing else.

use kernel::acts::{Assigned, Stated};
use kernel::project::{Seen, Thing};
use kernel::saying::send::{Addressed, Send};
use kernel::seats::offer::Assign;
use kernel::shape::ledger::{Amount, Digest, Id, Meter, Name, Space, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Author;
use munus_machine::{Admission, BLOCK, Failed};
use store::{Anchor, Beside, Error};
use store_suite::Point as Lost;

use crate::moving::Point;
use crate::space::{
    World, agent, answered, declare, declare_for, lines, made, name, principal, register, send,
    take,
};

/// A space where the owner declared `agent` and `bo` and `ana` each took a seat of it.
fn seated(name: &str) -> World {
    let mut world = World::new(name, lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// `ana`'s send of `status?` to `agent/bo`.
fn status(world: &mut World) -> Result<Admission, Failed> {
    world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"))
}

/// The fact an act that landed opened or holds, by its receipt.
fn opened(came: &Result<Admission, Failed>) -> Option<Referred> {
    match came {
        Ok(Admission::Landed { verdict, .. }) => {
            verdict.receipt.clone().map(|receipt| receipt.refers)
        }
        Ok(
            Admission::Retried { .. }
            | Admission::Refused { .. }
            | Admission::Chartered { .. }
            | Admission::LimitChartered { .. },
        )
        | Err(_) => None,
    }
}

/// The ids of the ledger's entries, in revision order.
fn ids(world: &World) -> Vec<String> {
    world.ledger().into_iter().map(|entry| entry.id.0).collect()
}

/// A refused act commits nothing on whose way nothing fell due, and each refusal is counted.
///
/// Scenario: `ana` sends `status?` to `agent/bo`, and twice again at once, each a repeat (§6.7).
///
/// Expected behavior:
/// - each repeat is refused, the first counted once and the second twice, with nothing
///   committed: the ledger reads the same after both as after the first send.
#[test]
fn a_refused_act_writes_nothing_and_is_counted() {
    let mut world = seated("refused");
    status(&mut world).unwrap();
    let before = world.ledger();

    let counts: Vec<_> = (0..2)
        .map(|_| match status(&mut world) {
            Ok(Admission::Refused { at, counted, .. }) => (at, counted),
            other => panic!("not refused: {other:?}"),
        })
        .collect();

    assert_eq!(counts, vec![(None, 1), (None, 2)]);
    assert_eq!(world.ledger(), before);
}

/// An act whose decider asks what the machine has not built stops, naming it, and writes nothing:
/// no entry, and no id made.
///
/// Scenario: `ana` sends to `agent/bo` with a budget on the meter `credits`, which is not built in,
/// so the kernel asks whether the space declares it, a question the machine does not answer
/// (§1.5); then sends `status?` to `agent/bo`.
///
/// Expected behavior:
/// - the send with the budget stops as not built, naming the question `Meter`, and the ledger
///   reads as before it;
/// - the next send opens `task-1`: the stopped act made no id.
#[test]
fn an_act_that_asks_what_the_machine_has_not_built_stops_and_writes_nothing() {
    let mut world = seated("an act stopped");
    let before = world.ledger();
    let budgeted = Stated::Send(Send {
        to: Addressed::Seat(agent("bo")),
        content: Digest("status?".to_owned()),
        deadline: None,
        expires: None,
        budget: vec![(Meter(Name("credits".to_owned())), Amount(1))],
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies: 1,
        set: None,
        wake: false,
        plan: false,
    });

    let stopped = world.act("ana", Some(agent("ana")), budgeted);
    let after = world.ledger();
    let next = status(&mut world);

    assert_eq!(
        stopped,
        Err(Failed::NotBuilt(
            "the machine answers no question `Meter`".to_owned()
        ))
    );
    assert_eq!(after, before);
    assert_eq!(opened(&next), Some(Referred::One(Id("task-1".to_owned()))));
}

/// An act whose verdict makes an offer stops, since the machine spells no offer, and writes
/// nothing: so `Offered` is answered `false` only while no act the machine takes makes one.
///
/// Scenario: the owner assigns the seat `agent/cy` to `cy` (§3.3, rule 1).
///
/// Expected behavior:
/// - the assign stops as not built, naming the offer's kind, and the ledger reads as before it.
#[test]
fn an_act_that_makes_an_offer_stops_and_writes_nothing() {
    let mut world = seated("offered");
    let before = world.ledger();
    let assign = Stated::Assign(Assigned::Seat(Assign {
        seat: agent("cy"),
        to: principal("cy"),
    }));

    let stopped = world.act("owner", None, assign);

    assert_eq!(
        stopped,
        Err(Failed::NotBuilt(
            "the machine spells no fact of the kind `an offer`".to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
}

/// A commit that finds the head moved by another writer is not made: the act is decided again
/// at the new head, and lands after the other writer's.
///
/// Scenario: as `ana` sends `status?` to `agent/bo`, another machine on the same store and anchor
/// commits `cy`'s take of `agent/cy` between her conversation and her commit.
///
/// Expected behavior:
/// - the send lands, its entry at revision 5, after the take's at 4, and opens `task-2`: the
///   anchor moved past `task-1`, the id its first decision made, before that commit, so that the
///   id is never made again, whether or not a commit of it landed;
/// - the ledger reads the declaration, the three takes and the send, each once, in that order.
#[test]
fn a_commit_that_finds_the_head_moved_decides_again() {
    let mut world = seated("moved");
    let another = world.another();
    world.machine.store().arm(Point::Commit, move || {
        let made = crate::space::made("cy", None, "cy's take", register("cy"));
        assert!(matches!(
            answered(another.admit(&principal("cy"), &made, b"")),
            Ok(Admission::Landed { .. })
        ));
    });

    let sent = status(&mut world);

    assert_eq!(opened(&sent), Some(Referred::One(Id("task-2".to_owned()))));
    assert_eq!(
        world
            .ledger()
            .iter()
            .map(|entry| entry.revision.0)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
    assert_eq!(
        ids(&world),
        vec!["act-1", "act-2", "act-3", "cy's take", "act-4"]
    );
}

/// A read that finds the head moved under its conversation starts the conversation again, so
/// that nothing is decided on answers read at two heads.
///
/// Scenario: as `bo` reads his seat, whose decider reads his chain, the seat's holders and its
/// role, and then counts its tasks unattended and gated (§6.7), another machine commits `ana`'s
/// send to `agent/bo` after the count of the unattended and before the count of the gated.
///
/// Expected behavior:
/// - `bo` reads the seat as it stands after the send: one task unattended, none gated, held; not
///   the count of the unattended read before the send beside the count of the gated after it.
#[test]
fn a_read_at_a_moved_head_starts_the_conversation_again() {
    let world = seated("reread");
    let another = world.another();
    world.machine.store().arm(Point::Read(4), move || {
        let made = crate::space::made(
            "ana",
            Some(agent("ana")),
            "ana's send",
            send(agent("bo"), "status?"),
        );
        assert!(matches!(
            answered(another.admit(&principal("ana"), &made, b"")),
            Ok(Admission::Landed { .. })
        ));
    });

    let seen = world.read("bo", agent("bo"), Thing::Seat(agent("bo")));

    assert_eq!(
        seen,
        Ok(Seen::Seat {
            unattended: 1,
            gated: 0,
            vacant: false,
        })
    );
}

/// A commit whose answer is lost is answered unsure: the act may have landed, and here it did.
///
/// Scenario: the store commits `ana`'s send of `status?` and its answer is lost on the way back
/// (the suite's `BeforeTheAnswer`).
///
/// Expected behavior:
/// - the send is answered unsure, with the store's `Unavailable`;
/// - the ledger holds it, as its last entry.
#[test]
fn an_answer_lost_after_the_commit_answers_that_the_act_may_have_landed() {
    let mut world = seated("unsure");
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let sent = status(&mut world);

    assert_eq!(sent, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(ids(&world).last().map(String::as_str), Some("act-4"));
}

/// An act as a seat its principal does not attend is refused: the chain is read for the acting
/// principal's own registration, never another's that covers the seat.
///
/// Scenario: `ana`, who registered `agent/ana`, sends as `agent/bo`, which `bo` registered (§2).
///
/// Expected behavior:
/// - the send is refused `not_holder`, and nothing is committed.
#[test]
fn an_act_as_a_seat_its_principal_does_not_attend_is_refused() {
    let mut world = seated("unattended");
    let before = world.ledger();

    let came = world.act("ana", Some(agent("bo")), send(agent("ana"), "status?"));

    let refusal = match came {
        Ok(Admission::Refused {
            verdict, at: None, ..
        }) => verdict.act.err().map(|refusal| refusal.code.0),
        other => panic!("not refused with nothing committed: {other:?}"),
    };
    assert_eq!(refusal.as_deref(), Some("not_holder"));
    assert_eq!(world.ledger(), before);
}

/// An act made in a space the machine does not serve is refused as the machine's fault, before
/// anything is read or written: a machine serves one space.
///
/// Scenario: `ana`'s send of `status?` to `agent/bo`, which lands in the space the machine serves,
/// made instead in the space `elsewhere`.
///
/// Expected behavior:
/// - the act fails as a fault that names the space, and is neither landed nor refused;
/// - the ledger reads as before it, and the same send in the machine's own space then opens
///   `task-1`: no id was made for the act refused.
#[test]
fn an_act_in_a_space_the_machine_does_not_serve_is_its_fault_and_writes_nothing() {
    let mut world = seated("elsewhere");
    let before = world.ledger();
    let mut elsewhere = made(
        "ana",
        Some(agent("ana")),
        "act-x",
        send(agent("bo"), "status?"),
    );
    elsewhere.space = Space(name("elsewhere"));

    let refused = answered(
        world
            .machine
            .admit(&principal("ana"), &elsewhere, b"content"),
    );

    assert_eq!(
        refused,
        Err(Failed::Fault(
            "the act is in the space `elsewhere`, which the machine does not serve".to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
    let next = status(&mut world);
    assert_eq!(opened(&next), Some(Referred::One(Id("task-1".to_owned()))));
}

/// A refused act is counted and commits nothing of what fell due on what it acts on: that is left
/// to the plane's own step (§1.1, §8.1 "Whose before what", step 4).
///
/// Scenario: `ana` sends `status?` to `agent/bo` with the deadline 60; at 61, `bo` takes the task.
///
/// Expected behavior:
/// - the take is refused `closed` and counted once, committing nothing, so it names no bookmark;
/// - the ledger is as it was before the take: no entry ends the task.
#[test]
fn a_refused_act_commits_nothing_of_what_fell_due_on_what_it_acts_on() {
    let mut world = seated("fell-due");
    let mut asked = send(agent("bo"), "status?");
    if let Stated::Send(sent) = &mut asked {
        sent.deadline = Some(Time(60));
    }
    assert!(matches!(
        world.act("ana", Some(agent("ana")), asked),
        Ok(Admission::Landed { .. })
    ));
    world.at(61);
    let before = world.ledger();

    let came = world.act("bo", Some(agent("bo")), take("task-1"));

    let Ok(Admission::Refused {
        verdict,
        at,
        counted,
    }) = came
    else {
        panic!("not refused: {came:?}");
    };
    assert_eq!(
        verdict.act.err().map(|refusal| refusal.code.0),
        Some("closed".to_owned())
    );
    assert_eq!((at, counted), (None, 1));
    assert_eq!(world.ledger(), before);
}

/// A refused act whose author's own hold ended on its way commits that end with its refusal: a
/// refused act commits what fell due on its author's own facts (§1.1, §8.1 "Whose before what",
/// step 4), the end of a hold and the tasks that end returns, and is counted.
///
/// Scenario: the owner declares `agent` with holds that end 100 after their take; `bo` and `ana`
/// each take a seat of it at 0; `ana` sends `status?` to `agent/bo`; at 101, when `bo`'s hold has
/// ended and no task is in hand under it, `bo` takes the task.
///
/// Expected behavior:
/// - the take is refused `not_holder`, counted once, at the head after what fell due on its way;
/// - the ledger is as it was before the take, and then the plane's `end` of `bo`'s hold alone,
///   due at 100.
#[test]
fn a_refused_act_whose_authors_own_hold_ended_on_its_way_commits_that_end_with_its_refusal() {
    let mut world = World::new("own-end", lines());
    for (who, stated) in [
        ("owner", declare_for(Some(100))),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    assert!(matches!(
        world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")),
        Ok(Admission::Landed { .. })
    ));
    world.at(101);
    let before = world.ledger();

    let came = world.act("bo", Some(agent("bo")), take("task-1"));

    let Ok(Admission::Refused {
        verdict,
        at: Some(_),
        counted: 1,
    }) = came
    else {
        panic!("not refused with what fell due: {came:?}");
    };
    let code = verdict
        .act
        .as_ref()
        .err()
        .map(|refused| refused.code.0.clone());
    assert_eq!(code, Some("not_holder".to_owned()));
    let ended: Vec<_> = (verdict.due.iter())
        .map(|entry| (entry.id.0.clone(), entry.outcome))
        .collect();
    assert_eq!(
        ended,
        [(
            "end:hold-1:1".to_owned(),
            kernel::shape::ledger::Outcome::Applied { due: Time(100) }
        )]
    );
    assert_eq!(world.ledger(), [before, verdict.due].concat());
}

/// A refusal is counted under the act's author as the kernel names it, never under one the
/// machine chooses: a take made as no seat is the seat it takes.
///
/// Scenario: `cy`, who holds no seat, takes `agent/bo`, which `bo` holds, in his own name and as
/// no seat; then the store is asked to count the same refusal again, under `cy` at `agent/bo` and
/// under `cy` acting with no seat (`Author::Owner`).
///
/// Expected behavior:
/// - the take is refused, counted once;
/// - counted again under `cy` at `agent/bo` it is the second; under `cy` with no seat, the first.
#[test]
fn a_refusal_is_counted_under_the_author_the_kernel_names() {
    let mut world = seated("refused-by");

    let came = world.act("cy", None, register("bo"));

    let Ok(Admission::Refused {
        verdict, counted, ..
    }) = came
    else {
        panic!("not refused: {came:?}");
    };
    let refusal = verdict.act.err().unwrap();
    let as_seat = Author::Principal {
        principal: principal("cy"),
        seat: agent("bo"),
        capacity: None,
        chain: Vec::new(),
    };
    let store = world.machine.store();
    let again = answered(store.count(&crate::space::space(), &refusal, &as_seat));
    let as_owner = answered(store.count(
        &crate::space::space(),
        &refusal,
        &Author::Owner(principal("cy")),
    ));
    assert_eq!((counted, again, as_owner), (1, Ok(2), Ok(1)));
}

/// The anchor's highest revision issued is at or past every revision a step landed at, and less
/// than a block past the last, so that after a restore the plane's own entry goes past every
/// revision issued and leaves at most a block unused (§1.1).
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, three
/// entries; then `ana`'s send of `status?` to `agent/bo`, the fourth.
///
/// Expected behavior:
/// - after the three entries, the anchor holds the space's revision issued at 3 or past it, and
///   less than a block past it;
/// - after the send, at 4 or past it, and less than a block past it.
#[test]
fn the_anchor_issues_revisions_a_block_ahead_of_the_steps_that_land() {
    let mut world = seated("issued");
    let issued = |world: &World| {
        answered(world.anchor().read())
            .unwrap()
            .issued
            .get(&crate::space::space())
            .map_or(0, |issued| issued.0)
    };
    let before = issued(&world);

    assert!(matches!(status(&mut world), Ok(Admission::Landed { .. })));

    let after = issued(&world);
    assert!((3..=2 + BLOCK).contains(&before), "{before}");
    assert!((4..=3 + BLOCK).contains(&after), "{after}");
}
