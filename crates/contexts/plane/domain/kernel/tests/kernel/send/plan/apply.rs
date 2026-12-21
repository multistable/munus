// SPDX-License-Identifier: Apache-2.0
//! The `apply` of a plan (§5), decided by admission over a space that answers from its own state:
//! the plan found by the seat the apply is made as and the digest it states, its author's own, or
//! refused `plan_digest`; then that seat, after what fell due on its author's chain; then how the
//! plan stands, refused `plan_ended` with how it stopped waiting; then its pass, in `passes`, and
//! what ends it there, in `ends`; in `retried`, a retry under the id of an apply whose pass
//! failed; in `order`, which refusal comes first where two hold, and that an apply opens exactly
//! its plan's addresses or none; and, in `rounds`, every round's questions.

mod ends;
mod order;
mod passes;
mod retried;
mod rounds;

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task;
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::{Declared, Said};
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::machine::{Referred, Refusal, Values};

use super::{planned, waiting};
use crate::saying::acts::{AGENTS, refusal};
use crate::saying::world::{Came, World};
use crate::send::selection::seats;
use crate::talk::{made, name, seat};
use crate::time::react::{end, ends, leased, registration};

/// Returns the digest of ana's plan `stated`, made as her agent's seat, which its answer holds.
pub(super) fn made_plan(world: &mut World, stated: Send) -> Digest {
    let verdict = world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    match verdict.receipt.map(|receipt| receipt.refers) {
        Some(Referred::Plan(planned)) => planned.digest,
        other => panic!("no plan's answer: {other:?}"),
    }
}

/// A plan of `content` to the selection of the agents' seats of `points`, stating nothing else.
pub(super) fn to(points: &[&str], content: &str) -> Send {
    planned(Addressed::Selection(seats(points)), content)
}

/// What `who`'s apply of `digest`, made as the agent's seat of `at`, came to.
pub(super) fn applied(world: &mut World, who: &str, at: &str, digest: &Digest) -> Came {
    world.act(who, Some(seat("agent", at)), Stated::Apply(digest.clone()))
}

/// The message each task of `copies` is a copy of, in order; `none` for a task not found.
fn copies_of(world: &World, copies: &[&str]) -> Vec<String> {
    (copies.iter())
        .map(|copy| match world.task(&Id((*copy).to_owned())) {
            Some(found) => task::message(found).0.clone(),
            None => "none".to_owned(),
        })
        .collect()
}

/// The refusal `plan_ended`, carrying how the plan stopped waiting.
pub(super) fn ended(state: &str) -> Refusal {
    Refusal {
        values: Values::State(name(state)),
        ..refusal("plan_ended")
    }
}

/// The id `gated act-<n>`.
pub(super) fn gated(n: u32) -> Id {
    Id(format!("gated act-{n}"))
}

/// `who`'s release of its own registration, as its agent's seat.
pub(super) fn released(world: &mut World, who: &str) {
    let hold = registration(world, who);
    world.must(
        who,
        Some(seat("agent", who)),
        Stated::Release(Releasing::Hold(Release { hold })),
    );
}

/// An apply finds a plan by the seat it is made as and the digest it states, of its author's own
/// principal: any other, made as a seat its author holds, is refused `plan_digest`, carrying
/// nothing, and records nothing; one made as a seat its author does not hold is refused for the
/// seat first.
///
/// Scenario: ana registers `agent/eve` beside her own seat and plans `the notice` to the selection
/// of `agent/bo` and `agent/cy` as `agent/ana`; then ana applies a digest she never made as
/// `agent/ana`, and the plan's digest as `agent/eve`; bo applies the plan's digest as `agent/ana`
/// and as `agent/bo` (§5; §8.1).
///
/// Expected behavior:
/// - bo's apply as `agent/ana`, which he does not hold, is refused `not_holder`; each of the other
///   three `plan_digest`, under no rule, carrying nothing;
/// - nothing is recorded, and the plan still waits as it was made.
#[test]
fn an_apply_of_a_digest_its_author_did_not_plan_as_that_seat_is_refused_plan_digest() {
    let mut world = World::new(&AGENTS, &[]);
    let take = Take {
        seat: seat("agent", "eve"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    let digest = made_plan(&mut world, to(&["bo", "cy"], "the notice"));
    let made = waiting(&world, "gated act-1");
    let before = world.state.entries.len();

    let refused = [
        applied(&mut world, "ana", "ana", &Digest("sha:none".to_owned())),
        applied(&mut world, "ana", "eve", &digest),
        applied(&mut world, "bo", "ana", &digest),
        applied(&mut world, "bo", "bo", &digest),
    ];

    assert_eq!(
        refused,
        ["plan_digest", "plan_digest", "not_holder", "plan_digest"]
            .map(|code| Ok(Err(refusal(code))))
    );
    assert_eq!(world.state.entries.len(), before);
    assert_eq!(waiting(&world, "gated act-1"), made);
}

/// An apply made as a seat its author no longer holds is refused `not_holder` before its plan's
/// expiry falls due: what fell due on its author's own chain is recorded, and nothing of the plan,
/// which still waits until the courier ends it.
///
/// Scenario: in one space ana plans `x` to `agent/bo`, expiring at 50, releases her registration
/// and applies the plan at 100, and the courier passes then; in another, under a lease of 10 that
/// work breaks, ana plans `x` to `agent/bo` at 0 and applies it at 100 (§2; §5; §8.1, step 4).
///
/// Expected behavior:
/// - the first apply is refused `not_holder` and records nothing; the plan still waits as it was
///   made; the courier then records its `end`, `expired`, due at 50;
/// - the second is refused `not_holder` and records the `end`, `lapsed`, of ana's registration
///   due at 10, and nothing of the plan, which still waits.
#[test]
fn an_apply_as_a_seat_its_author_no_longer_holds_is_refused_not_holder_before_its_expiry() {
    let mut world = World::new(&AGENTS, &[]);
    let digest = made_plan(
        &mut world,
        Send {
            expires: Some(Time(50)),
            ..to(&["bo"], "x")
        },
    );
    let made = waiting(&world, "gated act-1");
    released(&mut world, "ana");
    let before = world.state.entries.len();
    world.now = Time(100);
    let mut lapsing = leased(10, None, &["ana", "bo"]);
    let lapsing_digest = made_plan(&mut lapsing, to(&["bo"], "x"));
    let hold = registration(&lapsing, "ana");
    let lapsing_before = lapsing.state.entries.len();
    lapsing.now = Time(100);

    let refused = applied(&mut world, "ana", "ana", &digest);
    let still = waiting(&world, "gated act-1");
    world.react().expect("a pass built");
    let lapsed = applied(&mut lapsing, "ana", "ana", &lapsing_digest);

    assert_eq!(refused, Ok(Err(refusal("not_holder"))));
    assert_eq!(still, made);
    assert_eq!(ends(&world, before), [end("expired", 50, 100, &gated(1))]);
    assert_eq!(lapsed, Ok(Err(refusal("not_holder"))));
    assert_eq!(
        ends(&lapsing, lapsing_before),
        [end("lapsed", 10, 100, &hold)]
    );
    assert_eq!(lapsing.state.entries.len(), lapsing_before + 1);
    assert_eq!(
        lapsing.state.facts.get(&gated(1)),
        Some(&Fact::Gated(munus_kernel::shape::act::Gated::Waiting(
            waiting(&lapsing, "gated act-1")
        )))
    );
}

/// An apply after its plan's expiry is refused `plan_ended`, `expired`, and records nothing of the
/// expiry, which is no fact of its author's own: the courier records it later, and an apply after
/// that is refused alike.
///
/// Scenario: ana plans `x` to `agent/bo`, expiring at 5; at 10 she applies it; the courier passes;
/// she applies it again (§5; §8.1, step 4; §8.2, step 2).
///
/// Expected behavior:
/// - the first apply is refused `plan_ended`, carrying the state `expired`, and records nothing;
///   the plan still waits as it was made;
/// - the courier records its `end`, `expired`, due at 5;
/// - the second apply is refused alike.
#[test]
fn an_apply_after_its_plans_expiry_is_refused_plan_ended_and_records_nothing_of_it() {
    let mut world = World::new(&AGENTS, &[]);
    let digest = made_plan(
        &mut world,
        Send {
            expires: Some(Time(5)),
            ..to(&["bo"], "x")
        },
    );
    let made = waiting(&world, "gated act-1");
    let before = world.state.entries.len();
    world.now = Time(10);

    let first = applied(&mut world, "ana", "ana", &digest);
    let recorded = world.state.entries.len();
    let still = waiting(&world, "gated act-1");
    world.react().expect("a pass built");
    let again = applied(&mut world, "ana", "ana", &digest);

    assert_eq!(first, Ok(Err(ended("expired"))));
    assert_eq!((recorded, still), (before, made));
    assert_eq!(ends(&world, before), [end("expired", 5, 10, &gated(1))]);
    assert_eq!(again, Ok(Err(ended("expired"))));
}

/// An apply's word is `apply`, and what it states is the pair `plan` and the digest it applies;
/// the entry it records as its own, where its plan passes, is a `send`.
///
/// Scenario: an apply of the digest `sha:1` (§1.1; §5; §7).
///
/// Expected behavior:
/// - its word is `apply`, the word of its own entry `send`;
/// - it declares nothing bare and the one pair `plan` with `sha:1`.
#[test]
fn an_apply_states_the_digest_it_applies_and_records_a_send() {
    let stated = Stated::Apply(Digest("sha:1".to_owned()));

    assert_eq!((stated.act(), stated.recorded()), (Act::Apply, Act::Send));
    assert_eq!(
        stated.declared(),
        Declared {
            said: Vec::new(),
            fields: vec![(name("plan"), Said::Digest(Digest("sha:1".to_owned())))],
            ..Declared::default()
        }
    );
}

/// An apply of a plan that passed is refused `plan_ended`, `passed`, and records nothing.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy`, applies it, and applies
/// it again under another id (§5).
///
/// Expected behavior:
/// - the first apply is admitted; the second is refused `plan_ended`, carrying the state `passed`,
///   and records nothing.
#[test]
fn an_apply_of_a_plan_that_passed_is_refused_plan_ended_passed() {
    let mut world = World::new(&AGENTS, &[]);
    let digest = made_plan(&mut world, to(&["bo", "cy"], "x"));

    let first = applied(&mut world, "ana", "ana", &digest);
    let before = world.state.entries.len();
    let again = applied(&mut world, "ana", "ana", &digest);

    assert!(first.is_ok_and(|came| came.is_ok()));
    assert_eq!(again, Ok(Err(ended("passed"))));
    assert_eq!(world.state.entries.len(), before);
}

/// A retry of an apply that passed, under its id, is answered with its first answer and appends
/// nothing, as a send's retry is.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy` and applies it under the id
/// `apply-1`, and then again under the same id and digest (§5; §8.1, step 2; §9, clause 3).
///
/// Expected behavior:
/// - the retry is a retry: its entry is the first apply's, its receipt the same, naming
///   `message-1`, the root of `task-1` and `task-2` (§4.7), and nothing is appended.
#[test]
fn a_retry_of_an_apply_that_passed_is_answered_with_its_first_answer() {
    let mut world = World::new(&AGENTS, &[]);
    let digest = made_plan(&mut world, to(&["bo", "cy"], "x"));
    let apply = made(
        "ana",
        Some(seat("agent", "ana")),
        "apply-1",
        Stated::Apply(digest),
    );

    let first = world.decided(&apply).expect("built").expect("admitted");
    let before = world.state.entries.len();
    let retry = world.decided(&apply).expect("built").expect("admitted");

    assert!(retry.retried);
    assert_eq!((&retry.act, &retry.receipt), (&first.act, &first.receipt));
    assert_eq!(
        first.receipt.map(|receipt| receipt.refers),
        Some(Referred::Message(Id("message-1".to_owned())))
    );
    assert_eq!(copies_of(&world, &["task-1", "task-2"]), ["message-1"; 2]);
    assert_eq!(world.state.entries.len(), before);
}

/// A plan cannot be withdrawn: a cancel that names its gated act is not admitted and changes nothing
/// of it, and it ends at its expiry, after which an apply is refused.
///
/// Scenario: ana plans `x` to `agent/bo`, expiring at 50; she cancels `gated act-1`; the courier
/// passes at 60; she applies the plan (§5; §7).
///
/// Expected behavior:
/// - the cancel is not admitted, and the plan still waits as it was made;
/// - the courier records its `end`, `expired`, due at 50;
/// - the apply is refused `plan_ended`, carrying the state `expired`.
#[test]
fn a_plan_cannot_be_withdrawn_and_ends_at_its_expiry() {
    let mut world = World::new(&AGENTS, &[]);
    let digest = made_plan(
        &mut world,
        Send {
            expires: Some(Time(50)),
            ..to(&["bo"], "x")
        },
    );
    let made = waiting(&world, "gated act-1");
    let before = world.state.entries.len();
    let cancel = Stated::Cancel(munus_kernel::acts::Canceling::Task(gated(1)));

    let canceled = world.act("ana", Some(seat("agent", "ana")), cancel);
    let still = waiting(&world, "gated act-1");
    world.now = Time(60);
    world.react().expect("a pass built");
    let apply = applied(&mut world, "ana", "ana", &digest);

    assert!(!canceled.as_ref().is_ok_and(Result::is_ok), "{canceled:?}");
    assert_eq!(still, made);
    assert_eq!(ends(&world, before), [end("expired", 50, 60, &gated(1))]);
    assert_eq!(apply, Ok(Err(ended("expired"))));
}

/// A plan made again under its seat and digest after it stopped waiting is a plan like any other:
/// its apply finds the new one, and passes.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy`, expiring at 200; the
/// courier passes at 300; she plans it again, with no expiry, and applies it (§5).
///
/// Expected behavior:
/// - the plan made again waits as `gated act-2`, under the same digest;
/// - the apply is admitted, opening `task-1` and `task-2`, and names their message, `message-1`;
///   `gated act-2` has passed while `gated act-1` stays ended.
#[test]
fn a_plan_made_again_after_it_ended_is_found_anew() {
    let mut world = World::new(&AGENTS, &[]);
    let first = made_plan(
        &mut world,
        Send {
            expires: Some(Time(200)),
            ..to(&["bo", "cy"], "x")
        },
    );
    world.now = Time(300);
    world.react().expect("a pass built");

    let again = made_plan(&mut world, to(&["bo", "cy"], "x"));
    let remade = waiting(&world, "gated act-2");
    let apply = applied(&mut world, "ana", "ana", &again);

    assert_eq!((&again, &remade.id), (&first, &gated(2)));
    assert_eq!(
        apply.map(|came| came.map(|verdict| verdict.receipt.map(|receipt| receipt.refers))),
        Ok(Ok(Some(Referred::Message(Id("message-1".to_owned())))))
    );
    assert_eq!(copies_of(&world, &["task-1", "task-2"]), ["message-1"; 2]);
    let positions: Vec<&str> = [gated(1), gated(2)]
        .iter()
        .map(|id| match world.state.facts.get(id) {
            Some(Fact::Gated(munus_kernel::shape::act::Gated::Waiting(_))) => "waiting",
            Some(Fact::Gated(munus_kernel::shape::act::Gated::Passed(_))) => "passed",
            Some(Fact::Gated(munus_kernel::shape::act::Gated::Ended(_))) => "ended",
            _ => "none",
        })
        .collect();
    assert_eq!(positions, ["ended", "passed"]);
}
