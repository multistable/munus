// SPDX-License-Identifier: Apache-2.0
//! Whose a custody is (§4.3, §4.4, §4.7): the principal that took it, as the seat it took it as,
//! and no other principal at that seat.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::on::{self, Refuse};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Generation};
use munus_kernel::shape::parties::Runtime;
use munus_kernel::shape::seats::{Eligible, Places};
use munus_kernel::shape::task::Custodian;

use crate::saying::acts::{one, refusal};
use crate::saying::guards::at_a_cap;
use crate::saying::world::{Came, World};
use crate::talk::{declaration, name, principal, seat};

/// Each kind of custodian is the same principal at the same seat it took the task as, and no
/// other: neither the same principal at another seat, nor another principal at the same seat or
/// another.
///
/// Scenario: a custody taken by bo as `agent/k1`, once by its runtime at that agent's seat and
/// once at a seat that parties hold, by that agent's seat with its principal (§4.4, §4.7); each
/// asked of bo at `agent/k1`, bo at `agent/k2`, cy at `agent/k1` and cy at `agent/k2`.
///
/// Expected behavior:
/// - for each kind, bo at `agent/k1` is the custodian;
/// - for each kind, the three others are not.
#[test]
fn a_custody_is_its_taker_s_at_the_seat_it_took_it_as_and_no_one_else_s() {
    let runtime = Custodian::Runtime(Runtime {
        principal: principal("bo"),
        seat: seat("agent", "k1"),
        incarnation: Generation(1),
    });
    let at_a_seat = Custodian::Seat {
        seat: seat("agent", "k1"),
        principal: principal("bo"),
    };
    let asked = [("bo", "k1"), ("bo", "k2"), ("cy", "k1"), ("cy", "k2")];

    let table: Vec<Vec<bool>> = [&runtime, &at_a_seat]
        .iter()
        .map(|custodian| {
            asked
                .iter()
                .map(|(who, at)| on::is(custodian, &principal(who), &seat("agent", at)))
                .collect()
        })
        .collect();

    assert_eq!(
        table,
        [[true, false, false, false], [true, false, false, false]]
    );
}

/// Returns the world where `agent` of two places and `review` are declared; bo and cy each register
/// `agent/k1`, and bo binds `review/space` as `agent/k1`; ana registers `agent/ana` and sends `x`
/// to `review/space`, where nobody has taken it.
fn sent_to_review() -> World {
    let mut world = World::default();
    let mut agent = declaration();
    agent.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let mut review = declaration();
    review.keys = Some(false);
    review.eligible = Some(Eligible::Any);
    for (role, declared) in [("agent", agent), ("review", review)] {
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role {
                name: name(role),
                declaration: declared,
            }),
        );
    }
    let take = |at: &str, point: &str| {
        Stated::Take(Taking::Seat(Take {
            seat: seat(at, point),
            incarnation: None,
        }))
    };
    world.must("bo", None, take("agent", "k1"));
    world.must("cy", None, take("agent", "k1"));
    world.must("bo", Some(seat("agent", "k1")), take("review", "space"));
    world.must("ana", None, take("agent", "ana"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Seat(seat("review", "space")),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        }),
    );
    world
}

/// A refusal of the task at `review/space`, made by `who` as `agent/k1`.
fn refuse(world: &mut World, who: &str) -> Came {
    world.act(
        who,
        Some(seat("agent", "k1")),
        Stated::Refuse(Refuse {
            task: one(),
            reason: None,
        }),
    )
}

/// A task one holder took at a seat that parties hold is that holder's alone: another principal
/// that attends the same agent's seat, and so holds the seat too, is refused `not_custodian`.
///
/// Scenario: `agent` of two places and `review` declared; bo and cy each register `agent/k1`, and
/// bo binds `review/space` as `agent/k1`; ana registers `agent/ana` and sends `x` to
/// `review/space`; bo takes it as `agent/k1`; cy refuses it as `agent/k1` (§4.3, §4.5, §4.7).
///
/// Expected behavior:
/// - cy's refusal is refused `not_custodian`.
#[test]
fn a_task_one_holder_took_at_a_seat_that_parties_hold_is_not_another_holder_s() {
    let mut world = sent_to_review();
    world.must(
        "bo",
        Some(seat("agent", "k1")),
        Stated::Take(Taking::Task(one())),
    );

    let refused = refuse(&mut world, "cy");

    assert_eq!(refused, Ok(Err(refusal("not_custodian"))));
}

/// At a seat that parties hold, only a holder that has taken a task may refuse it, whose before
/// what state: a holder that has not is refused `not_custodian` even where the task waits at a
/// cap, and only an act it may make on the task is told `gated`.
///
/// Scenario: as above, bo holding `review/space` as `agent/k1`, and ana's task there, which nobody
/// has taken, put as waiting at a cap; bo refuses it as `agent/k1`, then takes it (§4.4, §4.5,
/// §8.1).
///
/// Expected behavior:
/// - bo's refusal is refused `not_custodian`;
/// - bo's take is refused `gated`.
#[test]
fn a_holder_that_has_not_taken_a_task_at_a_cap_at_a_seat_that_parties_hold_may_not_refuse_it() {
    let mut world = sent_to_review();
    at_a_cap(&mut world);

    let refused = refuse(&mut world, "bo");
    let taken = world.act(
        "bo",
        Some(seat("agent", "k1")),
        Stated::Take(Taking::Task(one())),
    );

    assert_eq!(refused, Ok(Err(refusal("not_custodian"))));
    assert_eq!(taken, Ok(Err(refusal("gated"))));
}
