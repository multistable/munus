// SPDX-License-Identifier: Apache-2.0
//! What a selection refused at one of its addresses names (§4.7, §6.7): the first address it turned
//! on, in the order it states them, and, past the repeats guard, how many of its addresses are past
//! it, counting the copies from the seat the send is made as alone.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::seats::take::Take;

use super::{repeated, seats, selected, twice};
use crate::saying::acts::{AGENTS, by};
use crate::saying::world::World;
use crate::talk::{kinds, seat};

/// A selection past the repeats guard at several of its addresses names the first of them in its
/// own order, and how many of its addresses are past it.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to the selection of
/// `agent/bo` and `agent/cy`, which opens a task at each, each unattended; then sends `x` to the
/// selection of `agent/di`, `agent/cy` and `agent/bo`; then to the selection of `agent/bo` and
/// `agent/cy` again (§6.7).
///
/// Expected behavior:
/// - the second is refused `repeat`, under the guard `repeats`, naming `agent/cy`, the first of
///   its own addresses that holds a copy, of a count of 2;
/// - the third is refused alike, naming `agent/bo`, of a count of 2, every address it names;
/// - neither opens a task: the space holds the first send's two tasks alone.
#[test]
fn a_selection_past_the_repeats_guard_names_its_first_such_address_and_how_many_are() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo", "cy"]), None, 0, None),
    );

    let some = by(
        &mut world,
        "ana",
        selected(&seats(&["di", "cy", "bo"]), None, 0, None),
    );
    let every = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "cy"]), None, 0, None),
    );

    assert_eq!(some, Ok(Err(repeated(seat("agent", "cy"), 2))));
    assert_eq!(every, Ok(Err(repeated(seat("agent", "bo"), 2))));
    assert_eq!(world.tasks().len(), 2);
}

/// The repeats guard's address and count rest on copies from the seat the send is made as alone:
/// a copy its principal sent as another seat is no copy of its own, and is not counted.
///
/// Scenario: in a space of the agents ana, bo, cy and di, where ana also takes `agent/aux`, ana
/// sends `x` to `agent/cy` as `agent/ana`, and to the selection of `agent/bo` and `agent/di` as
/// `agent/aux`; then, as `agent/ana`, sends `x` to the selection of `agent/bo`, `agent/cy` and
/// `agent/di` (§6.7; §8.3).
///
/// Expected behavior:
/// - it is refused `repeat`, naming `agent/cy`, of a count of 1: the copies at `agent/bo` and
///   `agent/di` are `agent/aux`'s.
#[test]
fn a_copy_from_another_seat_of_the_same_principal_is_not_counted_for_the_repeats_guard() {
    let mut world = World::new(&AGENTS, &[]);
    let aux = Take {
        seat: seat("agent", "aux"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(aux)));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["cy"]), None, 0, None),
    );
    world.must(
        "ana",
        Some(seat("agent", "aux")),
        selected(&seats(&["bo", "di"]), None, 0, None),
    );

    let again = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "cy", "di"]), None, 0, None),
    );

    assert_eq!(again, Ok(Err(repeated(seat("agent", "cy"), 1))));
}

/// A selection that names several seats twice is refused naming the one whose second mention
/// comes first, which need not be the one named first.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to the selection of
/// `agent/bo`, `agent/cy`, `agent/cy` and `agent/bo` (§4.7).
///
/// Expected behavior:
/// - it is refused `selection_repeats`, naming `agent/cy`, and opens nothing.
#[test]
fn a_selection_that_names_seats_twice_names_the_one_whose_second_mention_comes_first() {
    let mut world = World::new(&AGENTS, &[]);

    let came = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "cy", "cy", "bo"]), None, 0, None),
    );

    assert_eq!(came, Ok(Err(twice(seat("agent", "cy")))));
    assert_eq!(world.tasks().len(), 0);
}

/// A selection refused `repeat` asks the very rounds a send that lands asks: the count at each of
/// its addresses is read in the round that reads them all, so naming the first and how many asks
/// nothing more of the store.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to the selection of
/// `agent/bo` and `agent/cy`; then the rounds of her send of `x` to that selection again, which is
/// refused `repeat` (§6.7; §8.1, the act's reads before its guards).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   a `Measure` and a `Holders` for each address, `Revision`, `Made` and `Made`, then the `Made`
///   of the second task, the selection's `Digest`, `OpenTurn` and the `Door` of each address's
///   registration: those of the same send where it lands, and no other.
#[test]
fn a_selection_refused_repeat_asks_the_rounds_of_one_that_lands_and_no_other() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo", "cy"]), None, 0, None),
    );

    let rounds = world.rounds(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo", "cy"]), None, 0, None),
    );

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Measure Holders Holders Revision Made Made",
            "Made Digest OpenTurn Door Card Keyed Door Card Keyed"
        ]
    );
}
