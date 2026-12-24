// SPDX-License-Identifier: Apache-2.0
//! An act decided again from the store's time, where another writer moved what it was decided
//! on: a read at a moved head, a writer between the time and the first read, an advance of the
//! anchor that another writer passed; an advance the anchor refuses otherwise, and a commit the
//! store refuses as of a stale era or as a fact made twice, which fail; and an act that stops,
//! where the store is not the one the anchor vouches for: restored under another era, or a space
//! the anchor holds no generation of. A call the head moves under at every try, in `overtaken`;
//! the anchor written once a block, in `blocks`; one writer at a time in a space, in `queued`.

mod blocks;
mod faulted;
mod overtaken;
mod placed;
mod queued;

use std::collections::BTreeMap;

use kernel::project::Thing;
use kernel::shape::ledger::{Generation, Id, Time};
use kernel::shape::machine::Referred;
use kernel::shape::rules::{Bound, Line};
use munus_machine::{Acted, Admission, BLOCK, Case, Failed, Refuses, Standing};
use store::{Advance, Anchor, Count, Error};
use wire::{Act, Fact, FactKind, Text};

use crate::moving::{Point, Shared};
use crate::space::{
    DAY, World, agent, answered, declare, lines, made, name, principal, register, send, space,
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

/// A read at a moved head decides the act again from the store's time, read anew: the step is
/// never decided at a time older than the head it lands after.
///
/// Scenario: at 100, as `ana` sends `status?` to `agent/bo`, another machine, at 200, commits
/// `cy`'s take of `agent/cy` after her conversation's first read.
///
/// Expected behavior:
/// - the send lands, after the take, and its entry records the time 200.
#[test]
fn a_read_at_a_moved_head_decides_again_at_the_time_after_it() {
    let mut world = seated("later");
    world.at(100);
    let another = world.another();
    let hand = world.hand();
    world.machine.store().arm(Point::Read(1), move || {
        hand(200);
        let take = made("cy", None, "cy's take", register("cy"));
        assert!(matches!(
            answered(another.admit(&principal("cy"), &take, b"")),
            Ok(Admission::Landed { .. })
        ));
    });

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let Ok(Admission::Landed { verdict, .. }) = sent else {
        panic!("not landed: {sent:?}");
    };
    let entry = verdict.act.unwrap();
    assert_eq!((entry.revision.0, entry.time), (5, Time(200)));
}

/// A writer that lands between the store's time and the first read decides the act again: the
/// first read pins the head after its entry, so the commit at the older time is refused as
/// behind, which only a later writer causes, since the store's time never runs back.
///
/// Scenario: at 100, as `ana` sends `status?` to `agent/bo`, another machine, at 200, commits
/// `cy`'s take of `agent/cy` after her time is read and before her conversation's first read.
///
/// Expected behavior:
/// - the send lands, after the take, and its entry records the time 200.
#[test]
fn a_writer_between_the_time_and_the_first_read_decides_again() {
    let mut world = seated("between");
    world.at(100);
    let another = world.another();
    let hand = world.hand();
    world.machine.store().arm(Point::Read(0), move || {
        hand(200);
        let take = made("cy", None, "cy's take", register("cy"));
        assert!(matches!(
            answered(another.admit(&principal("cy"), &take, b"")),
            Ok(Admission::Landed { .. })
        ));
    });

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let Ok(Admission::Landed { verdict, .. }) = sent else {
        panic!("not landed: {sent:?}");
    };
    let entry = verdict.act.unwrap();
    assert_eq!((entry.revision.0, entry.time), (5, Time(200)));
}

/// A sum read at a moved head decides the act again, as every other read does: a decision never
/// mixes what it read before another writer's step with a sum read after it.
///
/// Scenario: under the `repeats` line and a pair's line of 1 a day, at 100, as `ana` sends
/// `status?` to `agent/bo`, another machine, at the same time, commits her own send of `status?`
/// to `agent/bo`, after her conversation read the count `repeats` reads and before it reads the
/// pair's sum (§6.7, §8.1: repeats before the limit for a pair).
///
/// Expected behavior:
/// - her send is refused `repeat`, decided again after the other: a sum read past the head the
///   count was read at, and kept, would refuse it `pair`.
#[test]
fn a_sum_read_at_a_moved_head_decides_again() {
    let mut standing = lines();
    standing.push(Standing {
        guard: name("limit for a pair"),
        line: Line {
            bound: Bound::PerWindow {
                count: 1,
                window: Time(DAY),
            },
        },
    });
    let mut world = World::new("summed", standing);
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
    world.at(100);
    let another = world.another();
    world.machine.store().arm(Point::Sum, move || {
        let other = made(
            "ana",
            Some(agent("ana")),
            "ana's other send",
            send(agent("bo"), "status?"),
        );
        assert!(matches!(
            answered(another.admit(&principal("ana"), &other, b"")),
            Ok(Admission::Landed { .. })
        ));
    });

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let Ok(Admission::Refused { verdict, .. }) = sent else {
        panic!("not refused: {sent:?}");
    };
    assert_eq!(
        verdict.act.map_err(|refusal| refusal.code.0),
        Err("repeat".to_owned())
    );
}

/// An advance of the anchor that another writer passed decides the act again: the other's step
/// has landed under it, or is landing.
///
/// Scenario: as `ana` sends `status?` to `agent/bo`, the space's first, another machine on the
/// same store and anchor commits `bo`'s send of `hello` to `agent/ana`, which opens `task-1` and
/// moves the anchor a block ahead, between her conversation and her advance of the anchor.
///
/// Expected behavior:
/// - her send lands after his, and opens the task after the block his machine reserved, `task-65`:
///   her machine takes what it reads of the anchor again as used, and makes no id below it.
#[test]
fn an_advance_another_writer_passed_decides_again() {
    let mut world = seated("passed");
    let another = world.another();
    world.anchor().arm(move || {
        let hello = made(
            "bo",
            Some(agent("bo")),
            "bo's send",
            send(agent("ana"), "hello"),
        );
        assert!(matches!(
            answered(another.admit(&principal("bo"), &hello, b"")),
            Ok(Admission::Landed { .. })
        ));
    });

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let Ok(Admission::Landed { verdict, .. }) = sent else {
        panic!("not landed: {sent:?}");
    };
    assert_eq!(
        (
            verdict.act.map(|entry| entry.revision.0),
            verdict.receipt.map(|receipt| receipt.refers)
        ),
        (
            Ok(5),
            Some(Referred::One(Id(format!("task-{}", BLOCK + 1))))
        )
    );
}

/// An advance the anchor refuses for any reason but another writer's fails as the store's
/// refusal, and commits nothing: only an advance another writer passed decides again.
///
/// Scenario: the anchor is armed to refuse the next advance as unavailable; then `ana` sends
/// `status?` to `agent/bo`.
///
/// Expected behavior:
/// - the send fails as the store's refusal, unavailable;
/// - the ledger reads as before.
#[test]
fn an_advance_the_anchor_refuses_otherwise_fails_as_the_store_s() {
    let mut world = seated("refusing");
    let before = world.ledger();
    world.anchor().refuse(Error::Unavailable);

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    assert_eq!(sent, Err(Failed::Store(Error::Unavailable)));
    assert_eq!(world.ledger(), before);
}

/// A commit the store refuses as of a stale era fails as the store's refusal: only a step another
/// writer moved, or one behind in time, decides again.
///
/// Scenario: as `ana` sends `status?` to `agent/bo`, the store is backed up and restored under the
/// era 5 after her conversation and before her commit.
///
/// Expected behavior:
/// - the send fails as the store's refusal of a stale era;
/// - the ledger reads as before.
#[test]
fn a_restore_before_the_commit_fails_as_the_store_s_refusal_of_a_stale_era() {
    let mut world = seated("stale");
    let before = world.ledger();
    world.machine.store().arm(Point::Commit, world.restorer(5));

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    assert_eq!(sent, Err(Failed::Store(Error::StaleEra)));
    assert_eq!(world.ledger(), before);
}

/// A machine over an anchor whose counts of made ids went back makes an id again, and its act
/// fails as the store's refusal of a fact made twice, writing nothing: the store puts no fact in
/// place of another made under the same id.
///
/// Scenario: `bo` sends `status?` to `agent/ana`, which opens `task-1`; then a second machine on the
/// same store, over a fresh anchor that names the space's first generation and no count, takes
/// `ana`'s send of `and now?` to `agent/bo`, whose message and task it makes under `message-1` and
/// `task-1` again (§1.1; §9, clause 3).
///
/// Expected behavior:
/// - the send fails as the store's refusal of a fact made twice, and is answered nothing;
/// - the ledger reads as before, and `task-1` reads as `bo`'s send opened it.
#[test]
fn a_fact_made_again_over_an_anchor_that_went_back_fails_as_the_store_s_refusal() {
    let mut world = seated("forgotten");
    let opened = world.act("bo", Some(agent("bo")), send(agent("ana"), "status?"));
    assert!(matches!(opened, Ok(Admission::Landed { .. })), "{opened:?}");
    let task = || world.read("bo", agent("bo"), Thing::Task(Id("task-1".to_owned())));
    let before = (world.ledger(), task());
    let restarted = world.over_a_fresh_anchor();
    let again = made(
        "ana",
        Some(agent("ana")),
        "ana-2",
        send(agent("bo"), "and now?"),
    );

    let sent = answered(restarted.admit(&principal("ana"), &again, b"content"));

    assert_eq!(sent, Err(Failed::Store(Error::MadeTwice)));
    assert_eq!((world.ledger(), task()), before);
}

/// An act of which only one made fact names a fact the space holds fails as the store's refusal
/// of a fact made twice, whichever of its made facts that is: the machine marks each fact the act
/// makes as made, and not only the first or the last.
///
/// Scenario: `bo` sends `status?` to `agent/ana`, which makes `message-1` and opens `task-1`; then
/// a second machine on the same store, over a fresh anchor that names the space's first
/// generation and counts one kind of made id at 1 and the other at none, takes `ana`'s send of
/// `and now?` to `agent/bo`. What varies is the kind counted: with the tasks counted, the send
/// makes `message-1` again and `task-2` anew; with the messages counted, `message-2` anew and
/// `task-1` again (§1.1; §9, clause 3).
///
/// Expected behavior:
/// - in each, the send fails as the store's refusal of a fact made twice;
/// - in each, the ledger reads as before, and `message-1` and `task-1` read as `bo`'s send made
///   them.
#[test]
fn an_act_with_one_made_fact_held_fails_as_the_store_s_refusal_whichever_it_is() {
    for counted in ["task", "message"] {
        let mut world = seated(&format!("one of two {counted}"));
        let opened = world.act("bo", Some(agent("bo")), send(agent("ana"), "status?"));
        assert!(matches!(opened, Ok(Admission::Landed { .. })), "{opened:?}");
        let facts = || {
            [
                Thing::Message(Id("message-1".to_owned())),
                Thing::Task(Id("task-1".to_owned())),
            ]
            .map(|thing| world.read("bo", agent("bo"), thing))
        };
        let before = (world.ledger(), facts());
        let anchor = Shared::default();
        let first = Advance {
            generations: vec![(space(), Generation(1))],
            counts: vec![Count {
                space: space(),
                kind: name(counted),
                next: 1,
            }],
            ..Advance::default()
        };
        answered(anchor.advance(first)).unwrap();
        let restarted = world.over(anchor);
        let again = made(
            "ana",
            Some(agent("ana")),
            "ana-2",
            send(agent("bo"), "and now?"),
        );

        let sent = answered(restarted.admit(&principal("ana"), &again, b"content"));

        assert_eq!(sent, Err(Failed::Store(Error::MadeTwice)), "{counted}");
        assert_eq!((world.ledger(), facts()), before, "{counted}");
    }
}

/// A store restored under a machine that serves it, at another era than the anchor's, stops each
/// act and each read of that machine as a refusal not built, in the case of a store moved, and
/// writes nothing: the machine serves it no
/// more, and its next start records the restore.
///
/// Scenario: the store is backed up and restored at once under the era 5, the anchor holding 0,
/// with no start between; then `ana` sends `status?` to `agent/bo`, and `bo` reads his seat.
///
/// Expected behavior:
/// - each stops as a refusal not built, in the case of a store moved, naming both eras and saying
///   to restart the machine;
/// - the ledger reads as before.
#[test]
fn a_store_restored_under_another_era_stops_as_not_built() {
    let mut world = seated("restored");
    let before = world.ledger();
    world.restored(5);

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));
    let seen = world.read("bo", agent("bo"), Thing::Seat(agent("bo")));

    let stopped = Failed::Refuses(Refuses {
        case: Case::Moved,
        words: "the store reads at the era 5, the space at the generation 1, and the anchor holds \
                the era 0 and the generation 1: the store was restored or put back under this \
                machine, which serves it no more: restart it, and its start records a restore \
                owed, or refuses a store at an era before the anchor's"
            .to_owned(),
    });
    assert_eq!(sent, Err(stopped.clone()));
    assert_eq!(seen, Err(stopped));
    assert_eq!(world.ledger(), before);
}

/// An act in a space with no entry, whose generation the anchor does not hold, stops as not
/// built: no generation is the machine's to guess.
///
/// Scenario: the owner declares `agent` in a space the anchor names no generation of.
///
/// Expected behavior:
/// - the declaration stops as not built, naming the space, and the ledger stays empty.
#[test]
fn a_space_the_anchor_holds_no_generation_of_stops_as_not_built() {
    let mut world = World::unanchored("unanchored", lines());

    let declared = world.act("owner", None, declare());

    assert_eq!(
        declared,
        Err(Failed::NotBuilt(
            "the anchor holds no generation of the space `work`, which has no entry".to_owned()
        ))
    );
    assert_eq!(world.ledger(), Vec::new());
}

/// A ledger that counted gated acts before goes on counting from there: the count is kept under
/// the kind's word as the kernel asks it, `gated act`, and only the id is one word.
///
/// Scenario: a machine over a fresh anchor that names the space's first generation and counts
/// four gated acts made; `ana` plans `status?` to `agent/bo`, in the list form (§5; §9, clause 3).
///
/// Expected behavior:
/// - the plan's answer opens one fact, the gated act `gated-act-5`.
#[test]
fn a_ledger_that_counted_gated_acts_goes_on_counting_from_there() {
    let world = seated("gated acts counted");
    let anchor = Shared::default();
    let first = Advance {
        generations: vec![(space(), Generation(1))],
        counts: vec![Count {
            space: space(),
            kind: name("gated act"),
            next: 4,
        }],
        ..Advance::default()
    };
    answered(anchor.advance(first)).unwrap();
    let restarted = world.over(anchor);
    let plan = r#"{"id":"p1","act":"send","as":{"seat":"agent/ana"},"declared":[["agent/bo"],["plan",true]],"content":"status?"}"#;
    let act: Act = serde_json::from_str(plan).unwrap();

    let planned = answered(restarted.act(&Text::new("ana").unwrap(), &BTreeMap::new(), &act));

    let Ok(Acted::Receipt(receipt)) = planned else {
        panic!("the plan was answered no receipt: {planned:?}");
    };
    let gated = Fact::new(FactKind::GatedAct, Text::new("gated-act-5").unwrap());
    assert_eq!(receipt.opened, [gated]);
}
