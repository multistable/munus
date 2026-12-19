// SPDX-License-Identifier: Apache-2.0
//! The caps on open tasks and each principal's share of them (§6.7, §8.1): a task past the cap of
//! unattended tasks at its address, or its principal's share of it, opens gated, and the plane's
//! `gate` of it follows the send's entry; a send one of whose tasks is past the cap of gated tasks,
//! or the share of it, is refused whole, under the rule `open tasks`. A send's tasks are counted
//! one by one, each copy and each address of a selection, each with those before it; the caps come
//! after the guards on messages and before the budget. A gated act meets them at its admission, and
//! again at its pass. In `room`, when a gated task falls due: once a step brings room for it.

mod room;

use munus_kernel::acts::{Stated, Witnessed};
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Amount, Digest, Id, Meter};
use munus_kernel::shape::machine::{Reaction, Refusal, Values};
use munus_kernel::shape::rules::{Bound, Clause, Share};

use crate::saying::acts::{AGENTS, bare, by, send, words};
use crate::saying::world::{Came, World};
use crate::send::hops::{budgeted_chain, under};
use crate::send::messages::past;
use crate::send::selection::{ruled, seats, selected};
use crate::talk::{lined, name, per, seat};
use crate::time::waits::gating;

/// A space of the agents ana, bo, cy and di, ana and bo binding `review/space`, under `lines`.
fn world(lines: Vec<Clause>) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.lines = lines;
    world
}

/// The caps at `unattended` and, where given, `gated`, with `share` of each where given.
fn caps(unattended: u32, gated: Option<u32>, share: Option<Share>) -> Vec<Clause> {
    let mut lines = vec![lined("unattended", Bound::Count(unattended))];
    lines.extend(gated.map(|count| lined("gated", Bound::Count(count))));
    lines.extend(share.map(|share| lined("share", Bound::Share(share))));
    lines
}

/// One half.
fn half() -> Option<Share> {
    Share::new(1, 2)
}

/// A send of `content` to the agent `to`.
fn to(point: &str, content: &str) -> Stated {
    Stated::Send(Send {
        content: Digest(content.to_owned()),
        ..send(&seat("agent", point), Vec::new())
    })
}

/// The plane's `gate` of a task past the line `code`.
fn gate(code: &str) -> (Act, Vec<Said>) {
    (Act::Reaction(Reaction::Gate), vec![bare(code)])
}

/// The acts of the entries a verdict appended, but its first.
fn after_the_first(came: &Came) -> Vec<(Act, Vec<Said>)> {
    words(came).into_iter().skip(1).collect()
}

/// The refusal of a send past the cap of gated tasks, `cap`, or its share of it, `share`.
fn open_tasks(code: &str) -> Refusal {
    ruled(code, "open tasks")
}

/// The id of each fact served to the head of the agent `to`, in order.
fn served(world: &World, to: &str) -> Vec<Id> {
    world
        .state
        .heads
        .get(&seat("agent", to))
        .map_or_else(Vec::new, |heads| {
            heads.iter().map(|head| head.fact.clone()).collect()
        })
}

/// Where each of the tasks `task-1` to `task-<n>` stands.
fn positions(world: &World, n: usize) -> Vec<Option<Position>> {
    (1..=n)
        .map(|k| world.task(&Id(format!("task-{k}"))).map(task::position))
        .collect()
}

/// §6.7's caps: a task past the cap of unattended tasks opens gated, after the send's entry the
/// plane's `gate` stating `cap`; a send past the cap of gated tasks is refused whole.
///
/// Scenario: the cap of unattended tasks at 2 and of gated tasks at 1, with no share; ana sends `a`,
/// `b`, `c` and `d` to bo (§6.7: "unattended … past the cap, a new task is `gated`"; "gated … past
/// the cap, the send is refused").
///
/// Expected behavior:
/// - `a` and `b` open waiting tasks, each verdict one entry;
/// - `c` is admitted, its task gated, and its verdict's second entry the plane's `gate`, `cap`;
/// - `d` is refused `cap`, under the rule `open tasks`, and opens nothing;
/// - bo's head is served `task-1` and `task-2` alone: a gated task is served to nobody (§4.5).
#[test]
fn a_task_past_the_unattended_cap_opens_gated_and_a_send_past_the_gated_cap_is_refused() {
    let mut world = world(caps(2, Some(1), None));

    let a = by(&mut world, "ana", to("bo", "a"));
    let b = by(&mut world, "ana", to("bo", "b"));
    let c = by(&mut world, "ana", to("bo", "c"));
    let d = by(&mut world, "ana", to("bo", "d"));

    assert_eq!(
        (
            after_the_first(&a),
            after_the_first(&b),
            after_the_first(&c)
        ),
        (Vec::new(), Vec::new(), vec![gate("cap")])
    );
    assert_eq!(d, Ok(Err(open_tasks("cap"))));
    assert_eq!(
        positions(&world, 4),
        [
            Some(Position::Waiting),
            Some(Position::Waiting),
            Some(Position::Gated),
            None
        ]
    );
    assert_eq!(
        served(&world, "bo"),
        [Id("task-1".to_owned()), Id("task-2".to_owned())]
    );
}

/// A principal's share of each cap counts its own tasks at the address, compared exactly: one half
/// of 3 is passed by 2, and one half of 2 by 2.
///
/// Scenario: the cap of unattended tasks at 3 and of gated tasks at 2, each principal's share one
/// half; ana sends `a` and `b` to bo, cy sends `c` to bo, and ana sends `d` to bo (§6.7: "share …
/// of each cap").
///
/// Expected behavior:
/// - `a` waits; `b`, ana's second of a cap of 3, is gated, the plane's `gate` stating `share`;
/// - `c`, cy's first, waits: bo holds two unattended tasks with it, within the cap;
/// - `d` is refused `share`, under the rule `open tasks`: past ana's share of the unattended cap,
///   it would be her second gated task of a cap of 2.
#[test]
fn a_principal_s_share_of_each_cap_counts_its_own_tasks_compared_exactly() {
    let mut world = world(caps(3, Some(2), half()));

    let a = by(&mut world, "ana", to("bo", "a"));
    let b = by(&mut world, "ana", to("bo", "b"));
    let c = by(&mut world, "cy", to("bo", "c"));
    let d = by(&mut world, "ana", to("bo", "d"));

    assert_eq!(
        (
            after_the_first(&a),
            after_the_first(&b),
            after_the_first(&c)
        ),
        (Vec::new(), vec![gate("share")], Vec::new())
    );
    assert_eq!(d, Ok(Err(open_tasks("share"))));
    assert_eq!(
        positions(&world, 3),
        [
            Some(Position::Waiting),
            Some(Position::Gated),
            Some(Position::Waiting)
        ]
    );
}

/// At one address the cap comes before its share: a task past both is gated stating `cap`.
///
/// Scenario: the cap of unattended tasks at 2, each principal's share one half, with no other
/// line; ana sends `a` to bo and cy sends `c` to bo, each waiting; then ana sends `d` to bo, past
/// the cap, with bo's two unattended tasks, and past her share, with her own (§6.7: "each cap
/// before its share").
///
/// Expected behavior:
/// - `d` is admitted, its task gated, the plane's `gate` stating `cap`, not `share`.
#[test]
fn at_one_address_the_cap_comes_before_its_share() {
    let mut world = world(caps(2, None, half()));
    by(&mut world, "ana", to("bo", "a")).unwrap().unwrap();
    by(&mut world, "cy", to("bo", "c")).unwrap().unwrap();

    let d = by(&mut world, "ana", to("bo", "d"));

    assert_eq!(after_the_first(&d), [gate("cap")]);
}

/// A share of none of a cap is a share: a principal's sends fill none of the cap, so each of its
/// tasks is past it.
///
/// Scenario: the cap of unattended tasks at 3, each principal's share 0, and ana sends `a` to bo;
/// then, with the cap of gated tasks at 2 as well, she sends `b` to bo (§6.7: a principal's share
/// of a cap "is the part of it that its sends may fill").
///
/// Expected behavior:
/// - `a` is admitted, its task gated, the plane's `gate` stating `share`;
/// - `b` is refused `share`, under the rule `open tasks`: past her share of the gated cap too.
#[test]
fn a_share_of_none_of_a_cap_fills_none_of_it() {
    let none = Share::new(0, 1);
    let mut ungated = world(caps(3, None, none));
    let mut gated = world(caps(3, Some(2), none));

    let a = by(&mut ungated, "ana", to("bo", "a"));
    let b = by(&mut gated, "ana", to("bo", "b"));

    assert_eq!(after_the_first(&a), [gate("share")]);
    assert_eq!(b, Ok(Err(open_tasks("share"))));
}

/// A send's gated tasks at one address are counted with each other against the cap of gated
/// tasks: a send whose second task would be the second gated there is refused whole.
///
/// Scenario: the cap of unattended tasks at 0 and of gated tasks at 1, with no share; ana sends
/// `x` to `review/space` in two copies, its places (§4.7, §6.7: a send's tasks counted one by one).
///
/// Expected behavior:
/// - the send is refused `cap`, under the rule `open tasks`, and opens nothing: its first copy is
///   within the gated cap, and its second, with the first, is past it.
#[test]
fn a_send_s_gated_tasks_at_one_address_are_counted_with_each_other() {
    let mut world = world(caps(0, Some(1), None));
    let copied = Stated::Send(Send {
        copies: 2,
        ..send(&seat("review", "space"), Vec::new())
    });

    let came = by(&mut world, "ana", copied);

    assert_eq!(came, Ok(Err(open_tasks("cap"))));
    assert_eq!(positions(&world, 1), [None]);
}

/// A send's copies are counted one by one, each with the tasks before it: only a copy past the
/// cap is gated, with a `gate` of its own.
///
/// Scenario: the cap of unattended tasks at 2, with no other line; di sends `a` to `review/space`,
/// then ana sends `x` to it in two copies (§4.7, §6.7).
///
/// Expected behavior:
/// - ana's send is admitted, its entries the send's, then one `gate` stating `cap`;
/// - di's `task-1` and ana's first copy, `task-2`, wait, and her second, `task-3`, is gated.
#[test]
fn a_send_s_copies_are_counted_one_by_one_and_only_one_past_the_cap_is_gated() {
    let mut world = world(caps(2, None, None));
    let review = |content: &str, copies| {
        Stated::Send(Send {
            content: Digest(content.to_owned()),
            copies,
            ..send(&seat("review", "space"), Vec::new())
        })
    };
    by(&mut world, "di", review("a", 1)).unwrap().unwrap();

    let came = by(&mut world, "ana", review("x", 2));

    assert_eq!(after_the_first(&came), [gate("cap")], "{came:?}");
    assert_eq!(
        positions(&world, 3),
        [
            Some(Position::Waiting),
            Some(Position::Waiting),
            Some(Position::Gated)
        ]
    );
}

/// Each address of a selection is placed by its own count: one at its cap is gated, and one
/// within it waits.
///
/// Scenario: the cap of unattended tasks at 1, with no other line; di sends `a` to bo, then ana
/// sends to the selection of bo and cy (§4.7, §6.7; the text's table of the places that read two
/// ways: "a selection of two addresses, one of them at its cap | bo: gated, cy: waiting").
///
/// Expected behavior:
/// - the selection is admitted, with one `gate` stating `cap`;
/// - its task at bo, `task-2`, is gated, and its task at cy, `task-3`, waits.
#[test]
fn each_address_of_a_selection_is_placed_by_its_own_count() {
    let mut world = world(caps(1, None, None));
    by(&mut world, "di", to("bo", "a")).unwrap().unwrap();

    let came = by(
        &mut world,
        "ana",
        selected(&seats(&["bo", "cy"]), None, 0, None),
    );

    assert_eq!(after_the_first(&came), [gate("cap")]);
    assert_eq!(
        positions(&world, 3),
        [
            Some(Position::Waiting),
            Some(Position::Gated),
            Some(Position::Waiting)
        ]
    );
}

/// The caps come after the guards on messages and before the budget: a send past the rate and the
/// gated cap is refused by the rate, and one past the gated cap and its budget is refused `cap`.
///
/// Scenario: a chain of one task, `task-1`, carrying 1 on `money`; then the caps at 0, with the rate
/// at 0 a minute: bo sends to cy under `u1`. Then the caps at 0 alone: bo sends to cy under `u1`
/// with 2 on `money`. Then the cap of unattended tasks at 0 alone: bo sends the same again (§1.5;
/// §8.1, the caps after the guards on messages and before the budget).
///
/// Expected behavior:
/// - the first is refused `rate`;
/// - the second is refused `cap`, under the rule `open tasks`, and not `over_budget`;
/// - the third, gated and so within every cap, is refused `over_budget`, with 1 left.
#[test]
fn the_caps_come_after_the_guards_on_messages_and_before_the_budget() {
    let money = |amount: i64| vec![(Meter(name("money")), Amount(amount))];
    let mut world = budgeted_chain(1, Vec::new(), money(1));
    let drawing = Send {
        budget: money(2),
        ..under(1, "cy", "drawing")
    };

    let mut lines = caps(0, Some(0), None);
    lines.insert(0, lined("rate", per(0, 60)));
    world.lines = lines;
    let rated = by(&mut world, "bo", Stated::Send(under(1, "cy", "rated")));
    world.lines = caps(0, Some(0), None);
    let capped = by(&mut world, "bo", Stated::Send(drawing.clone()));
    world.lines = caps(0, None, None);
    let budgeted = by(&mut world, "bo", Stated::Send(drawing));

    assert_eq!(rated, Ok(Err(past("rate", (0, 60), None))));
    assert_eq!(capped, Ok(Err(open_tasks("cap"))));
    assert_eq!(
        budgeted,
        Ok(Err(Refusal {
            code: name("over_budget"),
            rule: None,
            values: Values::Left(Amount(1)),
        }))
    );
}

/// A gated act meets the caps at its admission, where only a refusal stops it, and again at its
/// pass, after the plane's `pass`: within the caps its author's `send` follows, its task gated past
/// the unattended cap; past the gated cap the act ends, refused `cap`.
///
/// Scenario: the caps of unattended and of gated tasks at 1, with no share, and the charter's clause
/// `two eyes` gating every send on the owner's approval. ana sends `a`, `b` and `c` to bo, each
/// waiting as `gated act-1` to `gated act-3`; the owner approves `gated act-1`, then `gated act-2`,
/// then `gated act-3`; ana then sends `d` to bo (§5; §6.7; §8.1, step 5 run again at the pass; the
/// text's table of the places that read two ways: "a gated task that starts: its entry | `pass`
/// naming the task").
///
/// Expected behavior:
/// - `a`, `b` and `c` are admitted, each opening no task;
/// - the approval of `gated act-1` records the plane's `pass` and ana's `send`, `task-1` waiting;
/// - that of `gated act-2` records the `pass`, ana's `send` and a `gate` stating `cap`, `task-2`
///   gated;
/// - that of `gated act-3` records the `pass` and the plane's `end` stating `cap`, opening nothing;
/// - `d` is refused `cap` at its admission, under the rule `open tasks`;
/// - two tasks are open, the first waiting and the second gated, and bo's head is served the
///   first alone.
#[test]
fn a_gated_act_meets_the_caps_at_its_admission_and_again_at_its_pass() {
    let mut world = world(caps(1, Some(1), None));
    world.charter = vec![gating(&[])];
    let approve = |world: &mut World, k: usize| {
        let approval = Witnessed::Approval(Id(format!("gated act-{k}")));
        after_the_first(&world.act("owner", None, Stated::Witness(approval)))
    };
    let acts = |words: &[(Act, Vec<Said>)]| words.iter().map(|(act, _)| *act).collect::<Vec<_>>();

    let sent: Vec<bool> = ["a", "b", "c"]
        .into_iter()
        .map(|content| matches!(by(&mut world, "ana", to("bo", content)), Ok(Ok(_))))
        .collect();
    let first = approve(&mut world, 1);
    let second = approve(&mut world, 2);
    let third = approve(&mut world, 3);
    let d = by(&mut world, "ana", to("bo", "d"));

    let pass = Act::Reaction(Reaction::Pass);
    assert_eq!(sent, [true, true, true]);
    assert_eq!(acts(&first), [pass, Act::Send]);
    assert_eq!(
        acts(&second),
        [pass, Act::Send, Act::Reaction(Reaction::Gate)]
    );
    assert_eq!(second.last(), Some(&gate("cap")));
    assert_eq!(
        third,
        [
            (pass, Vec::new()),
            (Act::Reaction(Reaction::End), vec![bare("cap")])
        ]
    );
    assert_eq!(d, Ok(Err(open_tasks("cap"))));
    let open: Vec<(Id, Position)> = world
        .tasks()
        .into_iter()
        .map(|found| (task::id(found).clone(), task::position(found)))
        .collect();
    assert_eq!(
        open.iter().map(|(_, at)| *at).collect::<Vec<_>>(),
        [Position::Waiting, Position::Gated]
    );
    assert_eq!(served(&world, "bo"), [open[0].0.clone()]);
}
