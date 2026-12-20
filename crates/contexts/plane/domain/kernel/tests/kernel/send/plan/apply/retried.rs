// SPDX-License-Identifier: Apache-2.0
//! An apply whose plan's pass failed, under its id (§5; §8.1, step 2; §9, clause 3): the plane's
//! `end` that is all it recorded is recorded under its key, by an id spelt from the key's parts, so
//! that its retry is answered with its first answer and records nothing, and another act under that
//! id is never admitted.

use munus_kernel::acts::{Key, Made, Stated, recorded_for};
use munus_kernel::saying::send::Send;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Digest, Id, Space};
use munus_kernel::shape::machine::{Reaction, Referred};
use munus_kernel::shape::seats::Seat;

use super::to;
use crate::saying::acts::{AGENTS, send};
use crate::saying::world::World;
use crate::talk::{made, name, principal, seat};

/// The stop of another act under the id of an act that answered with no fact.
const NOTHING: NotBuilt = NotBuilt(
    "another act under the id of an act that answered with no fact, whose refusal names what that \
     act refers to",
);

/// `who`'s apply, as its agent's seat under the id `apply-1`, of its plan of `x` to the selection
/// of the agents' seats of `point` and `cy` stating 2 copies, which a selection does not take, made
/// first.
fn applying(world: &mut World, who: &str, point: &str) -> Made {
    let plan = Send {
        copies: 2,
        ..to(&[point, "cy"], "x")
    };
    let verdict = world.must(who, Some(seat("agent", who)), Stated::Send(plan));
    let Some(Referred::Plan(planned)) = verdict.receipt.map(|receipt| receipt.refers) else {
        panic!("no plan's answer");
    };
    made(
        who,
        Some(seat("agent", who)),
        "apply-1",
        Stated::Apply(planned.digest),
    )
}

/// A space of the agents in which ana planned `x` to `agent/bo` and `agent/cy` stating 2 copies,
/// and her apply of it under the id `apply-1`.
fn planned() -> (World, Made) {
    let mut world = World::new(&AGENTS, &[]);
    let apply = applying(&mut world, "ana", "bo");
    (world, apply)
}

/// The plane's `end`, the act of an apply whose plan's pass failed.
const END: Act = Act::Reaction(Reaction::End);

/// A retry of an apply whose plan's pass failed is answered with its first answer: admitted, its
/// act the plane's `end`, no receipt, and nothing recorded.
///
/// Scenario: ana plans `x` to `agent/bo` and `agent/cy` stating 2 copies, and applies it under the
/// id `apply-1`, which ends the plan `copies_on_a_selection`; she applies it again under the same
/// id (§5; §8.1, step 2: a retry returns the recorded outcome; §9, clause 3).
///
/// Expected behavior:
/// - the first apply is admitted, its act the plane's `end`, with no receipt;
/// - the retry is a retry: its act is the first's, it has no receipt, it carries no fact, and
///   nothing is appended to the ledger.
#[test]
fn a_retry_of_an_apply_whose_pass_failed_is_answered_with_its_first_answer() {
    let (mut world, apply) = planned();

    let first = world.decided(&apply).expect("built").expect("admitted");
    let before = world.state.entries.len();
    let retry = world.decided(&apply).expect("built").expect("admitted");

    assert_eq!(first.act.as_ref().map(|entry| entry.act), Ok(END));
    assert!(first.receipt.is_none() && !first.retried);
    assert!(retry.retried && retry.receipt.is_none() && retry.facts.is_empty());
    assert_eq!(retry.act, first.act);
    assert_eq!(world.state.entries.len(), before);
}

/// Another act under the id of an apply whose plan's pass failed is never admitted: the refusal
/// would name what that apply referred to, which is nothing, so it stops as not built; and the
/// id under another principal's key is free.
///
/// Scenario: ana applies her plan of 2 copies under the id `apply-1`, which ends it; she sends
/// `x` to `agent/bo` as `agent/ana` under `apply-1`; then bo sends `x` to `agent/cy` as
/// `agent/bo` under `apply-1` (§8.1, step 2: another act under an id is refused `id_conflict`,
/// naming what the first refers to; §9, clause 3: an id is its author's).
///
/// Expected behavior:
/// - ana's send stops as not built, as another act under the id of one that answered with no
///   fact, and nothing is appended and no task opened;
/// - bo's send is admitted, opening `task-1`.
#[test]
fn another_act_under_the_id_of_an_apply_whose_pass_failed_is_never_admitted() {
    let (mut world, apply) = planned();
    world.decided(&apply).expect("built").expect("admitted");
    let before = world.state.entries.len();
    let by = |who: &str, to: &str| Made {
        digest: Digest(format!("{who}'s send")),
        ..made(
            who,
            Some(seat("agent", who)),
            "apply-1",
            Stated::Send(send(&seat("agent", to), Vec::new())),
        )
    };

    let again = world.decided(&by("ana", "bo"));
    let entries = world.state.entries.len();
    let bo = world.decided(&by("bo", "cy")).expect("built");

    assert_eq!(again, Err(NOTHING));
    assert_eq!(entries, before);
    assert!(bo.is_ok());
    assert_eq!(world.tasks().len(), 1);
}

/// Two authors' applies under one id whose plans' passes fail are two acts: each `end` is recorded
/// under its own author's key, by an id of its own, as a store that keeps each author's id once
/// needs; and a retry by one is answered with its own.
///
/// Scenario: ana plans `x` to `agent/bo` and `agent/cy` stating 2 copies, and bo the same to
/// `agent/ana` and `agent/cy`; each applies its plan under `apply-1`, which ends it; ana then
/// applies hers again under `apply-1` (§8.1, step 2; §9, clause 3: an id is scoped to its author;
/// §11, P7: one act for each author and id).
///
/// Expected behavior:
/// - each apply is admitted, its act the plane's `end`, the two under two ids;
/// - ana's retry is a retry, its act her own `end`, and nothing is appended.
#[test]
fn two_authors_applies_under_one_id_whose_passes_fail_are_two_acts() {
    let mut world = World::new(&AGENTS, &[]);
    let hers = applying(&mut world, "ana", "bo");
    let his = applying(&mut world, "bo", "ana");

    let ana = world.decided(&hers).expect("built").expect("admitted");
    let bo = world.decided(&his).expect("built").expect("admitted");
    let before = world.state.entries.len();
    let again = world.decided(&hers).expect("built").expect("admitted");

    let ends = [&ana, &bo].map(|verdict| verdict.act.clone().expect("an entry"));
    assert_eq!(ends.each_ref().map(|end| end.act), [END, END]);
    assert_ne!(ends[0].id, ends[1].id);
    assert!(again.retried);
    assert_eq!(again.act, Ok(ends[0].clone()));
    assert_eq!(world.state.entries.len(), before);
}

/// The key of `who`'s act as `at`, or as none for the scope's owner, under the id `id`.
fn key(who: &str, at: Option<Seat>, id: &str) -> Key {
    (principal(who), at, Id(id.to_owned()))
}

/// The id of the plane's `end` under a key is spelt from the key's parts, each name and the id as
/// its length in bytes and its text, a seat's after `seat` and an owner's key with `owner`.
///
/// Scenario: the key of ana's act as `agent/ana` in `work` under `apply-1`, and the key of the
/// owner's act under `apply-1` (§9, clause 3: an id is scoped to its author, the principal and the
/// seat it named).
///
/// Expected behavior:
/// - the first is `apply:3.ana:seat:4.work:5.agent:3.ana:7.apply-1`;
/// - the second is `apply:5.owner:owner:7.apply-1`.
#[test]
fn the_id_of_a_failed_apply_s_end_is_spelt_from_its_key_s_parts() {
    let seated = recorded_for(&key("ana", Some(seat("agent", "ana")), "apply-1"));
    let owner = recorded_for(&key("owner", None, "apply-1"));

    assert_eq!(
        seated,
        Id("apply:3.ana:seat:4.work:5.agent:3.ana:7.apply-1".to_owned())
    );
    assert_eq!(owner, Id("apply:5.owner:owner:7.apply-1".to_owned()));
}

/// Keys that differ in any one part give different ids, and so do keys whose parts would join
/// into one text, a separator moved from one part into the next.
///
/// Scenario: the key of ana's act as `agent/ana` in `work` under `apply-1`; the same with another
/// principal, with no seat, in another space, at another role, at another point, and under another
/// id; and the pairs `agent/ana` under `x:1` and `agent/ana:x` under `1`, and the owner's key
/// against a key of `owner` at a seat whose space is `owner` (§9, clause 3).
///
/// Expected behavior:
/// - the eleven keys give eleven ids.
#[test]
fn keys_that_differ_in_one_part_give_different_ids() {
    let at = |space: &str, role: &str, point: &str| {
        Some(Seat {
            space: Space(name(space)),
            ..seat(role, point)
        })
    };
    let keys = [
        key("ana", at("work", "agent", "ana"), "apply-1"),
        key("bo", at("work", "agent", "ana"), "apply-1"),
        key("ana", None, "apply-1"),
        key("ana", at("rest", "agent", "ana"), "apply-1"),
        key("ana", at("work", "review", "ana"), "apply-1"),
        key("ana", at("work", "agent", "bo"), "apply-1"),
        key("ana", at("work", "agent", "ana"), "apply-2"),
        key("ana", at("work", "agent", "ana:x"), "1"),
        key("ana", at("work", "agent", "ana"), "x:1"),
        key("owner", None, "apply-1"),
        key("owner", at("owner", "agent", "ana"), "apply-1"),
    ];

    let ids: std::collections::BTreeSet<Id> = keys.iter().map(recorded_for).collect();

    assert_eq!(ids.len(), keys.len());
}
