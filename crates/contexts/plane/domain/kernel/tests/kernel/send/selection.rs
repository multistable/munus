// SPDX-License-Identifier: Apache-2.0
//! A send to a selection, decided by admission over a space that answers from its own state
//! (§1.5, §4.7, §6.7, §8.1): what it opens, its rounds, its checks in §8.1's order, each address
//! on its own for the repeats guard, its budget given to each address, and what is not built; its
//! line, held to its size and counting each address apart, in `lined`; the order of the checks its
//! addresses and its shape share, in `order`.

mod lined;
mod named;
mod order;

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::rules::guards;
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::saying::task;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::{Label, Said};
use munus_kernel::shape::ledger::{Amount, Digest, Effect, Fact, Id, Meter};
use munus_kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_kernel::shape::parties::{Capacity, Party, Selection};
use munus_kernel::shape::rules::{self, Clause, Gate, Layer, Modal, Reads, RolloutState};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::turn::{Item, Served};

use crate::saying::acts::{AGENTS, by, refusal};
use crate::saying::world::{World, digest};
use crate::talk::{kinds, line, made, name, scope, seat};

/// A send of `x` to the selection of `seats`, under `line` where it states one, giving each task
/// `budget` on `money` where it is above 0, under `turn`.
pub(crate) fn selected(
    seats: &[Seat],
    line: Option<ClosingRule>,
    budget: i64,
    turn: Option<Turned>,
) -> Stated {
    Stated::Send(Send {
        to: Addressed::Selection(seats.to_vec()),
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
        copies: 1,
        set: line.map(|line| Closing {
            line,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        wake: false,
        plan: false,
    })
}

/// The agents' seats of `points`, in order.
pub(crate) fn seats(points: &[&str]) -> Vec<Seat> {
    points.iter().map(|point| seat("agent", point)).collect()
}

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The refusal of `code` under the guard `rule`, with no values.
pub(crate) fn ruled(code: &str, rule: &str) -> Refusal {
    Refusal {
        code: name(code),
        rule: Some(name(rule)),
        values: Values::None,
    }
}

/// The refusal `selection_cap` under the guard `selections`, carrying the line in force, `most`.
pub(crate) fn capped(most: u32) -> Refusal {
    Refusal {
        values: Values::Most(most),
        ..ruled("selection_cap", "selections")
    }
}

/// The refusal `repeat` under the guard `repeats`, naming `address`, the first of `count`
/// addresses that hold an unattended copy of the message.
pub(crate) fn repeated(address: Seat, count: u32) -> Refusal {
    Refusal {
        values: Values::Unattended {
            address: Box::new(address),
            count,
        },
        ..ruled("repeat", "repeats")
    }
}

/// The refusal `undeclared` of a send, naming `address`, whose role is not declared, and the
/// declared roles nearest it, `nearest`.
pub(crate) fn missed_at(address: Seat, nearest: &[&str]) -> Refusal {
    Refusal {
        code: name("undeclared"),
        rule: None,
        values: Values::Missed {
            address: Box::new(address),
            nearest: nearest.iter().map(|near| name(near)).collect(),
        },
    }
}

/// The refusal `selection_repeats`, naming `address`, the first named twice.
pub(crate) fn twice(address: Seat) -> Refusal {
    Refusal {
        values: Values::Address(Box::new(address)),
        ..refusal("selection_repeats")
    }
}

/// A send to a selection opens, in one entry, its one message to the selection and a task at each
/// of its seats, in the order stated, and its receipt names the message, their root, with no
/// outcome.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to the selection of
/// `agent/cy`, `agent/bo` and `agent/di`, in that order, with no line (§4.7; §13, the reads of a
/// message and of a receipt).
///
/// Expected behavior:
/// - one entry, `send`, stating the list of the three seats in their order and the pair
///   `selection` with the selection's digest, whose effects are `message-1`, `task-1`, `task-2` and
///   `task-3`;
/// - the message is to the selection, the three seats in their order with its digest, and its
///   envelope names the selection as owing;
/// - `task-1` is at `agent/cy`, `task-2` at `agent/bo` and `task-3` at `agent/di`, each a task of
///   `message-1` whose envelope names its own address as owing;
/// - each is served to its own address's head as a `task`;
/// - its receipt refers to `message-1`, the copies' root, with no outcome.
#[test]
fn a_send_to_a_selection_opens_a_task_at_each_seat_and_one_message_to_the_selection() {
    let mut world = World::new(&AGENTS, &[]);
    let to = seats(&["cy", "bo", "di"]);

    let sent = world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&to, None, 0, None),
    );

    let entry = sent.act.as_ref().unwrap();
    assert_eq!(
        (entry.act, &entry.declared.said, &entry.declared.fields),
        (
            Act::Send,
            &vec![Said::Seats(to.clone())],
            &vec![(name("selection"), Said::Digest(digest(&to)))]
        )
    );
    assert_eq!(
        entry.effects,
        [
            Effect::from(id("message-1")),
            Effect::from(id("task-1")),
            Effect::from(id("task-2")),
            Effect::from(id("task-3")),
        ]
    );
    let frozen = Party::Selection(Selection {
        seats: to.clone(),
        digest: digest(&to),
    });
    let Some(Fact::Message(message)) = world.state.facts.get(&id("message-1")) else {
        panic!("no message");
    };
    assert_eq!(message.to, frozen);
    assert!(message.envelope.parties.contains(&(Label::Debtor, frozen)));
    for (copy, at) in [("task-1", &to[0]), ("task-2", &to[1]), ("task-3", &to[2])] {
        let found = world.task(&id(copy)).unwrap();
        assert_eq!(
            (task::to(found), task::message(found)),
            (at, &id("message-1"))
        );
        let owing = (Label::Debtor, Party::Seat(at.clone()));
        assert!(task::envelope(found).parties.contains(&owing));
    }
    for (at, copy) in [(&to[0], "task-1"), (&to[1], "task-2"), (&to[2], "task-3")] {
        assert_eq!(
            world.state.heads.get(at).cloned().unwrap_or_default(),
            [Served {
                seat: at.clone(),
                word: Item::Task,
                fact: id(copy),
            }]
        );
    }
    assert_eq!(
        sent.receipt,
        Some(Receipt {
            refers: Referred::Message(id("message-1")),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
}

/// A send to a selection names each address's reads, and its digest, in its first half.
///
/// Scenario: in a space of the agents ana, bo, cy and di, the rounds of ana's send of `x` to the
/// selection of `agent/bo` and `agent/cy` (§4.7; the kernel's two halves).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   a `Measure` and a `Holders` for each address, `Revision`, `Made` and `Made`, then the `Made`
///   of the second task, the selection's `Digest`, `OpenTurn` and the `Door` of each address's
///   registration.
#[test]
fn a_send_to_a_selection_names_each_address_s_reads_and_its_digest_in_its_first_half() {
    let world = World::new(&AGENTS, &[]);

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

/// A selection that its shape refuses before any address's own check names no address's own reads.
///
/// Scenario: in a space of the agents ana, bo, cy and di, the rounds of ana's send of `x` to the
/// selection of `agent/bo` twice, refused for its repeated seat before the repeats guard or a wake
/// is read at any address (§4.7; §8.1, the act's shape before the guards).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   `Revision`, `Made` and `Made`, after which it is decided: no `Measure`, `Holders`, `Door` or
///   `Digest` is named.
#[test]
fn a_selection_its_shape_refuses_names_no_address_s_own_reads() {
    let world = World::new(&AGENTS, &[]);

    let rounds = world.rounds(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo", "bo"]), None, 0, None),
    );

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Revision Made Made"
        ]
    );
}

/// A selection of more seats than the grammar's line on its size names no address's own reads,
/// while the rules are not known nor after: its rounds read no seat of it.
///
/// Scenario: in a space of the agents ana, bo, cy and di, under the grammar's line on a
/// selection's size, the rounds of ana's send of `x` to a selection of 10,001 agents' seats,
/// refused for its size (§4.7, §6.7; `guards::READ_AHEAD`).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   `Revision`, `Made` and `Made`, after which it is decided: no `Measure`, `Holders`, `Door` or
///   `Digest` is named.
#[test]
fn a_selection_past_the_grammar_s_line_names_no_address_s_own_reads() {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = vec![line("selections")];
    let many: Vec<Seat> = (0..=10_000)
        .map(|n| seat("agent", &format!("s{n}")))
        .collect();

    let rounds = world.rounds(
        "ana",
        Some(seat("agent", "ana")),
        selected(&many, None, 0, None),
    );

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Revision Made Made"
        ]
    );
}

/// A selection of one seat opens one task, and what it opened records no outcome.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to the selection of
/// `agent/bo` alone, with no line (§4.7; §13, a receipt records no outcome for what a selection
/// opened).
///
/// Expected behavior:
/// - its entry states the list of the one seat, and names `message-1` and `task-1`;
/// - its receipt refers to `task-1`, with no outcome.
#[test]
fn a_selection_of_one_seat_opens_one_task_and_its_receipt_records_no_outcome() {
    let mut world = World::new(&AGENTS, &[]);
    let to = seats(&["bo"]);

    let sent = world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&to, None, 0, None),
    );

    let entry = sent.act.as_ref().unwrap();
    assert_eq!(entry.declared.said, [Said::Seats(to)]);
    assert_eq!(
        entry.effects,
        [Effect::from(id("message-1")), Effect::from(id("task-1"))]
    );
    assert_eq!(
        sent.receipt,
        Some(Receipt {
            refers: Referred::One(id("task-1")),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
}

/// A selection is refused at the first address whose role is not declared, before a seat it names
/// twice, and nothing opens at any of its seats.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to the selection of
/// `agent/bo`, `agnt/cy` and `agnt/cy`, the role `agnt` not declared (§4.7; §8.1, the lookups
/// before the act's shape).
///
/// Expected behavior:
/// - it is refused `undeclared`, naming `agnt/cy`, with the nearest declared role, `agent`;
/// - no task is opened, and nothing is served to `agent/bo`.
#[test]
fn a_selection_is_refused_at_the_first_address_whose_role_is_not_declared_before_its_repeated_seats()
 {
    let mut world = World::new(&AGENTS, &[]);
    let to = vec![seat("agent", "bo"), seat("agnt", "cy"), seat("agnt", "cy")];

    let came = by(&mut world, "ana", selected(&to, None, 0, None));

    assert_eq!(came, Ok(Err(missed_at(seat("agnt", "cy"), &["agent"]))));
    assert_eq!(
        world.tasks(),
        Vec::<&munus_kernel::shape::task::Task>::new()
    );
    assert!(!world.state.heads.contains_key(&seat("agent", "bo")));
}

/// A selection's repeated seats come before its size, and its size before its line; the line on its
/// size holds ten thousand seats and refuses one more.
///
/// Scenario: in a space of the agents ana, bo, cy and di, under the grammar's line on a selection's
/// size, ana sends `x` under the line `k_of_n(0)` to the selection of `agent/bo` twice; and to a
/// selection of 10,001 agents' seats under the same line; apart, the line on a selection's size
/// read at 10,000 and at 10,001 seats (§4.7; §6.7; §8.1, "a selection's repeated seats, then its
/// size; ... then its line").
///
/// Expected behavior:
/// - the seat named twice is refused `selection_repeats`, under no guard, naming `agent/bo`;
/// - the 10,001 seats are refused `selection_cap`, under the guard `selections`, carrying its
///   line, 10,000;
/// - 10,000 seats are within the line, and 10,001 past it.
#[test]
fn a_selection_s_repeated_seats_come_before_its_size_and_its_size_before_its_line() {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = vec![line("selections")];
    let below = Some(ClosingRule::KOfN(0));
    let many: Vec<Seat> = (0..=10_000)
        .map(|n| seat("agent", &format!("s{n}")))
        .collect();

    let twice = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "bo"]), below, 0, None),
    );
    let past = by(&mut world, "ana", selected(&many, below, 0, None));

    assert_eq!(twice, Ok(Err(self::twice(seat("agent", "bo")))));
    assert_eq!(past, Ok(Err(capped(10_000))));
    assert_eq!(
        (
            guards::past_selections(10_000, 10_000),
            guards::past_selections(10_001, 10_000)
        ),
        (false, true)
    );
}

/// The line on a selection's size is the count of the rules' clause on `selections`: none with no
/// such clause, and a selection is past it only by more seats than it counts.
///
/// Scenario: the line on a selection's size read from the grammar's clause, from a clause of the
/// charter at 1 beside it, and from no clause; and seats against lines at their edges: 10,000 and
/// 10,001 seats against 10,000, and the most seats a `usize` holds against the most a line counts
/// (§4.7, §6.7).
///
/// Expected behavior:
/// - the grammar's clause gives 10,000, the charter's beside it 1, and no clause none;
/// - 10,000 seats are within a line of 10,000, 10,001 past it, and the most seats past the most a
///   line counts.
#[test]
fn the_line_on_a_selection_s_size_is_the_count_of_the_rules_clause_on_selections() {
    let charter = Clause {
        layer: Layer::Charter,
        ..crate::talk::lined("selections", rules::Bound::Count(1))
    };

    assert_eq!(
        (
            guards::selections(&[line("selections")]),
            guards::selections(&[line("selections"), charter]),
            guards::selections(&[line("hops")])
        ),
        (Ok(Some(10_000)), Ok(Some(1)), Ok(None))
    );
    assert_eq!(
        (
            guards::past_selections(10_000, 10_000),
            guards::past_selections(10_001, 10_000),
            guards::past_selections(usize::MAX, u32::MAX)
        ),
        (false, true, true)
    );
}

/// A selection meets the repeats guard at each of its addresses, and one address past it refuses
/// the send whole.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana sends `x` to `agent/cy`, still
/// unattended there; then sends `x` to the selection of `agent/bo` and `agent/cy`; then to the
/// selection of `agent/bo` and `agent/di` (§6.7: repeats counts from one seat to one address).
///
/// Expected behavior:
/// - the selection that names `agent/cy` is refused `repeat`, under the guard `repeats`, naming
///   `agent/cy`, the one of its addresses that holds the first, and opens nothing at `agent/bo`;
/// - the selection of `agent/bo` and `agent/di` is admitted.
#[test]
fn a_selection_is_refused_whole_where_one_address_repeats_a_message_still_unattended_there() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["cy"]), None, 0, None),
    );

    let again = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "cy"]), None, 0, None),
    );
    let at_bo = world.tasks().len();
    let elsewhere = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "di"]), None, 0, None),
    );

    assert_eq!(again, Ok(Err(repeated(seat("agent", "cy"), 1))));
    assert_eq!(at_bo, 1);
    assert!(matches!(elsewhere, Ok(Ok(_))));
}

/// Each address of a selection is given the budget the send states, and the send draws their sum.
///
/// Scenario: ana sends bo `x` giving it 10 on `money`; bo takes it, pulls it in its turn `u`, and
/// under that turn sends to the selection of `agent/ana` and `agent/cy`, giving each 4; then to the
/// selection of `agent/ana`, `agent/cy` and `agent/di`, giving each 1, past the 2 left (§1.5's
/// table: "a selection of 2, 5 each"; §4.7).
///
/// Expected behavior:
/// - `task-2` and `task-3` each carry 4 on `money`, drawn on `task-1`;
/// - 8 is allotted under `task-1`;
/// - the second send is refused `over_budget`, with 2 left.
#[test]
fn each_address_of_a_selection_is_given_the_budget_and_the_send_draws_their_sum() {
    let mut world = World::new(&AGENTS, &[]);
    let bo = seat("agent", "bo");
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["bo"]), None, 10, None),
    );
    world.must(
        "bo",
        Some(bo.clone()),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    world.pull("bo", &bo, "u", &[&id("task-1")]);
    let money = || Meter(name("money"));
    let under = || Some(Turned::Turn(name("u")));

    world.must(
        "bo",
        Some(bo.clone()),
        selected(&seats(&["ana", "cy"]), None, 4, under()),
    );
    let past = world.act(
        "bo",
        Some(bo),
        selected(&seats(&["ana", "cy", "di"]), None, 1, under()),
    );

    for copy in ["task-2", "task-3"] {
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

/// A selection in a capacity it names, one that a rule gates, and one with a wake owed at an
/// address stop as not built.
///
/// Scenario: in a space of the agents ana, bo, cy and di, where ana sent `x` to di, ana sends `x`
/// to the selection of `agent/bo` and `agent/cy` in the capacity of `hold-9`; under a charter's
/// clause that gates a send on an approval, to the same selection; and, that clause gone and cy's
/// registration given a card that says arrivals wake it, to the selection of `agent/bo` and
/// `agent/cy` (§4.7, §5, §8.4, rule 7; none of these is built for a selection).
///
/// Expected behavior:
/// - each stops as not built, in words that name what is not built: a capacity, a gate, and a
///   wake at the second address.
#[test]
fn a_selection_s_capacity_a_gate_or_a_wake_is_not_built() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        selected(&seats(&["di"]), None, 0, None),
    );
    let both = seats(&["bo", "cy"]);
    let with = |change: fn(&mut Send)| {
        let mut stated = selected(&both, None, 0, None);
        if let Stated::Send(send) = &mut stated {
            change(send);
        }
        stated
    };
    let mut capacity = made("ana", Some(seat("agent", "ana")), "act-9", with(|_| {}));
    capacity.capacity = Some(Capacity::Hold(id("hold-9")));

    let lent = world.decided(&capacity);
    world.charter = vec![Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: rules::Effect::Gate(Gate::Approval(Vec::new())),
    }];
    let gated = by(&mut world, "ana", with(|_| {}));
    world.charter = Vec::new();
    world.state.cards.insert(
        id("hold-3"),
        munus_kernel::shape::seats::Card {
            repeat_safe: false,
            shared_state: false,
            wait: None,
            waking: munus_kernel::shape::seats::Waking::OnArrival,
        },
    );
    let woken = by(&mut world, "ana", with(|_| {}));

    let stopped = |what: &'static str| Err(NotBuilt(what));
    assert_eq!(
        lent,
        stopped("a send to a selection in a capacity it names (§4.7)")
    );
    assert_eq!(
        gated,
        stopped("a gated send to a selection, whose pass opens a task at each seat")
    );
    assert_eq!(
        woken,
        stopped("a wake owed at an address of a selection (§4.7; §8.4, rule 7)")
    );
}
