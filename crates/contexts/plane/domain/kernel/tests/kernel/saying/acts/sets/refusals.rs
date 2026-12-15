// SPDX-License-Identifier: Apache-2.0
//! The refusals of a line and of what is owed under one (§4.7, §8.1): a line over a single copy,
//! past the copies or below one; a cancel of the set by its sender, by one not attending its seat,
//! and of a copy under a line; an amend of a copy, and a cancel naming the message of copies under
//! a line, which stop.

use munus_kernel::acts::{Canceling, Stated};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::send::Topic;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::Time;
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::saying::{ClosingRule, Ending, Rest, Set};
use munus_kernel::shape::task::{Canceled, Ending as Ended};
use munus_kernel::shape::turn::{Item, Served};

use super::{ended, head, id, lined, review, set, takes, under};
use crate::saying::acts::{AGENTS, bare, refusal, words};
use crate::saying::world::World;
use crate::talk::seat;

/// A joined message that states a line stops as not built: a joined message takes none.
///
/// Scenario: cy sent two copies to `review/space` under `one`; cy says `x` to `review/space` about
/// `task-1`, as the task's sender to its address, which joins it, stating the line `one` over its
/// one copy (§4.3; §4.7, a joined message takes no copies and no line).
///
/// Expected behavior:
/// - it stops as a joined message that states a line.
#[test]
fn a_joined_message_that_states_a_line_stops_as_not_built() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    let mut said = lined(&review(), 1, ClosingRule::One, Rest::Cancel);
    if let Stated::Send(send) = &mut said {
        send.about = Some(Topic::Fact(id("task-1")));
    }

    let joining = world.act("cy", Some(seat("agent", "cy")), said);

    assert_eq!(
        joining,
        Err(NotBuilt(
            "a joined message that states a line, which it takes none of (§4.7)"
        ))
    );
}

/// A line over a single copy is refused first, then a number above the copies or below one, each
/// after the copies against the seat's places, and nothing is recorded.
///
/// Scenario: ana and bo bind `review/space`, a seat of two places; cy sends `x` there under a
/// line, in rows: one copy under `one`, one copy under `k_of_n(0)`, two copies under `k_of_n(3)`,
/// two under `k_of_n(0)`, three under `k_of_n(5)`, and two under `k_of_n(2)` (§4.7; §8.1, which
/// refusal: copies against the places, then the line, over a single copy before its number).
///
/// Expected behavior:
/// - the rows are refused `line_over_one_copy`, `line_over_one_copy`, `line_past_copies`,
///   `line_below_one` and `more_copies_than_places`, each recording no entry;
/// - the last row is admitted.
#[test]
fn a_line_over_one_copy_past_the_copies_or_below_one_is_refused_after_the_places() {
    let rows = [
        (1, ClosingRule::One, Some("line_over_one_copy")),
        (1, ClosingRule::KOfN(0), Some("line_over_one_copy")),
        (2, ClosingRule::KOfN(3), Some("line_past_copies")),
        (2, ClosingRule::KOfN(0), Some("line_below_one")),
        (3, ClosingRule::KOfN(5), Some("more_copies_than_places")),
        (2, ClosingRule::KOfN(2), None),
    ];

    for (copies, line, code) in rows {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let before = world.state.entries.len();
        let came = world.act(
            "cy",
            Some(seat("agent", "cy")),
            lined(&review(), copies, line, Rest::Cancel),
        );
        match code {
            Some(code) => {
                assert_eq!(came, Ok(Err(refusal(code))), "{copies} {line:?}");
                assert_eq!(world.state.entries.len(), before, "{copies} {line:?}");
            }
            None => assert!(matches!(came, Ok(Ok(_))), "{copies} {line:?}"),
        }
    }
}

/// A cancel of the set by its sender ends every copy still open at the close, whatever its `rest`,
/// in one entry of its own and the plane's ends after it; another principal's is refused
/// `not_owed`, and one of a set that has closed `closed`.
///
/// Scenario: cy sent two copies to `review/space` under `one` with `rest: detach`; ana takes
/// `task-1`; bo cancels `set-1`, then cy cancels it, then cy cancels it again (§4.7, a cancel of
/// the root; §1.1, an act that ends a thing by its own word is one entry).
///
/// Expected behavior:
/// - bo's cancel is refused `not_owed`;
/// - cy's records its `cancel` stating `canceled`, naming `set-1` alone, then the plane's `end` of
///   `task-1` and of `task-2`, each `canceled`;
/// - `set-1` is closed `canceled`, both copies ended `canceled` at the close and were served to
///   its tally, and cy's head was served the `ending` of `set-1` alone;
/// - cy's second cancel is refused `closed`.
#[test]
fn a_cancel_of_the_set_ends_every_copy_whatever_its_rest_once_by_its_sender() {
    let mut world = under(ClosingRule::One, Rest::Detach);
    takes(&mut world, "ana", "task-1");
    let cancel = || Stated::Cancel(Canceling::Set(id("set-1")));

    let stranger = world.act("bo", Some(seat("agent", "bo")), cancel());
    let canceled = world.act("cy", Some(seat("agent", "cy")), cancel());
    let again = world.act("cy", Some(seat("agent", "cy")), cancel());

    assert_eq!(stranger, Ok(Err(refusal("not_owed"))));
    assert_eq!(
        words(&canceled),
        [
            (Act::Cancel, vec![bare("canceled")]),
            (Act::Reaction(Reaction::End), vec![bare("canceled")]),
            (Act::Reaction(Reaction::End), vec![bare("canceled")]),
        ]
    );
    let Ok(Ok(verdict)) = &canceled else {
        panic!("no cancel admitted");
    };
    let named: Vec<&str> = verdict
        .act
        .as_ref()
        .unwrap()
        .effects
        .iter()
        .map(|effect| effect.fact.0.as_str())
        .collect();
    assert_eq!(named, ["set-1"]);
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Canceled);
    assert_eq!(closed.tally.served, [id("task-1"), id("task-2")]);
    for copy in ["task-1", "task-2"] {
        assert_eq!(
            ended(&world, &id(copy)),
            Some(Ended::Canceled(Canceled::Close))
        );
    }
    assert_eq!(
        head(&world, &seat("agent", "cy")),
        [Served {
            seat: seat("agent", "cy"),
            word: Item::Ending,
            fact: id("set-1"),
        }]
    );
    assert_eq!(again, Ok(Err(refusal("closed"))));
}

/// A cancel of a set of copies made as a seat its author does not attend, or as no seat, is refused
/// `not_holder`: what the set is decides an answer's refusal, never a cancel's.
///
/// Scenario: cy sent two copies to `review/space` under `one`; di cancels `set-1` as `agent/cy`,
/// which di does not attend, and cy cancels it as no seat (§2; §8.1, step 3).
///
/// Expected behavior:
/// - each is refused `not_holder`, not `answer_a_copy`;
/// - `set-1` stays open.
#[test]
fn a_cancel_of_a_set_of_copies_by_one_not_attending_its_seat_is_refused_not_holder() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    let cancel = || Stated::Cancel(Canceling::Set(id("set-1")));

    let not_attended = world.act("di", Some(seat("agent", "cy")), cancel());
    let no_seat = world.act("cy", None, cancel());

    assert_eq!(not_attended, Ok(Err(refusal("not_holder"))));
    assert_eq!(no_seat, Ok(Err(refusal("not_holder"))));
    assert!(matches!(set(&world, &id("set-1")), Some(Set::Open(_))));
}

/// A cancel of a copy under a line is refused `cancel_the_root` after `not_owed` and before
/// `closed`.
///
/// Scenario: cy sent two copies to `review/space` under `one`; bo cancels `task-1`, then cy does;
/// then ana takes `task-1` and completes it, which closes the set and ends `task-2`, and cy cancels
/// `task-2` (§4.7, only the root is canceled; the reference model's order of the refusals).
///
/// Expected behavior:
/// - bo's cancel is refused `not_owed`;
/// - cy's is refused `cancel_the_root`, open or closed, and `task-1` stays open after the first.
#[test]
fn a_cancel_of_a_copy_under_a_line_is_refused_cancel_the_root() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    let cancel = |task: &str| Stated::Cancel(Canceling::Task(id(task)));

    let stranger = world.act("bo", Some(seat("agent", "bo")), cancel("task-1"));
    let open = world.act("cy", Some(seat("agent", "cy")), cancel("task-1"));
    let still = world.task(&id("task-1")).cloned();
    takes(&mut world, "ana", "task-1");
    super::completes(&mut world, "ana", "task-1")
        .unwrap()
        .unwrap();
    let closed = world.act("cy", Some(seat("agent", "cy")), cancel("task-2"));

    assert_eq!(stranger, Ok(Err(refusal("not_owed"))));
    assert_eq!(open, Ok(Err(refusal("cancel_the_root"))));
    assert!(still.is_some_and(|found| munus_kernel::saying::task::open(&found)));
    assert_eq!(closed, Ok(Err(refusal("cancel_the_root"))));
}

/// An amend of a copy under a line, and a cancel naming the message of copies under a line, stop
/// as not built; a stranger's amend is refused first.
///
/// Scenario: cy sent two copies to `review/space` under `one`; bo amends `task-1`'s deadline, then
/// cy does; then cy cancels naming `message-1`, the copies' root (§4.7; the rulings that a copy's
/// deadline is its set's and that a set's root is canceled by naming the set).
///
/// Expected behavior:
/// - bo's amend is refused `not_owed`;
/// - cy's amend stops as an amend of a copy under a line;
/// - cy's cancel of `message-1` stops as one naming the message of copies under a line.
#[test]
fn an_amend_of_a_copy_and_a_cancel_naming_the_message_under_a_line_stop_as_not_built() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    let amend = || {
        Stated::Amend(Amend {
            task: id("task-1"),
            deadline: Time(2_000),
        })
    };

    let stranger = world.act("bo", Some(seat("agent", "bo")), amend());
    let amended = world.act("cy", Some(seat("agent", "cy")), amend());
    let root = world.act(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Cancel(Canceling::Message(id("message-1"))),
    );

    assert_eq!(stranger, Ok(Err(refusal("not_owed"))));
    assert_eq!(
        amended,
        Err(NotBuilt(
            "an amend of a copy under a line, whose deadline is its set's (§4.7)"
        ))
    );
    assert_eq!(
        root,
        Err(NotBuilt(
            "a cancel naming the message of copies under a line, whose root is their set (§4.7)"
        ))
    );
}
