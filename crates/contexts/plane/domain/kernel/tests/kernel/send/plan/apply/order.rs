// SPDX-License-Identifier: Apache-2.0
//! The order of an apply's refusals where two hold at once (§5; §8.1, "Which refusal"): the seat it
//! is made as before the plan it names, what fell due on its author's chain recorded before a plan
//! is found missing, and the plan before how it stands; and the property that an apply opens
//! exactly its plan's addresses, in their order, or none.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::machine::Referred;
use munus_kernel::shape::seats::{Breaks, Lease, Match, Places, Seat};

use super::{applied, ended, made_plan, released, to};
use crate::saying::acts::{AGENTS, refusal};
use crate::saying::world::World;
use crate::send::selection::seats;
use crate::talk::{declaration, name, seat};
use crate::time::react::{end, ends, registration};

/// The points of the seats a property's selections are drawn from.
const POOL: [&str; 5] = ["bo", "cy", "di", "eve", "fay"];

/// Returns every selection of 1 to 4 distinct points of [`POOL`], each in every order.
fn orders() -> Vec<Vec<&'static str>> {
    let mut all: Vec<Vec<&'static str>> = vec![Vec::new()];
    let mut found = Vec::new();
    for _ in 0..4 {
        all = all
            .iter()
            .flat_map(|drawn| {
                POOL.iter()
                    .filter(|point| !drawn.contains(point))
                    .map(|point| {
                        let mut longer = drawn.clone();
                        longer.push(point);
                        longer
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        found.extend(all.iter().cloned());
    }
    found
}

/// An apply opens exactly the tasks its plan counted, one at each of its addresses in their order,
/// or none: where a check fails at its pass, nothing opens at any address.
///
/// Scenario: for every selection of 1 to 4 of the agents' seats of bo, cy, di, eve and fay, in
/// every order, ana plans `x` to it, once plainly and once stating 2 copies, which a selection does
/// not take, and applies it, each in a space of its own (§4.7; §5).
///
/// Expected behavior:
/// - there are 205 selections;
/// - each plain plan's apply opens one task at each address, in the order of the selection, each
///   a copy of one message, and answers with their root: the one task, or that message (§4.7);
/// - each plan stating copies opens none.
#[test]
fn an_apply_opens_exactly_its_plans_addresses_in_order_or_none() {
    let space = World::new(&AGENTS, &[]);
    let selections = orders();

    assert_eq!(selections.len(), 205);
    for points in selections {
        for copies in [1, 2] {
            let mut world = space.clone();
            let plan = made_plan(
                &mut world,
                Send {
                    copies,
                    ..to(&points, "x")
                },
            );

            let came = applied(&mut world, "ana", "ana", &plan);

            let verdict = came.expect("built").expect("admitted");
            let opened: Vec<(Id, Seat, Id)> = (verdict.facts.iter())
                .filter_map(task::of)
                .map(|found| {
                    let message = task::message(found).clone();
                    (task::id(found).clone(), task::to(found).clone(), message)
                })
                .collect();
            let addresses: Vec<Seat> = opened.iter().map(|(_, at, _)| at.clone()).collect();
            let want = if copies == 1 {
                seats(&points)
            } else {
                Vec::new()
            };
            assert_eq!(addresses, want, "{points:?}, {copies} copies");
            assert_eq!(world.tasks().len(), want.len(), "{points:?}, {copies}");
            let answered = verdict.receipt.map(|receipt| receipt.refers);
            let root = match opened.as_slice() {
                [] => None,
                [(one, _, _)] => Some(Referred::One(one.clone())),
                [(_, _, message), rest @ ..] => {
                    assert!(rest.iter().all(|(_, _, of)| of == message), "{points:?}");
                    Some(Referred::Message(message.clone()))
                }
            };
            assert_eq!(answered, root, "{points:?}, {copies} copies");
        }
    }
}

/// The seat an apply is made as comes before whose plan it finds, as before any lookup: an author
/// that does not hold the seat is refused `not_holder`, whether it applies a digest it never made
/// or another's plan.
///
/// Scenario: ana plans `x` to `agent/bo` and releases her registration; she applies a digest she
/// never made as `agent/ana`; bo, who holds `agent/ana` neither, applies ana's plan as `agent/ana`
/// (§5; §8.1, "Which refusal").
///
/// Expected behavior:
/// - both are refused `not_holder`, not `plan_digest`.
#[test]
fn the_seat_an_apply_is_made_as_comes_before_whose_plan_it_is() {
    let mut world = World::new(&AGENTS, &[]);
    let plan = made_plan(&mut world, to(&["bo"], "x"));
    released(&mut world, "ana");

    let never = applied(&mut world, "ana", "ana", &Digest("sha:none".to_owned()));
    let anothers = applied(&mut world, "bo", "ana", &plan);

    assert_eq!(never, Ok(Err(refusal("not_holder"))));
    assert_eq!(anothers, Ok(Err(refusal("not_holder"))));
}

/// The seat an apply is made as comes before how its plan stands: an author that holds the seat no
/// longer is refused `not_holder`, whether its plan passed or its expiry has come.
///
/// Scenario: in one space ana plans `x` to `agent/bo`, applies it, releases her registration and
/// applies it again; in another she plans `x` to `agent/bo`, expiring at 5, releases her
/// registration, and applies it at 10 (§5; §8.1).
///
/// Expected behavior:
/// - both later applies are refused `not_holder`, not `plan_ended`.
#[test]
fn the_seat_an_apply_is_made_as_comes_before_how_its_plan_stands() {
    let mut passed = World::new(&AGENTS, &[]);
    let plan = made_plan(&mut passed, to(&["bo"], "x"));
    applied(&mut passed, "ana", "ana", &plan)
        .expect("built")
        .expect("admitted");
    released(&mut passed, "ana");
    let mut expired = World::new(&AGENTS, &[]);
    let expiring = made_plan(
        &mut expired,
        Send {
            expires: Some(Time(5)),
            ..to(&["bo"], "x")
        },
    );
    released(&mut expired, "ana");
    expired.now = Time(10);

    let after_pass = applied(&mut passed, "ana", "ana", &plan);
    let after_expiry = applied(&mut expired, "ana", "ana", &expiring);

    assert_eq!(after_pass, Ok(Err(refusal("not_holder"))));
    assert_eq!(after_expiry, Ok(Err(refusal("not_holder"))));
}

/// The plan an apply finds comes before how the plan stands: an apply of a plan that passed, made
/// as a seat its author holds that did not make it, is refused `plan_digest`, and its author's as
/// the seat that made it `plan_ended`; another principal's, as a seat it does not hold, is refused
/// for the seat first.
///
/// Scenario: ana registers `agent/eve` beside her own seat, plans `x` to `agent/bo` as `agent/ana`
/// and applies it; bo applies it as `agent/ana`; ana applies it as `agent/eve`, then as
/// `agent/ana` again (§5; §8.1).
///
/// Expected behavior:
/// - bo's apply is refused `not_holder`; ana's as `agent/eve` `plan_digest`; ana's as `agent/ana`
///   `plan_ended`, carrying the state `passed`.
#[test]
fn the_plan_an_apply_finds_comes_before_how_it_stands() {
    let mut world = World::new(&AGENTS, &[]);
    let eve = Take {
        seat: seat("agent", "eve"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(eve)));
    let plan = made_plan(&mut world, to(&["bo"], "x"));
    applied(&mut world, "ana", "ana", &plan)
        .expect("built")
        .expect("admitted");

    let anothers = applied(&mut world, "bo", "ana", &plan);
    let elsewhere = applied(&mut world, "ana", "eve", &plan);
    let own = applied(&mut world, "ana", "ana", &plan);

    assert_eq!(anothers, Ok(Err(refusal("not_holder"))));
    assert_eq!(elsewhere, Ok(Err(refusal("plan_digest"))));
    assert_eq!(own, Ok(Err(ended("passed"))));
}

/// An apply of a digest its author never planned is refused `plan_digest` once what fell due on
/// its author's own chain is recorded: of the two registrations that cover the seat it is made
/// as, one has ended, and the other still holds the seat.
///
/// Scenario: the owner declares `agent`, matched by prefix, with two places and a lease of 30 that
/// work breaks; ana registers the region `agent/ana` at 0 and its key `agent/ana/k` at 20; at 40,
/// past the region's lease and within the key's, she applies the digest `sha:none`, which she
/// never planned, as `agent/ana/k` (§3.2; §8.1, step 4, and "Which refusal").
///
/// Expected behavior:
/// - the apply is refused `plan_digest`;
/// - all it records is the region's `end`, `lapsed`, due at 30.
#[test]
fn an_apply_of_a_digest_never_planned_records_first_what_fell_due_on_its_authors_chain() {
    let mut world = World::default();
    let mut agent = declaration();
    agent.matching = Some(Match::Prefix);
    agent.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    agent.lease = Some(Lease {
        silence: Time(30),
        breaks: Breaks::Work,
    });
    agent.keepalive = Some(false);
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: agent,
        }),
    );
    let region = Take {
        seat: seat("agent", "ana"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(region)));
    let lapsing = registration(&world, "ana");
    world.now = Time(20);
    let key = Take {
        seat: seat("agent", "ana/k"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(key)));
    world.now = Time(40);
    let before = world.state.entries.len();

    let refused = applied(&mut world, "ana", "ana/k", &Digest("sha:none".to_owned()));

    assert_eq!(refused, Ok(Err(refusal("plan_digest"))));
    assert_eq!(ends(&world, before), [end("lapsed", 30, 40, &lapsing)]);
    assert_eq!(world.state.entries.len(), before + 1);
}
