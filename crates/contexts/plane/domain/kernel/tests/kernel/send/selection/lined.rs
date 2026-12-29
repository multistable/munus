// SPDX-License-Identifier: Apache-2.0
//! A line over a selection (§4.7): held to the selection's size, and counting each address apart.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::on::Report;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::Fact;
use munus_kernel::shape::saying::{ClosingRule, Counted, Ending, Set};
use munus_kernel::shape::seats::Seat;

use super::{id, seats, selected};
use crate::saying::acts::{AGENTS, by, refusal};
use crate::saying::world::World;
use crate::talk::{principal, seat};

/// A line over a selection is held to its size: over a selection of one seat first, then its
/// number against the seats.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to selections under a
/// line, a table of cases: one seat under `one`; two seats under `k_of_n(3)`; two under
/// `k_of_n(0)`; and two under `k_of_n(2)` (§4.7's table: "a selection of 1, line `one`", "a
/// selection of 2, line `k_of_n(0)`").
///
/// Expected behavior:
/// - one seat under `one` is refused `line_over_one_copy`;
/// - two under `k_of_n(3)` are refused `line_past_copies`, and under `k_of_n(0)` `line_below_one`;
/// - two under `k_of_n(2)` are admitted.
#[test]
fn a_line_over_a_selection_is_held_to_its_size() {
    let cases = [
        (vec!["bo"], ClosingRule::One, Some("line_over_one_copy")),
        (
            vec!["bo", "cy"],
            ClosingRule::KOfN(3),
            Some("line_past_copies"),
        ),
        (
            vec!["bo", "cy"],
            ClosingRule::KOfN(0),
            Some("line_below_one"),
        ),
        (vec!["bo", "cy"], ClosingRule::KOfN(2), None),
    ];
    for (points, line, code) in cases {
        let mut world = World::new(&AGENTS, &[]);

        let came = by(
            &mut world,
            "ana",
            selected(&seats(&points), Some(line), 0, None),
        );

        match code {
            Some(code) => assert_eq!(came, Ok(Err(refusal(code))), "{line:?}"),
            None => assert!(matches!(came, Ok(Ok(_))), "{line:?}"),
        }
    }
}

/// A line over a selection counts each address apart, so one principal that completes the copies
/// at two addresses meets `all`.
///
/// Scenario: engine attends `agent/k1` and `agent/k2`, a registration of each; ana sends `x` to the
/// selection of the two under the line `all`; engine takes `task-1` as `agent/k1` and completes it
/// by a report, then takes `task-2` as `agent/k2` and completes it (§4.7: "the copies at different
/// addresses each on its own"; §13's `counted`).
///
/// Expected behavior:
/// - the set opens counting addresses, with nothing counted;
/// - after the first completion it is open, with engine counted at `agent/k1`;
/// - after the second it is closed `completed`, with engine counted at `agent/k1` and at
///   `agent/k2`.
#[test]
fn a_line_over_a_selection_counts_each_address_apart_so_one_principal_completing_both_meets_all() {
    let mut world = World::new(&["ana"], &[]);
    let (k1, k2) = (seat("agent", "k1"), seat("agent", "k2"));
    for at in [&k1, &k2] {
        let take = Take {
            seat: at.clone(),
            incarnation: None,
        };
        world.must("engine", None, Stated::Take(Taking::Seat(take)));
    }
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&[k1.clone(), k2.clone()], Some(ClosingRule::All), 0, None),
    );
    let opened = set(&world);
    let completes = |world: &mut World, at: &Seat, copy: &str| {
        world.must(
            "engine",
            Some(at.clone()),
            Stated::Take(Taking::Task(id(copy))),
        );
        let done = Stated::Report(Report {
            task: id(copy),
            completion: true,
        });
        world.must("engine", Some(at.clone()), done);
    };
    completes(&mut world, &k1, "task-1");
    let at_one = set(&world);

    completes(&mut world, &k2, "task-2");

    let engine = principal("engine");
    assert_eq!(
        munus_kernel::saying::set::tally(&opened).counted,
        Counted::Addresses(Vec::new())
    );
    assert!(munus_kernel::saying::set::open(&at_one));
    assert_eq!(
        munus_kernel::saying::set::tally(&at_one).counted,
        Counted::Addresses(vec![(k1.clone(), engine.clone())])
    );
    let Set::Closed(closed) = set(&world) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Completed);
    assert_eq!(
        closed.tally.counted,
        Counted::Addresses(vec![(k1, engine.clone()), (k2, engine)])
    );
}

/// A set over a selection counts each address once, with its principal, however often its copy's
/// ending is told.
///
/// Scenario: ana sends `x` to the selection of `agent/bo` and `agent/cy` under `all`; bo takes
/// `task-1` as `agent/bo` and completes it by a report; the set as it then stands is told the ending
/// of `task-1` again, by `saying::set::told` (§4.7: the copies at different addresses each on its
/// own, each once).
///
/// Expected behavior:
/// - bo at `agent/bo` is counted once;
/// - `task-1`'s ending was served to the set's tally both times.
#[test]
fn a_set_over_a_selection_counts_an_address_once_however_often_its_copy_s_ending_is_told() {
    let mut world = World::new(&AGENTS, &[]);
    let bo = seat("agent", "bo");
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo", "cy"]), Some(ClosingRule::All), 0, None),
    );
    world.must(
        "bo",
        Some(bo.clone()),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    let done = Stated::Report(Report {
        task: id("task-1"),
        completion: true,
    });
    world.must("bo", Some(bo.clone()), done);
    let copy = world.task(&id("task-1")).cloned().unwrap();

    let told = munus_kernel::saying::set::told(set(&world), &copy);

    let tally = munus_kernel::saying::set::tally(&told);
    assert_eq!(
        tally.counted,
        Counted::Addresses(vec![(bo, principal("bo"))])
    );
    assert_eq!(tally.served, [id("task-1"), id("task-1")]);
}

/// The set `set-1` as the space holds it.
fn set(world: &World) -> Set {
    match world.state.facts.get(&id("set-1")) {
        Some(Fact::Set(found)) => found.clone(),
        Some(
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_),
        )
        | None => panic!("no set"),
    }
}
