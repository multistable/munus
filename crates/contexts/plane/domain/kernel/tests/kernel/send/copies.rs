// SPDX-License-Identifier: Apache-2.0
//! A send of several copies at one seat, with no line, decided by admission over a space that
//! answers from its own state (§1.5, §4.7, §6.7, §8.1): what it opens, its shape against the
//! seat's places in §8.1's order, the budget each copy carries, the repeats guard, and what is not
//! built.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::copies;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Amount, Digest, Effect, Fact, Id, Meter};
use munus_kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_kernel::shape::parties::Capacity;
use munus_kernel::shape::rules::{self, Clause, Gate, Layer, Modal, Reads, RolloutState};
use munus_kernel::shape::seats::{Places, Seat};
use munus_kernel::shape::task::{Stamp, Task};
use munus_kernel::shape::turn::{Item, Served};

use crate::saying::acts::{AGENTS, by, refusal, sent, words};
use crate::saying::world::World;
use crate::talk::{kinds, made, name, scope, seat};

/// A send to `to` in `copies` copies, giving each `budget` on `money`, under `turn`; its content is
/// `x` and the budget, so that sends of one budget say the same.
fn copied(to: &Seat, copies: u32, budget: i64, turn: Option<Turned>) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(to.clone()),
        content: Digest(format!("x {budget}")),
        deadline: None,
        expires: None,
        budget: if budget > 0 {
            vec![(Meter(name("money")), Amount(budget))]
        } else {
            Vec::new()
        },
        turn,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies,
        set: None,
        wake: false,
        plan: false,
    })
}

/// The seat that parties hold, of two places.
fn review() -> Seat {
    seat("review", "space")
}

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// A send of copies opens its message and a task for each copy at its one seat, in one entry,
/// each served to the seat's head, and answers the message, their root (§4.7).
///
/// Scenario: in a space where ana and bo bind `review/space`, a seat of two places, cy sends `x`
/// there in two copies, with no line (§4.7).
///
/// Expected behavior:
/// - one entry, `send` stating `review/space`, whose effects are `message-1`, `task-1` and
///   `task-2`, in that order;
/// - it makes the message, and `task-1` and `task-2`, each waiting at `review/space` as a copy of
///   `message-1`, under one deadline;
/// - it serves `task-1` and then `task-2` to the seat's head as a `task`;
/// - its receipt refers to `message-1`, the copies' root, with no outcome.
#[test]
fn a_send_of_copies_opens_a_task_for_each_at_its_seat_in_one_entry() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);

    let came = by(&mut world, "cy", copied(&review(), 2, 0, None));

    let verdict = came.clone().unwrap().unwrap();
    assert_eq!(words(&came), [(Act::Send, vec![Said::Seat(review())])]);
    assert_eq!(
        verdict.act.as_ref().map(|entry| entry.effects.clone()),
        Ok(["message-1", "task-1", "task-2"]
            .map(|fact| Effect::from(id(fact)))
            .to_vec())
    );
    let [
        Fact::Message(message),
        Fact::Task(first),
        Fact::Task(second),
    ] = verdict.facts.as_slice()
    else {
        panic!("{:?}", verdict.facts);
    };
    assert_eq!(message.id, id("message-1"));
    for (copy, own) in [(first, "task-1"), (second, "task-2")] {
        assert!(matches!(copy, Task::Waiting(_)));
        assert_eq!(
            (task::id(copy), task::to(copy), task::message(copy)),
            (&id(own), &review(), &message.id)
        );
    }
    assert_eq!(
        task::deadline(task::envelope(first)),
        task::deadline(task::envelope(second))
    );
    let served = |fact: &str| Served {
        seat: review(),
        word: Item::Task,
        fact: id(fact),
    };
    assert_eq!(verdict.heads, [served("task-1"), served("task-2")]);
    assert_eq!(
        verdict.receipt,
        Some(Receipt {
            refers: Referred::Message(id("message-1")),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
}

/// A send of copies names the id of each copy in its first half, once its address's places are
/// known to allow them.
///
/// Scenario: in a space where ana and bo bind `review/space`, a seat of two places, the rounds of
/// cy's send of `x` there in two copies (§4.7; the kernel's two halves).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role` of its seat, its
///   `Holders` and the `Role` of its address, `Rules`, `Measure`, `Holders`, `Revision`, `Made`
///   and `Made`, then the `Made` of the second copy with `OpenTurn`.
#[test]
fn a_send_of_copies_names_the_ids_of_its_copies_in_its_first_half() {
    let world = World::new(&AGENTS, &AGENTS[..2]);

    let rounds = world.rounds(
        "cy",
        Some(seat("agent", "cy")),
        copied(&review(), 2, 0, None),
    );

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Role Rules Measure Holders Revision Made Made",
            "Made OpenTurn"
        ]
    );
}

/// A send for more copies than its seat has places is refused, after its lookups and before its
/// turn.
///
/// Scenario: in a space where ana and bo bind `review/space`, a seat of two places, and each agent
/// has a seat of one place, cy sends three copies there; three copies to `desk/space`, a role not
/// declared; three copies there in the capacity of `hold-9`, which `agent/cy` does not hold;
/// three copies there naming a turn `u` it has not pulled; two copies to `agent/bo`; and two
/// copies to `review/space` (§4.7; §8.1, which refusal).
///
/// Expected behavior:
/// - three copies at two places are refused `more_copies_than_places`;
/// - at a role not declared they are refused `undeclared`, and in a capacity not held
///   `capacity_ended`, each a lookup before the shape;
/// - under a turn not pulled they are refused `more_copies_than_places`, the shape before the turn;
/// - two copies at a seat of one place are refused `more_copies_than_places`;
/// - two copies at two places are admitted.
#[test]
fn a_send_for_more_copies_than_its_seat_has_places_is_refused_after_its_lookups_and_before_its_turn()
 {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let turn = Some(Turned::Turn(name("u")));

    let past = by(&mut world, "cy", copied(&review(), 3, 0, None));
    let undeclared = by(&mut world, "cy", copied(&seat("desk", "space"), 3, 0, None));
    let mut lent = made(
        "cy",
        Some(seat("agent", "cy")),
        "s9",
        copied(&review(), 3, 0, None),
    );
    lent.capacity = Some(Capacity::Hold(id("hold-9")));
    let unheld = world.decided(&lent);
    let unturned = by(&mut world, "cy", copied(&review(), 3, 0, turn));
    let one_place = by(&mut world, "cy", copied(&seat("agent", "bo"), 2, 0, None));
    let two = by(&mut world, "cy", copied(&review(), 2, 0, None));

    assert_eq!(past, Ok(Err(refusal("more_copies_than_places"))));
    assert_eq!(
        undeclared.map(|came| came.map_err(|refused| refused.code)),
        Ok(Err(name("undeclared")))
    );
    assert_eq!(
        unheld.map(|came| came.map_err(|refused| refused.code)),
        Ok(Err(name("capacity_ended")))
    );
    assert_eq!(unturned, Ok(Err(refusal("more_copies_than_places"))));
    assert_eq!(one_place, Ok(Err(refusal("more_copies_than_places"))));
    assert!(matches!(two, Ok(Ok(_))));
}

/// Copies are more than a seat's places only past the upper end of its places, and one copy never
/// is.
///
/// Scenario: a table of a send's copies against a role's places: one place, two, a range from 0 to
/// 3, `any`, which has no upper end, and none at all (§3.1, §4.7). What varies is the copies and
/// the places.
///
/// Expected behavior:
/// - each row reads as more than the places exactly where its copies are above the upper end, and
///   above one.
#[test]
fn copies_are_more_than_a_seat_s_places_only_past_their_upper_end() {
    let places = |lower, upper| Places { lower, upper };
    let rows = [
        (1, places(1, Some(1)), false),
        (2, places(1, Some(1)), true),
        (2, places(1, Some(2)), false),
        (3, places(1, Some(2)), true),
        (3, places(0, Some(3)), false),
        (4, places(0, Some(3)), true),
        (1_000, places(0, None), false),
        (1, places(0, Some(0)), false),
        (0, places(1, Some(1)), false),
    ];

    for (count, places, more) in rows {
        assert_eq!(
            copies::more_than_places(count, places),
            more,
            "{count} copies at {places:?}"
        );
    }
}

/// A send of no copies, a joined message that states copies, and a gated send of copies stop as
/// not built.
///
/// Scenario: in a space where ana sent bo `x`, ana sends to bo in no copies; ana says `x` to bo
/// about her task in two copies, a joined message (§4.3, §4.7); and under a charter's clause that
/// gates a send on an approval, cy sends two copies to `review/space` (§5).
///
/// Expected behavior:
/// - no copies stop as not built, opening no task;
/// - the joined message stops as not built, as one that states copies it takes none of;
/// - the gated send stops as not built, its pass opening one task each.
#[test]
fn a_send_of_no_copies_a_joined_message_of_copies_and_a_gated_send_of_copies_are_not_built() {
    let mut world = sent(&seat("agent", "bo"));
    let mut joined = copied(&seat("agent", "bo"), 2, 0, None);
    if let Stated::Send(send) = &mut joined {
        send.about = Some(Topic::Fact(id("task-1")));
    }

    let none = by(&mut world, "ana", copied(&seat("agent", "bo"), 0, 0, None));
    let joining = by(&mut world, "ana", joined);
    world.charter = vec![Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: rules::Effect::Gate(Gate::Approval(Vec::new())),
    }];
    let gated = by(&mut world, "cy", copied(&review(), 2, 0, None));

    assert_eq!(
        none,
        Err(NotBuilt("a send of no copies, which opens no task"))
    );
    assert_eq!(
        joining,
        Err(NotBuilt(
            "a joined message that states copies, which it takes none of (§4.7)"
        ))
    );
    assert_eq!(
        gated,
        Err(NotBuilt(
            "a gated send of several copies, whose pass opens a task for each"
        ))
    );
}

/// Every copy is opened under one parent and one stamp, and carries the budget the send gives,
/// whose draw above is their sum.
///
/// Scenario: ana sends bo `x` giving it 10 on `money`; bo takes it, pulls it in its turn `u`, and
/// under that turn sends two copies to `review/space`, a seat of two places that cy binds, giving
/// each 4; then two copies more, giving each 2, past the 2 left (§1.5, §4.7, §10).
///
/// Expected behavior:
/// - `task-2` and `task-3` each have `task-1` as their parent, at depth 2, with `task-1` the
///   nearest budget on `money`, and each carries 4 drawn on `task-1`;
/// - 8 is allotted under `task-1`;
/// - the second send is refused `over_budget`, with 2 left.
#[test]
fn every_copy_is_opened_under_one_parent_and_carries_the_budget_whose_draw_is_their_sum() {
    let mut world = World::new(&["ana", "bo", "cy"], &["cy"]);
    let bo = seat("agent", "bo");
    world.must("ana", Some(seat("agent", "ana")), copied(&bo, 1, 10, None));
    world.must(
        "bo",
        Some(bo.clone()),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    world.pull("bo", &bo, "u", &[&id("task-1")]);
    let money = || Meter(name("money"));
    let under = || Some(Turned::Turn(name("u")));

    world.must("bo", Some(bo.clone()), copied(&review(), 2, 4, under()));
    let past = world.act("bo", Some(bo), copied(&review(), 2, 2, under()));

    for copy in ["task-2", "task-3"] {
        let found = world.task(&id(copy)).cloned().unwrap();
        assert_eq!(task::envelope(&found).source.parent, Some(id("task-1")));
        assert_eq!(
            task::history(&found).stamp,
            Stamp {
                depth: 2,
                nearest: vec![(money(), id("task-1"))],
            }
        );
        let carried = world.state.budgets.get(&(id(copy), money())).unwrap();
        assert_eq!(
            (carried.budget.amount, carried.budget.drawn_on.clone()),
            (Amount(4), Some(id("task-1")))
        );
    }
    let above = world.state.budgets.get(&(id("task-1"), money())).unwrap();
    assert_eq!(above.allotted, Amount(8));
    assert_eq!(
        past,
        Ok(Err(Refusal {
            code: name("over_budget"),
            rule: None,
            values: Values::Left(Amount(2)),
        }))
    );
}

/// A message of several copies counts once for the repeats guard, while any copy is unattended.
///
/// Scenario: in a space where ana and bo bind `review/space`, cy sends `x` there in two copies;
/// sends it again; ana takes the first copy on by a report on its work, and cy sends it again;
/// then cy sends `x` to `agent/bo` (§6.7).
///
/// Expected behavior:
/// - each send again is refused `repeat`, under the guard `repeats`, naming `review/space`, its one
///   address, of a count of 1, while the second copy is unattended;
/// - the same words to another address are admitted.
#[test]
fn a_message_of_several_copies_counts_once_for_the_repeats_guard() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        copied(&review(), 2, 0, None),
    );
    let repeat = Refusal {
        code: name("repeat"),
        rule: Some(name("repeats")),
        values: Values::Unattended {
            address: Box::new(review()),
            count: 1,
        },
    };

    let again = by(&mut world, "cy", copied(&review(), 2, 0, None));
    let work = Stated::Report(Report {
        task: id("task-1"),
        completion: false,
    });
    world.must("ana", Some(seat("agent", "ana")), work);
    let still = by(&mut world, "cy", copied(&review(), 2, 0, None));
    let elsewhere = by(&mut world, "cy", copied(&seat("agent", "bo"), 1, 0, None));

    assert_eq!(again, Ok(Err(repeat.clone())));
    assert_eq!(still, Ok(Err(repeat)));
    assert!(matches!(elsewhere, Ok(Ok(_))));
}
