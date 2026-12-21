// SPDX-License-Identifier: Apache-2.0
//! The guard on hops (§6.7, §8.1, §10): a send or an ask whose task, one deeper than its parent's,
//! is past the line is refused `hops`, after its parent's hold and before every other guard; a task
//! with no parent is never past it, and a joined message reads no parent. The line read from the
//! rules, and the share's exact form, in `line`; hops against a gate's clause and a budget's draw,
//! in `order`.

mod line;
mod order;

use munus_kernel::acts::{Asking, Releasing, Stated, Taking};
use munus_kernel::saying::ask::{Ask, Member};
use munus_kernel::saying::parent::Said;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task;
use munus_kernel::shape::ask::Question;
use munus_kernel::shape::ledger::{Amount, Digest, Id, Meter};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::rules::{Bound, Clause, Effect, Gate, Layer, Modal, Reads, RolloutState};
use munus_kernel::shape::saying::{ClosingRule, SetDefault};

use crate::saying::acts::{AGENTS, by, refusal, send};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::{line, lined, name, scope, seat};

/// The agent that holds `task-<k>` of a chain: bo the first, then cy, di and ana in turn.
fn holder(k: usize) -> &'static str {
    AGENTS[k % AGENTS.len()]
}

/// The task `task-<k>`.
pub(crate) fn task(k: usize) -> Id {
    Id(format!("task-{k}"))
}

/// A send of `content` to the agent `to`, under the turn `u<k>`.
pub(crate) fn under(k: usize, to: &str, content: &str) -> Send {
    Send {
        turn: Some(Said::Turn(name(&format!("u{k}")))),
        content: Digest(content.to_owned()),
        ..send(&seat("agent", to), Vec::new())
    }
}

/// A space of the agents under `lines` with a chain of `depth` tasks: ana sends `k1` to bo under
/// no turn, opening `task-1`; the holder of each task takes it, pulls it in its turn `u<k>`, and,
/// but the last, sends `k<k+1>` to the next agent under that turn, opening the next task.
pub(crate) fn chain(depth: usize, lines: Vec<Clause>) -> World {
    budgeted_chain(depth, lines, Vec::new())
}

/// The chain of [`chain`], whose first send, and so `task-1`, carries `budget`.
pub(crate) fn budgeted_chain(
    depth: usize,
    lines: Vec<Clause>,
    budget: Vec<(Meter, Amount)>,
) -> World {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = lines;
    let first = Send {
        content: Digest("k1".to_owned()),
        ..send(&seat("agent", holder(1)), budget)
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(first));
    for k in 1..=depth {
        let who = holder(k);
        world.must(
            who,
            Some(seat("agent", who)),
            Stated::Take(Taking::Task(task(k))),
        );
        world.pull(who, &seat("agent", who), &format!("u{k}"), &[&task(k)]);
        if k < depth {
            let next = under(k, holder(k + 1), &format!("k{}", k + 1));
            world.must(who, Some(seat("agent", who)), Stated::Send(next));
        }
    }
    world
}

/// The refusal `hops`, under the guard `hops`, with no values.
pub(crate) fn hops() -> Refusal {
    Refusal {
        code: name("hops"),
        rule: Some(name("hops")),
        values: Values::None,
    }
}

/// The depth of the task `id`'s stamp.
pub(crate) fn depth(world: &World, id: &Id) -> Option<u32> {
    world.task(id).map(|found| task::history(found).stamp.depth)
}

/// Every default line of a send, with the unattended cap at 3 and first among them: a count that
/// another guard's clause holds, which would refuse a task of depth 4 if hops read it.
fn every_default_line() -> Vec<Clause> {
    let mut lines = vec![lined("unattended", Bound::Count(3))];
    lines.extend(
        [
            "hops",
            "rate",
            "burst",
            "limit for a pair",
            "gated",
            "share",
        ]
        .into_iter()
        .map(line),
    );
    lines
}

/// §6.7's row of the guard on hops, with every default line in force: a task of depth 5 is refused,
/// and one of depth 4 is not.
///
/// Scenario: a chain of four tasks whose first was sent under no turn, each opened under the turn
/// that fetched the one before (§6.7, §10). With every default line of a send in force, the
/// unattended cap set to 3 and before the line on hops, ana sends under `u4`, which fetched
/// `task-4`, and di under `u3`, which fetched `task-3`.
///
/// Expected behavior:
/// - ana's send under the fourth is refused `hops`, rule `hops`, with no values;
/// - di's under the third passes the line, the guards on messages and the caps, and is admitted,
///   `task-5` waiting and stamped depth 4.
#[test]
fn a_send_under_the_fourth_task_is_refused_hops_and_one_under_the_third_is_not() {
    let mut world = chain(4, vec![line("hops")]);
    world.lines = every_default_line();

    let past = by(&mut world, "ana", Stated::Send(under(4, "bo", "past")));
    let at = by(&mut world, "di", Stated::Send(under(3, "bo", "at")));

    assert_eq!(past, Ok(Err(hops())));
    assert!(matches!(at, Ok(Ok(_))), "{at:?}");
    assert_eq!(
        world.task(&task(5)).map(task::position),
        Some(task::Position::Waiting)
    );
    assert_eq!(depth(&world, &task(5)), Some(4));
}

/// A line of 1 refuses a send under a turn that fetched a task of depth 1.
///
/// Scenario: the line on hops at 1; ana sends `k1` to bo under no turn, opening `task-1`, which bo
/// takes and pulls in `u1`; bo sends to cy under `u1` (§6.7).
///
/// Expected behavior:
/// - bo's send is refused `hops`.
#[test]
fn a_line_of_one_refuses_a_send_under_a_task_of_depth_one() {
    let mut world = chain(1, vec![lined("hops", Bound::Count(1))]);

    let refused = by(&mut world, "bo", Stated::Send(under(1, "cy", "y")));

    assert_eq!(refused, Ok(Err(hops())));
}

/// A send under no turn is never past the line, at a line of 0, whether it says `turn: none` with a
/// turn open or says no turn with none open.
///
/// Scenario: the line on hops at 0; ana sends `k1` to bo under no turn, opening `task-1`, which bo
/// takes and pulls in `u1`. bo, its turn open, sends to cy saying `turn: none`; cy, with no turn
/// open, sends to di saying nothing of a turn (§6.7, §10: a task with no parent).
///
/// Expected behavior:
/// - ana's first send was admitted, at depth 1;
/// - bo's and cy's sends are admitted, each task stamped depth 1.
#[test]
fn a_send_under_no_turn_is_never_past_the_line_even_at_zero() {
    let mut world = chain(1, vec![lined("hops", Bound::Count(0))]);
    let said_none = Send {
        turn: Some(Said::None),
        ..send(&seat("agent", "cy"), Vec::new())
    };

    let with_a_turn_open = by(&mut world, "bo", Stated::Send(said_none));
    let with_none_open = by(
        &mut world,
        "cy",
        Stated::Send(send(&seat("agent", "di"), Vec::new())),
    );

    assert_eq!(depth(&world, &task(1)), Some(1));
    assert!(
        matches!(with_a_turn_open, Ok(Ok(_))),
        "{with_a_turn_open:?}"
    );
    assert!(matches!(with_none_open, Ok(Ok(_))), "{with_none_open:?}");
    assert_eq!(depth(&world, &task(2)), Some(1));
    assert_eq!(depth(&world, &task(3)), Some(1));
}

/// The parent's hold is checked before hops: a send under the fourth that states a budget, under a
/// turn whose task its author no longer holds, is refused `not_custodian`.
///
/// Scenario: a chain of four tasks under the line on hops at 4; ana releases `task-4`, which its
/// turn `u4` still fetched, then sends to bo under `u4` with 1 on `money`, and again with no budget
/// (§4.4, §8.1).
///
/// Expected behavior:
/// - the send with a budget is refused `not_custodian`, not `hops`;
/// - the send with none is refused `hops`: its parent is still `task-4`.
#[test]
fn the_parent_s_hold_is_checked_before_hops() {
    let mut world = chain(4, vec![line("hops")]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Release(Releasing::Task(task(4))),
    );
    let budgeted = Send {
        budget: vec![(Meter(name("money")), Amount(1))],
        ..under(4, "bo", "budgeted")
    };

    let held = by(&mut world, "ana", Stated::Send(budgeted));
    let unbudgeted = by(&mut world, "ana", Stated::Send(under(4, "bo", "plain")));

    assert_eq!(held, Ok(Err(refusal("not_custodian"))));
    assert_eq!(unbudgeted, Ok(Err(hops())));
}

/// Hops is checked before repeats: the same message again under the fourth, while the first is
/// unattended, is refused `hops`, where with no line on hops it repeats.
///
/// Scenario: a chain of four tasks under the line on hops at 4; ana sends `y` to cy saying `turn:
/// none`, which opens `task-5`, unattended; then ana sends `y` to cy under `u4` (§6.7, §8.1). Apart,
/// the same with no line on hops.
///
/// Expected behavior:
/// - the second `y` is refused `hops`;
/// - with no line on hops it is refused `repeat`, under `repeats`, naming `agent/cy`, of a count
///   of 1.
#[test]
fn hops_is_checked_before_repeats() {
    let again = |lines: Vec<Clause>| {
        let mut world = chain(4, lines);
        let first = Send {
            turn: Some(Said::None),
            ..under(4, "cy", "y")
        };
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(first));
        by(&mut world, "ana", Stated::Send(under(4, "cy", "y")))
    };

    let lined_hops = again(vec![line("hops")]);
    let unlined = again(Vec::new());

    assert_eq!(lined_hops, Ok(Err(hops())));
    assert_eq!(
        unlined,
        Ok(Err(Refusal {
            code: name("repeat"),
            rule: Some(name("repeats")),
            values: Values::Unattended {
                address: Box::new(seat("agent", "cy")),
                count: 1,
            },
        }))
    );
}

/// An ask, under the fourth task, that states a budget.
pub(crate) fn asked_under_the_fourth(budget: Vec<(Meter, Amount)>, turn: Option<Said>) -> Stated {
    Stated::Ask(Asking::Ask(Ask {
        to: seat("agent", "bo"),
        content: Digest("q".to_owned()),
        expected: vec![Member::Seat(seat("agent", "cy"))],
        escalation: Vec::new(),
        line: ClosingRule::One,
        deadline: None,
        default: SetDefault::Stop,
        turn,
        budget,
    }))
}

/// An ask under the fourth that states a budget is refused `hops`, before its budget is read.
///
/// Scenario: a chain of four tasks under the line on hops at 4; ana asks `agent/bo`, expecting
/// `agent/cy`, under `u4`, with 1 on `money` (§4.7, §6.7, §8.1).
///
/// Expected behavior:
/// - it is refused `hops`, not `budget_without_task`.
#[test]
fn an_ask_under_the_fourth_is_refused_hops_before_its_budget() {
    let mut world = chain(4, vec![line("hops")]);
    let budget = vec![(Meter(name("money")), Amount(1))];

    let refused = by(
        &mut world,
        "ana",
        asked_under_the_fourth(budget, Some(Said::Turn(name("u4")))),
    );

    assert_eq!(refused, Ok(Err(hops())));
}

/// An ask under no turn is never past the line, at a line of 0: it reaches the check of its budget.
///
/// Scenario: the line on hops at 0, in a space of the agents with no task; ana asks `agent/bo`,
/// expecting `agent/cy`, under no turn, with no budget, and again with 1 on `money` (§6.7, §8.1).
///
/// Expected behavior:
/// - with no budget it is admitted;
/// - with a budget it is refused `budget_without_task`.
#[test]
fn an_ask_under_no_turn_is_never_past_the_line_even_at_zero() {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = vec![lined("hops", Bound::Count(0))];

    let plain = by(&mut world, "ana", asked_under_the_fourth(Vec::new(), None));
    let budgeted = by(
        &mut world,
        "ana",
        asked_under_the_fourth(vec![(Meter(name("money")), Amount(1))], None),
    );

    assert!(matches!(plain, Ok(Ok(_))), "{plain:?}");
    assert_eq!(budgeted, Ok(Err(refusal("budget_without_task"))));
}

/// A send to a selection under the fourth is refused whole, once.
///
/// Scenario: a chain of four tasks under the line on hops at 4; ana sends `s` to the selection of
/// `agent/bo` and `agent/cy` under `u4` (§4.7, §6.7).
///
/// Expected behavior:
/// - it is refused `hops`, and no task beyond the chain's four is opened.
#[test]
fn a_selection_under_the_fourth_is_refused_whole() {
    let mut world = chain(4, vec![line("hops")]);
    let selection = Send {
        to: Addressed::Selection(vec![seat("agent", "bo"), seat("agent", "cy")]),
        ..under(4, "bo", "s")
    };

    let refused = by(&mut world, "ana", Stated::Send(selection));

    assert_eq!(refused, Ok(Err(hops())));
    assert_eq!(world.tasks().len(), 4);
}

/// Hops is checked before a gate: a send under the fourth that a clause of the charter gates on an
/// approval is refused `hops`, and does not wait.
///
/// Scenario: a chain of four tasks under the line on hops at 4, and a clause of the charter that
/// gates a send on an approval; ana sends to bo under `u4` (§5, §6.7, §8.1).
///
/// Expected behavior:
/// - it is refused `hops`, and no gated act is recorded.
#[test]
fn hops_is_checked_before_a_gate() {
    let mut world = chain(4, vec![line("hops")]);
    world.charter = vec![Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: Effect::Gate(Gate::Approval(Vec::new())),
    }];

    let refused = by(&mut world, "ana", Stated::Send(under(4, "bo", "gated")));

    assert_eq!(refused, Ok(Err(hops())));
    assert_eq!(world.tasks().len(), 4);
}

/// With no line on hops, a chain grows to any depth.
///
/// Scenario: a chain of six tasks, each under the turn that fetched the one before, with no line on
/// hops (§6.7: a guard with no line does not hold).
///
/// Expected behavior:
/// - every send is admitted, and `task-6` is stamped depth 6.
#[test]
fn with_no_line_on_hops_a_chain_grows_past_the_default() {
    let world = chain(6, Vec::new());

    assert_eq!(depth(&world, &task(6)), Some(6));
}

/// A joined message reads no parent, so hops does not hold it: one to a task of depth 4 at a line
/// of 4 is admitted, and no turn is asked of.
///
/// Scenario: a chain of four tasks under the line on hops at 4; ana, which holds `task-4`, says `j`
/// to `agent/di` about `task-4`, as the task's address to its sender, which joins it (§4.3, §6.7).
///
/// Expected behavior:
/// - it is admitted;
/// - none of its rounds asks a `Turn`; the turn open at its seat is asked in its last round alone,
///   beside the cards at its address, which say whether it owes a wake (§8.4, rule 7), and none of
///   its checks reads it.
#[test]
fn a_joined_message_reads_no_parent_and_hops_does_not_hold_it() {
    let mut world = chain(4, vec![line("hops")]);
    let joining = || {
        Stated::Send(Send {
            content: Digest("j".to_owned()),
            ..about(&seat("agent", "di"), "task-4")
        })
    };

    let rounds = world.rounds("ana", Some(seat("agent", "ana")), joining());
    let joined = by(&mut world, "ana", joining());

    assert!(matches!(joined, Ok(Ok(_))), "{joined:?}");
    let asks = |round: &Vec<Question>, kind: fn(&Question) -> bool| round.iter().any(kind);
    let turned = |question: &Question| matches!(question, Question::Turn(_));
    let open = |question: &Question| matches!(question, Question::OpenTurn(_));
    let carded = |question: &Question| matches!(question, Question::Card(_));
    let (last, before) = rounds.split_last().expect("rounds");
    assert!(!rounds.iter().any(|round| asks(round, turned)));
    assert!(!before.iter().any(|round| asks(round, open)));
    assert!(asks(last, carded));
}
