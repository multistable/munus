// SPDX-License-Identifier: Apache-2.0
//! A plan of a send (`--plan`, §5), decided by admission over a space that answers from its own
//! state: recorded gated and changing nothing until its author's own `apply` of its digest; its
//! checks at its making, which are a send's guards on messages and no lookup of its addresses; the
//! keys and the sight of a plan that waits; in `making`, what its making does not read and does
//! not build; and, in `apply`, its author's `apply` and its pass.

use munus_kernel::acts::Stated;
use munus_kernel::ledger::keys::{self, With};
use munus_kernel::project::{Seen, Thing};
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::saying::stamp;
use munus_kernel::shape::act::{
    Act, Form, Gated, Opens, Plan, PlanIndex, Turned as Kept, Waiting, Waits,
};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Counts, Digest, Fact, Generation, Id, Outcome, Time};
use munus_kernel::shape::machine::{Planned, Receipt, Referred};
use munus_kernel::shape::parties::{Author, Party};
use munus_kernel::shape::seats::Seat;

mod apply;
mod making;

use super::hops::{chain, hops};
use super::messages::said;
use super::selection::{repeated, seats};
use crate::saying::acts::{AGENTS, by, refusal, send};
use crate::saying::world::{World, digest, plan_digest};
use crate::talk::{kinds, lined, name, principal, seat};

/// A plan of `content` to `to`, stating nothing else.
pub(crate) fn planned(to: Addressed, content: &str) -> Send {
    Send {
        to,
        content: Digest(content.to_owned()),
        plan: true,
        ..send(&seat("agent", "bo"), Vec::new())
    }
}

/// A plan of `content` to the selection of the agents' seats of `points`, in order.
pub(crate) fn plan(points: &[&str], content: &str) -> Stated {
    Stated::Send(planned(Addressed::Selection(seats(points)), content))
}

/// What the digest of a plan of `content` by ana to the agents' seats of `points` covers, stating
/// nothing else.
fn form(points: &[&str], content: &str) -> Form {
    Form {
        seat: seat("agent", "ana"),
        to: seats(points),
        content: Digest(content.to_owned()),
        epoch: Generation(1),
        deadline: None,
        copies: 1,
        about: None,
        set: None,
        context: None,
    }
}

/// The gated act `id` the world holds, where it still waits.
pub(crate) fn waiting(world: &World, id: &str) -> Waiting {
    match world.state.facts.get(&Id(id.to_owned())) {
        Some(Fact::Gated(Gated::Waiting(found))) => found.clone(),
        other => panic!("no waiting gated act {id}: {other:?}"),
    }
}

/// The gated act `gated act-1` that ana's act `act` made as `agent/ana` at 0, waiting for `apply`
/// until a day after, opening `opened`.
fn anas(act: &Id, opened: Plan) -> Waiting {
    Waiting {
        id: Id("gated act-1".to_owned()),
        act: act.clone(),
        author: Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: None,
            chain: Vec::new(),
        },
        digest: Digest(format!("{}'s", act.0)),
        waits: Waits::Apply,
        expires: Time(86_400),
        admitted: Time(0),
        opens: Opens::Plan(opened),
    }
}

/// A plan of a selection is recorded gated: one entry, `send`, stating the word `plan`, its digest
/// and `[waits, apply]`, naming no fact; the gated act that waits, opening the plan; its index under
/// its seat and digest; what it appends to the guards on messages; and its answer.
///
/// Scenario: in a space of the agents ana, bo, cy and di, at 0, ana plans `the notice` to the
/// selection of `agent/bo` and `agent/cy`, in that order, with no lines but the repeats guard
/// (§5; §6.7; §8.1).
///
/// Expected behavior:
/// - its entry is `send`, said `plan`, with the pairs `plan` and its digest and `waits` and `apply`
///   in that order, outcome `gated`, naming no fact;
/// - its facts are the gated act `gated act-1` that waits for `apply` until 86,400, a day after its
///   admission, opening a plan of its form, the epoch 1 among it, whose deadline is 14 days on,
///   stamped at depth 1 under no parent and no turn; and its index under `agent/ana` and its digest;
/// - it appends 2 to ana's groups of the rate and of the burst, and 1 to each pair of ana's seat
///   and an address;
/// - its answer names the plan's digest, its count of 2, the epoch 1 and its selection's digest,
///   with no outcome;
/// - those two facts are all it makes: no message and no task.
#[test]
fn a_plan_of_a_selection_is_recorded_gated_and_makes_nothing_else() {
    let mut world = World::new(&AGENTS, &[]);
    let shaped = form(&["bo", "cy"], "the notice");
    let digested = plan_digest(&shaped);
    let selection = digest(&seats(&["bo", "cy"]));

    let made = world.must(
        "ana",
        Some(seat("agent", "ana")),
        plan(&["bo", "cy"], "the notice"),
    );

    let entry = made.act.as_ref().unwrap();
    assert_eq!(
        (
            entry.act,
            &entry.declared.said,
            &entry.declared.fields,
            entry.outcome
        ),
        (
            Act::Send,
            &vec![Said::Name(name("plan"))],
            &vec![
                (name("plan"), Said::Digest(digested.clone())),
                (name("waits"), Said::Waits(Waits::Apply)),
            ],
            Outcome::Gated,
        )
    );
    assert_eq!(entry.effects, []);
    let opened = Plan {
        form: shaped,
        digest: digested.clone(),
        selection: selection.clone(),
        deadline: Time(14 * 86_400),
        parent: None,
        stamp: stamp::stamped(None),
        turn: None,
    };
    assert_eq!(
        made.facts,
        [
            Fact::Gated(Gated::Waiting(anas(&entry.id, opened))),
            Fact::PlanIndex(PlanIndex {
                seat: seat("agent", "ana"),
                digest: digested.clone(),
                gated: Id("gated act-1".to_owned()),
            }),
        ]
    );
    assert_eq!(
        made.measures,
        said(
            "ana",
            2,
            &[("agent/ana", "agent/bo"), ("agent/ana", "agent/cy")]
        )
    );
    assert_eq!(
        made.receipt,
        Some(Receipt {
            refers: Referred::Plan(Planned {
                digest: digested,
                count: 2,
                epoch: Generation(1),
                selection,
            }),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
}

/// A plan to one seat is a plan of a selection of that seat: the same form, so the same digest, a
/// count of 1, and the selection of that one seat.
///
/// Scenario: ana plans `one` to `agent/bo` in one space, and to the selection of `agent/bo` alone
/// in another (§5).
///
/// Expected behavior:
/// - both are gated, and their answers are equal: the digest of the form to `[agent/bo]`, a count
///   of 1, the epoch 1, and the digest of the selection of `agent/bo`.
#[test]
fn a_plan_to_one_seat_is_a_plan_of_a_selection_of_that_seat() {
    let answered = |to: Addressed| {
        let mut world = World::new(&AGENTS, &[]);
        let made = world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(planned(to, "one")),
        );
        made.receipt.expect("an answer").refers
    };

    let one = answered(Addressed::Seat(seat("agent", "bo")));
    let selected = answered(Addressed::Selection(seats(&["bo"])));

    assert_eq!(one, selected);
    assert_eq!(
        one,
        Referred::Plan(Planned {
            digest: plan_digest(&form(&["bo"], "one")),
            count: 1,
            epoch: Generation(1),
            selection: digest(&seats(&["bo"])),
        })
    );
}

/// A plan's making looks up nothing of its addresses: it reads its author's seat and chain, the
/// rules, its group of the repeats guard at each address, the revision, the id of its gated act,
/// its digest and its selection's, and the turn open at its seat; never an address's holders, role
/// or registrations.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy` (§5: no lookups at its
/// making).
///
/// Expected behavior:
/// - its rounds ask, in order: the principal; the entry under the act's id; the chain, the role
///   and the holders of `agent/ana`, the rules, the repeats guard's group at each address, the
///   revision, the id of its gated act, its digest and its selection's; then the turn open at
///   ana's seat.
#[test]
fn a_plans_making_looks_up_nothing_of_its_addresses() {
    let world = World::new(&AGENTS, &[]);

    let rounds = world.rounds("ana", Some(seat("agent", "ana")), plan(&["bo", "cy"], "x"));

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Measure Revision Made PlanDigest Digest",
            "OpenTurn",
        ]
    );
}

/// A plan is refused by `hops` when it is made, as a send under the same turn would be.
///
/// Scenario: the line on hops at 1; ana sends `k1` to bo under no turn, opening `task-1`, which bo
/// takes and pulls in `u1`; bo plans `onward` to the selection of `agent/cy` and `agent/ana` under
/// `u1` (§5; §6.7).
///
/// Expected behavior:
/// - bo's plan is refused `hops`, under the guard `hops`, and no gated act is made.
#[test]
fn a_plan_is_refused_by_hops_when_it_is_made() {
    let mut world = chain(
        1,
        vec![lined("hops", munus_kernel::shape::rules::Bound::Count(1))],
    );
    let onward = Send {
        turn: Some(Turned::Turn(name("u1"))),
        ..planned(Addressed::Selection(seats(&["cy", "ana"])), "onward")
    };

    let refused = by(&mut world, "bo", Stated::Send(onward));

    assert_eq!(refused, Ok(Err(hops())));
    assert!(world.state.plans.is_empty());
}

/// A plan's turn is read before the repeats guard: a plan that repeats a waiting plan under a turn
/// that is not open is refused for its turn.
///
/// Scenario: ana plans `the notice` to the selection of `agent/bo` and `agent/cy`, and then plans
/// it again under `none-such`, a turn not open (§6.7; §10).
///
/// Expected behavior:
/// - the first is gated; the second is refused `no_such_turn`, under no rule.
#[test]
fn a_plans_turn_comes_before_repeats() {
    let mut world = World::new(&AGENTS, &[]);
    let again = Send {
        turn: Some(Turned::Turn(name("none-such"))),
        ..planned(Addressed::Selection(seats(&["bo", "cy"])), "the notice")
    };

    let first = world.must(
        "ana",
        Some(seat("agent", "ana")),
        plan(&["bo", "cy"], "the notice"),
    );
    let refused = by(&mut world, "ana", Stated::Send(again));

    assert_eq!(first.act.map(|entry| entry.outcome), Ok(Outcome::Gated));
    assert_eq!(refused, Ok(Err(refusal("no_such_turn"))));
}

/// A plan that repeats a waiting plan is refused `repeat` when it is made, and so is a send of what
/// it says to one of its addresses: a plan that waits counts for the repeats guard at each of its
/// addresses, about nothing, since its admission.
///
/// Scenario: ana plans `the notice` to the selection of `agent/bo` and `agent/cy`; then plans it
/// again; then sends `the notice` to `agent/cy`; then plans it to `agent/di` (§5; §6.7).
///
/// Expected behavior:
/// - the second plan is refused `repeat`, under the guard `repeats`, naming `agent/bo`, the first
///   of its 2 addresses where the waiting plan counts; the send, naming `agent/cy`, of a count of 1;
/// - the plan to `agent/di` is gated: the waiting plan counts at its own addresses alone.
#[test]
fn a_plan_that_repeats_a_waiting_plan_is_refused_when_it_is_made() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        plan(&["bo", "cy"], "the notice"),
    );
    let to_cy = Send {
        content: Digest("the notice".to_owned()),
        ..send(&seat("agent", "cy"), Vec::new())
    };

    let again = by(&mut world, "ana", plan(&["bo", "cy"], "the notice"));
    let sent = by(&mut world, "ana", Stated::Send(to_cy));
    let elsewhere = by(&mut world, "ana", plan(&["di"], "the notice"));

    assert_eq!(again, Ok(Err(repeated(seat("agent", "bo"), 2))));
    assert_eq!(sent, Ok(Err(repeated(seat("agent", "cy"), 1))));
    assert!(matches!(elsewhere, Ok(Ok(_))), "{elsewhere:?}");
}

/// A plan about a fact is read by the repeats guard about nothing, as it counts there: what it is
/// about is read at its pass.
///
/// Scenario: ana sends `x` to cy, opening `task-1`, about nothing; then plans `x` to the selection
/// of `agent/cy` about `task-1` (§5; §6.7).
///
/// Expected behavior:
/// - the plan is refused `repeat`, under the guard `repeats`, naming `agent/cy`, of a count of 1.
#[test]
fn a_plan_about_a_fact_is_read_by_the_repeats_guard_about_nothing() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "cy"), Vec::new())),
    );
    let about = Send {
        about: Some(Topic::Task(Id("task-1".to_owned()))),
        ..planned(Addressed::Selection(seats(&["cy"])), "x")
    };

    let refused = by(&mut world, "ana", Stated::Send(about));

    assert_eq!(refused, Ok(Err(repeated(seat("agent", "cy"), 1))));
}

/// A plan made as a seat its author does not hold is refused `not_holder`, before anything of the
/// plan is read.
///
/// Scenario: bo plans `x` to the selection of `agent/cy`, made as `agent/ana` (§8.1, step 3).
///
/// Expected behavior:
/// - it is refused `not_holder`, under no rule.
#[test]
fn a_plan_made_as_a_seat_its_author_does_not_hold_is_refused() {
    let mut world = World::new(&AGENTS, &[]);

    let refused = world.act("bo", Some(seat("agent", "ana")), plan(&["cy"], "x"));

    assert_eq!(refused, Ok(Err(refusal("not_holder"))));
}

/// A plan that waits is found by its parties, which are its author's seat alone, and counts for
/// the repeats guard at each of its addresses, about nothing, once, since its admission; it falls
/// due at its expiry.
///
/// Scenario: at 0, ana plans `x` to the selection of `agent/bo` and `agent/cy` (§5; §6.7).
///
/// Expected behavior:
/// - its keys name `agent/ana` alone as a party, cover and are found within no region, fall due at
///   86,400, and count in the repeats guard's group of ana's seat, each address and `x`, about
///   nothing, once as `gated act-1`, since 0.
#[test]
fn a_waiting_plans_parties_are_its_authors_seat_alone() {
    let mut world = World::new(&AGENTS, &[]);
    world.must("ana", Some(seat("agent", "ana")), plan(&["bo", "cy"], "x"));
    let found = Fact::Gated(Gated::Waiting(waiting(&world, "gated act-1")));

    let keyed = keys::of(
        &found,
        &With {
            role: None,
            message: None,
        },
    );

    let counted = |to: &str| Counts {
        measure: munus_kernel::rules::guards::repeats(),
        group: munus_kernel::rules::guards::group(
            &seat("agent", "ana"),
            &seat("agent", to),
            &Digest("x".to_owned()),
            None,
        ),
        once: Id("gated act-1".to_owned()),
        since: Time(0),
    };
    assert_eq!(keyed.parties, [Party::Seat(seat("agent", "ana"))]);
    assert!(keyed.regions.is_empty() && keyed.within.is_empty());
    assert_eq!(keyed.due, Some(Time(86_400)));
    assert_eq!(keyed.counts, [counted("bo"), counted("cy")]);
}

/// An address of a plan that waits does not see it: no party of it names the address, and a plan
/// waits on its author's own `apply`, so nobody's record lets it pass and only its author sees it.
///
/// Scenario: ana plans `x` to the selection of `agent/bo` and `agent/cy`; bo reads the gated act
/// as `agent/bo`, and `gated act-9`, which names nothing; ana reads the act as `agent/ana` (§5;
/// §8.3).
///
/// Expected behavior:
/// - bo's read of the act equals his read of `gated act-9`, which is nothing;
/// - ana sees the act whole.
#[test]
fn an_address_of_a_waiting_plan_does_not_see_it() {
    let mut world = World::new(&AGENTS, &[]);
    world.must("ana", Some(seat("agent", "ana")), plan(&["bo", "cy"], "x"));
    let id = Id("gated act-1".to_owned());

    let bo = world.reading("bo", &seat("agent", "bo"), Thing::Gated(id.clone()));
    let none = world.reading(
        "bo",
        &seat("agent", "bo"),
        Thing::Gated(Id("gated act-9".into())),
    );
    let ana = world.reading("ana", &seat("agent", "ana"), Thing::Gated(id));

    assert_eq!(bo, none);
    assert_eq!(none, Ok(Seen::Nothing));
    assert_eq!(
        ana,
        Ok(Seen::Gated(Gated::Waiting(waiting(&world, "gated act-1"))))
    );
}

/// A plan states its turn when it is made, and keeps it, with the task it gave it as its parent.
///
/// Scenario: ana sends `k1` to bo under no turn, opening `task-1`, which bo takes and pulls in
/// `u1`; bo plans `onward` to the selection of `agent/cy` under `u1` (§5; §10).
///
/// Expected behavior:
/// - its entry states `plan`, then `turn` `u1`, then `waits`;
/// - its plan keeps `task-1` as its parent, the turn `u1`, and is stamped at depth 2.
#[test]
fn a_plan_keeps_its_turn_and_its_parent_from_its_making() {
    let mut world = chain(1, Vec::new());
    let onward = Send {
        turn: Some(Turned::Turn(name("u1"))),
        ..planned(Addressed::Selection(seats(&["cy"])), "onward")
    };

    let made = world.must("bo", Some(seat("agent", "bo")), Stated::Send(onward));

    let entry = made.act.as_ref().unwrap();
    let words: Vec<&str> = (entry.declared.fields.iter())
        .map(|(word, _)| word.0.as_str())
        .collect();
    assert_eq!(words, ["plan", "turn", "waits"]);
    let Opens::Plan(opened) = waiting(&world, "gated act-1").opens else {
        panic!("the act opens no plan");
    };
    assert_eq!(opened.parent, Some(Id("task-1".to_owned())));
    assert_eq!(opened.turn, Some(Kept::Turn(name("u1"))));
    assert_eq!(opened.stamp.depth, 2);
}

/// The index under a seat and a digest names the plan that seat last made under it: a plan made
/// again once the first stopped waiting replaces it.
///
/// Scenario: at 0, ana plans `x` to the selection of `agent/bo`; the courier passes at 86,400, its
/// expiry; ana plans it again (§5).
///
/// Expected behavior:
/// - after the first, the index names `gated act-1`; the courier ends it `expired`;
/// - the second is gated as `gated act-2`, and the index names it.
#[test]
fn a_plan_made_again_after_its_first_ended_replaces_its_index() {
    let mut world = World::new(&AGENTS, &[]);
    world.must("ana", Some(seat("agent", "ana")), plan(&["bo"], "x"));
    let key = (seat("agent", "ana"), plan_digest(&form(&["bo"], "x")));
    let first = world.state.plans.get(&key).cloned();
    world.now = Time(86_400);
    world.react().expect("a pass built");

    world.must("ana", Some(seat("agent", "ana")), plan(&["bo"], "x"));

    assert_eq!(first, Some(Id("gated act-1".to_owned())));
    assert!(matches!(
        world.state.facts.get(&Id("gated act-1".to_owned())),
        Some(Fact::Gated(Gated::Ended(_)))
    ));
    assert_eq!(
        world.state.plans.get(&key),
        Some(&Id("gated act-2".to_owned()))
    );
}

/// The seat a plan is made as is a party of its digest: the same plan made as another seat is
/// another plan, under another index.
///
/// Scenario: ana and bo each plan `x` to the selection of `agent/cy` (§5).
///
/// Expected behavior:
/// - both are gated, under two digests, each indexed under its own seat.
#[test]
fn the_same_plan_made_as_another_seat_is_another_plan() {
    let mut world = World::new(&AGENTS, &[]);

    world.must("ana", Some(seat("agent", "ana")), plan(&["cy"], "x"));
    world.must("bo", Some(seat("agent", "bo")), plan(&["cy"], "x"));

    let indexed: Vec<(&Seat, &Id)> = (world.state.plans.iter())
        .map(|((at, _), id)| (at, id))
        .collect();
    assert_eq!(
        indexed,
        [
            (&seat("agent", "ana"), &Id("gated act-1".to_owned())),
            (&seat("agent", "bo"), &Id("gated act-2".to_owned())),
        ]
    );
    let digests: Vec<&Digest> = (world.state.plans.keys()).map(|(_, found)| found).collect();
    assert_ne!(digests[0], digests[1]);
}
