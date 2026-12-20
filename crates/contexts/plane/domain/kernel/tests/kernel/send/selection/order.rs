// SPDX-License-Identifier: Apache-2.0
//! The order in which a selection meets the checks that its addresses and its shape share (§8.1):
//! a refusal is the first check's, and of a lookup, the first address's that misses; what it is
//! about, a selection of no seats, and one that states copies, among them.

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::Topic;
use munus_kernel::shape::ledger::Id;
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::saying::ClosingRule;
use munus_kernel::shape::seats::Seat;

use super::{ruled, selected};
use crate::saying::acts::{AGENTS, by, refusal, send};
use crate::saying::world::World;
use crate::talk::{line, name, seat};

/// Returns `stated`, a send, stating `copies` copies.
fn in_copies(mut stated: Stated, copies: u32) -> Stated {
    if let Stated::Send(send) = &mut stated {
        send.copies = copies;
    }
    stated
}

/// A selection that names a seat twice and is past the line on its size is refused for its
/// repeated seat.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to a selection of 10,002
/// agents' seats, past the line of 10,000 on a selection's size, whose last seat is its first again
/// (§8.1: "a selection's repeated seats, then its size").
///
/// Expected behavior:
/// - it is refused `selection_repeats`, under no guard.
#[test]
fn a_selection_both_repeated_and_past_its_size_is_refused_for_its_repeated_seat() {
    let mut world = World::new(&AGENTS, &[]);
    let mut many: Vec<Seat> = (0..=10_000)
        .map(|n| seat("agent", &format!("s{n}")))
        .collect();
    many.push(seat("agent", "s0"));

    let came = by(&mut world, "ana", selected(&many, None, 0, None));

    assert_eq!(came, Ok(Err(refusal("selection_repeats"))));
}

/// A selection with two addresses whose roles are not declared is refused at the first of them in
/// the order stated, with the nearest declared roles of that address.
///
/// Scenario: in a space whose owner declared the roles `agent` and `review`, with the agents ana,
/// bo, cy and di, ana sends `x` to the selection of `agent/bo`, `agnt/cy` and `reviw/x`, neither
/// `agnt` nor `reviw` declared, the nearest declared role of the first being `agent` and of the
/// second `review` (§3.1; §8.1: an address that does not exist is a lookup that missed, refused with
/// the nearest valid values).
///
/// Expected behavior:
/// - it is refused `undeclared`, under no guard, with `agent` alone as the nearest declared role.
#[test]
fn a_selection_is_refused_undeclared_with_the_nearest_roles_of_its_first_address_that_misses() {
    let mut world = World::new(&AGENTS, &[]);
    let to = vec![seat("agent", "bo"), seat("agnt", "cy"), seat("reviw", "x")];

    let came = by(&mut world, "ana", selected(&to, None, 0, None));

    assert_eq!(
        came,
        Ok(Err(Refusal {
            code: name("undeclared"),
            rule: None,
            values: Values::Nearest(vec![name("agent")]),
        }))
    );
}

/// A selection about a fact is refused once its addresses are looked up and before its repeated
/// seats and its copies are, whatever the fact it names.
///
/// Scenario: in a space of the agents ana, bo, cy and di, where ana sent `x` to bo as `task-1`, ana
/// sends `x` about `task-1` to the selection of `agent/bo` and `agent/cy`; about `t99`, which names
/// no fact, to the same selection; about `task-1` to the selection of `agent/bo` and `agnt/cy`,
/// whose role `agnt` is not declared; about `task-1` to the selection of `agent/bo` twice; and
/// about `task-1` to the selection of `agent/bo` and `agent/cy` in two copies (§4.7: one that
/// states what it is about is refused, an id that names nothing included; §8.1: the lookups, then
/// a selection's shape, what it is about before its repeated seats and its copies).
///
/// Expected behavior:
/// - about `task-1`, and about `t99`, it is refused `about_on_a_selection`, under no guard;
/// - with an address whose role is not declared, the lookup comes first: `undeclared`, with
///   `agent` as the nearest declared role;
/// - naming `agent/bo` twice, it is refused `about_on_a_selection`, before its repeated seat;
/// - in two copies, it is refused `about_on_a_selection`, not `copies_on_a_selection`.
#[test]
fn a_selection_about_a_fact_is_refused_after_its_lookups_and_before_its_repeated_seats() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    let about = |to: &[Seat], fact: &str| {
        let mut stated = selected(to, None, 0, None);
        if let Stated::Send(send) = &mut stated {
            send.about = Some(Topic::Fact(Id(fact.to_owned())));
        }
        stated
    };
    let both = [seat("agent", "bo"), seat("agent", "cy")];

    let on_a_task = by(&mut world, "ana", about(&both, "task-1"));
    let on_nothing = by(&mut world, "ana", about(&both, "t99"));
    let missed = by(
        &mut world,
        "ana",
        about(&[seat("agent", "bo"), seat("agnt", "cy")], "task-1"),
    );
    let twice = by(
        &mut world,
        "ana",
        about(&[seat("agent", "bo"), seat("agent", "bo")], "task-1"),
    );
    let copied = by(&mut world, "ana", in_copies(about(&both, "task-1"), 2));

    assert_eq!(on_a_task, Ok(Err(refusal("about_on_a_selection"))));
    assert_eq!(on_nothing, Ok(Err(refusal("about_on_a_selection"))));
    assert_eq!(
        missed,
        Ok(Err(Refusal {
            code: name("undeclared"),
            rule: None,
            values: Values::Nearest(vec![name("agent")]),
        }))
    );
    assert_eq!(twice, Ok(Err(refusal("about_on_a_selection"))));
    assert_eq!(copied, Ok(Err(refusal("about_on_a_selection"))));
}

/// A selection of no seats is refused once the seat it is made as is attended and what it is
/// about is decided, and before its copies and its line.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to a selection of no
/// seats; then, as `agent/bo`, which ana does not attend, to a selection of no seats; then to a
/// selection of no seats about `task-9`; then to a selection of no seats in two copies, and in
/// none; then to a selection of no seats under the line `k_of_n(2)`, which asks for more tasks
/// than it opens (§4.7: a selection of no seats is refused; §8.1: the seat acted as, then a
/// selection's shape, what it is about first, then whether it names any seat, then its copies,
/// then its line).
///
/// Expected behavior:
/// - with nothing else wrong, it is refused `empty_selection`, under no guard;
/// - made as a seat its author does not attend, it is refused `not_holder` first;
/// - about a fact, it is refused `about_on_a_selection` first;
/// - in two copies, and in none, it is refused `empty_selection`, not `copies_on_a_selection`;
/// - under a line past its tasks, it is refused `empty_selection`, not `line_past_copies`.
#[test]
fn a_selection_of_no_seats_is_refused_after_its_seat_and_fact_and_before_its_copies_and_line() {
    let mut world = World::new(&AGENTS, &[]);
    let mut about = selected(&[], None, 0, None);
    if let Stated::Send(send) = &mut about {
        send.about = Some(Topic::Fact(Id("task-9".to_owned())));
    }

    let none = by(&mut world, "ana", selected(&[], None, 0, None));
    let unattended = world.act(
        "ana",
        Some(seat("agent", "bo")),
        selected(&[], None, 0, None),
    );
    let about = by(&mut world, "ana", about);
    let two = by(
        &mut world,
        "ana",
        in_copies(selected(&[], None, 0, None), 2),
    );
    let no_copies = by(
        &mut world,
        "ana",
        in_copies(selected(&[], None, 0, None), 0),
    );
    let lined = by(
        &mut world,
        "ana",
        selected(&[], Some(ClosingRule::KOfN(2)), 0, None),
    );

    assert_eq!(none, Ok(Err(refusal("empty_selection"))));
    assert_eq!(unattended, Ok(Err(refusal("not_holder"))));
    assert_eq!(about, Ok(Err(refusal("about_on_a_selection"))));
    assert_eq!(two, Ok(Err(refusal("empty_selection"))));
    assert_eq!(no_copies, Ok(Err(refusal("empty_selection"))));
    assert_eq!(lined, Ok(Err(refusal("empty_selection"))));
}

/// A selection that states copies is refused once its repeated seats and its size are decided, and
/// before its line; what it is about, and whether it names any seat, come before it too, as the
/// two tests above hold.
///
/// Scenario: in a space of the agents ana, bo, cy and di, under the grammar's line on a selection's
/// size, ana sends `x` to the selection of `agent/bo` and `agent/cy` in two copies; in no copies;
/// to the selection of `agent/bo` twice in two copies; to a selection of 10,001 agents' seats, past
/// the line of 10,000 on its size, in two copies; and to the selection of `agent/bo` and `agent/cy`
/// in two copies under the line `k_of_n(5)`, which asks for more tasks than its two seats open
/// (§4.7: copies other than one are for a send to a single seat; §8.1: a selection's repeated
/// seats, then its size, then its copies, then its line).
///
/// Expected behavior:
/// - in two copies, and in none, it is refused `copies_on_a_selection`, under no guard;
/// - naming a seat twice, it is refused `selection_repeats` first, under no guard;
/// - past its size, it is refused `selection_cap` first, under the guard `selections`;
/// - under a line past its tasks, it is refused `copies_on_a_selection`, not `line_past_copies`.
#[test]
fn a_selection_that_states_copies_is_refused_after_its_size_and_before_its_line() {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = vec![line("selections")];
    let copied = |to: &[Seat], line: Option<ClosingRule>, copies: u32| {
        in_copies(selected(to, line, 0, None), copies)
    };
    let both = [seat("agent", "bo"), seat("agent", "cy")];
    let many: Vec<Seat> = (0..=10_000)
        .map(|n| seat("agent", &format!("s{n}")))
        .collect();

    let two = by(&mut world, "ana", copied(&both, None, 2));
    let none = by(&mut world, "ana", copied(&both, None, 0));
    let twice = by(
        &mut world,
        "ana",
        copied(&[seat("agent", "bo"), seat("agent", "bo")], None, 2),
    );
    let past = by(&mut world, "ana", copied(&many, None, 2));
    let lined = by(
        &mut world,
        "ana",
        copied(&both, Some(ClosingRule::KOfN(5)), 2),
    );

    assert_eq!(two, Ok(Err(refusal("copies_on_a_selection"))));
    assert_eq!(none, Ok(Err(refusal("copies_on_a_selection"))));
    assert_eq!(twice, Ok(Err(refusal("selection_repeats"))));
    assert_eq!(past, Ok(Err(ruled("selection_cap", "selections"))));
    assert_eq!(lined, Ok(Err(refusal("copies_on_a_selection"))));
}
