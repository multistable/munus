// SPDX-License-Identifier: Apache-2.0
//! A plan's pass that ends it (§5): a check of the selection's that fails at the pass, its shape,
//! the repeats guard with the plan left out, the guards on messages read again or the line on a
//! selection's size, ends the plan with that check's code, which the apply records as the plane's
//! `end` alone, and which a later apply carries.

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::{Addressed, Closing, Send, Topic};
use munus_kernel::saying::task::{self, Position};
use munus_kernel::shape::act::{Act, Ending, Gated};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Fact, Id, Outcome, Time};
use munus_kernel::shape::machine::{Reaction, Refusal};
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::rules::{Bound, Clause};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::turn::{Item, Served};
use munus_kernel::shape::verdict::Verdict;
use munus_kernel::time::gated as positions;

use super::{applied, ended, gated, made_plan, to};
use crate::saying::acts::{AGENTS, refusal, send};
use crate::saying::world::World;
use crate::send::messages::past;
use crate::send::plan::waiting;
use crate::send::selection::{capped, ruled};
use crate::talk::{lined, name, per, seat};

/// A line on a selection's copies, closing at `k` of them.
const fn line(k: u32) -> Closing {
    Closing {
        line: ClosingRule::KOfN(k),
        rest: Rest::Cancel,
        default: SetDefault::Stop,
    }
}

/// The word of the `end` an apply's verdict holds as its act, where it holds one of the plane's.
fn ending(verdict: &Verdict) -> Option<String> {
    let entry = verdict.act.as_ref().ok()?;
    match (&entry.author, entry.declared.said.first()) {
        (Author::Plane(_), Some(Said::Name(word))) => Some(word.0.clone()),
        _ => None,
    }
}

/// Returns ana's apply of the plan `stated`, made in a space of the agents under `lines` changed
/// to `after` between the plan and its apply, and the world after it.
fn passing(
    stated: Send,
    lines: Vec<Clause>,
    after: Option<Vec<Clause>>,
) -> (Verdict, World, Digest) {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = lines;
    let plan = made_plan(&mut world, stated);
    if let Some(after) = after {
        world.lines = after;
    }
    let verdict = applied(&mut world, "ana", "ana", &plan)
        .expect("built")
        .expect("admitted");
    (verdict, world, plan)
}

/// A check that fails at a plan's pass ends the plan with its code: the apply is admitted, its act
/// the plane's `end` of the plan stating the code, due at once; the plan ended, its author told;
/// no task opened; and a later apply carries the code.
///
/// Scenario: at 0 ana plans `x` to the selection of `agent/bo` and `agent/cy`, stating 2 copies;
/// she applies it, and applies it again (§4.7; §5).
///
/// Expected behavior:
/// - the apply's act is the plane's `end` stating `copies_on_a_selection`, applied, due at 0,
///   naming `gated-act-1`; nothing follows it, and it answers nothing;
/// - its one fact is the plan ended at 0, refused `copies_on_a_selection`;
/// - `agent/ana` is served an `ending` of `gated-act-1`;
/// - no task is opened, and nothing is appended to a guard;
/// - the second apply is refused `plan_ended`, carrying the state `copies_on_a_selection`.
#[test]
fn a_check_that_fails_at_a_plans_pass_ends_the_plan_with_its_code() {
    let mut world = World::new(&AGENTS, &[]);
    let plan = made_plan(
        &mut world,
        Send {
            copies: 2,
            ..to(&["bo", "cy"], "x")
        },
    );
    let made = waiting(&world, "gated-act-1");

    let verdict = applied(&mut world, "ana", "ana", &plan)
        .expect("built")
        .expect("admitted");
    let again = applied(&mut world, "ana", "ana", &plan);

    let entry = verdict.act.as_ref().expect("an entry");
    assert_eq!(
        (
            entry.act,
            &entry.declared.said,
            entry.outcome,
            &entry.effects
        ),
        (
            Act::Reaction(Reaction::End),
            &vec![Said::Name(name("copies_on_a_selection"))],
            Outcome::Applied { due: Time(0) },
            &vec![Effect::from(gated(1))]
        )
    );
    assert_eq!(ending(&verdict).as_deref(), Some("copies_on_a_selection"));
    assert!(verdict.follows.is_empty() && verdict.receipt.is_none());
    assert_eq!(
        verdict.facts,
        [Fact::Gated(Gated::Ended(positions::ended(
            made,
            Time(0),
            Ending::Refused(refusal("copies_on_a_selection"))
        )))]
    );
    assert_eq!(
        verdict.heads,
        [Served {
            seat: seat("agent", "ana"),
            word: Item::Ending,
            fact: gated(1),
        }]
    );
    assert!(world.tasks().is_empty() && verdict.measures.is_empty());
    assert_eq!(again, Ok(Err(ended("copies_on_a_selection"))));
}

/// What a plan states that a selection does not take ends it at its pass with a selection's code:
/// copies, what it is about, and a line over one copy or past its copies.
///
/// Scenario: ana plans `x`, each in a space of its own: to `agent/bo` and `agent/cy` stating 2
/// copies; to them about `task-9`; to `agent/bo` alone under a line of 1; to `agent/bo` and
/// `agent/cy` under a line of 3; and applies it (§4.7; §5).
///
/// Expected behavior:
/// - each apply ends its plan, the plane's `end` stating `copies_on_a_selection`,
///   `about_on_a_selection`, `line_over_one_copy` and `line_past_copies` in turn;
/// - none opens a task.
#[test]
fn what_a_selection_does_not_take_ends_a_plan_at_its_pass() {
    let cases = [
        (
            Send {
                copies: 2,
                ..to(&["bo", "cy"], "x")
            },
            "copies_on_a_selection",
        ),
        (
            Send {
                about: Some(Topic::Task(Id("task-9".to_owned()))),
                ..to(&["bo", "cy"], "x")
            },
            "about_on_a_selection",
        ),
        (
            Send {
                set: Some(line(1)),
                ..to(&["bo"], "x")
            },
            "line_over_one_copy",
        ),
        (
            Send {
                set: Some(line(3)),
                ..to(&["bo", "cy"], "x")
            },
            "line_past_copies",
        ),
    ];

    for (stated, code) in cases {
        let (verdict, world, _) = passing(stated, Vec::new(), None);

        assert_eq!(ending(&verdict).as_deref(), Some(code));
        assert!(world.tasks().is_empty(), "{code}");
    }
}

/// At a plan's pass its shape comes before the repeats guard, which counts what was said before
/// the plan in the window in force then and leaves the plan itself out: a message the window held
/// no more when the plan was made, and holds again once widened, ends it `repeat`, and its shape
/// first where that fails too; a plan with nothing said before it passes its own count.
///
/// Scenario: under a repeats window of 10, ana sends `x` to `agent/bo` at 0, opening `task-1`;
/// at 20 she plans `x` to the selection of `agent/bo` and `agent/cy`, once plainly and once stating
/// 2 copies, each in a space of its own; the window is widened to a day; she applies the plan. In
/// a third space she plans `x` to them and applies it at once (§5; §6.7; §8.1).
///
/// Expected behavior:
/// - each plan is gated when it is made, the message at 0 out of the window;
/// - the plain plan ends `repeat`, the one stating copies `copies_on_a_selection`;
/// - the plan applied at once passes, its own count left out.
#[test]
fn a_plans_shape_comes_before_the_repeats_guard_which_leaves_the_plan_out() {
    let said_before = |copies: u32| {
        let mut world = World::new(&AGENTS, &[]);
        world.lines = vec![lined("repeats", Bound::Length(Time(10)))];
        world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(send(&seat("agent", "bo"), Vec::new())),
        );
        world.now = Time(20);
        let plan = made_plan(
            &mut world,
            Send {
                copies,
                ..to(&["bo", "cy"], "x")
            },
        );
        world.lines = vec![lined("repeats", Bound::Length(Time(86_400)))];
        applied(&mut world, "ana", "ana", &plan)
            .expect("built")
            .expect("admitted")
    };

    let plain = said_before(1);
    let copied = said_before(2);
    let (at_once, ..) = passing(to(&["bo", "cy"], "x"), Vec::new(), None);

    assert_eq!(ending(&plain).as_deref(), Some("repeat"));
    assert_eq!(ending(&copied).as_deref(), Some("copies_on_a_selection"));
    assert_eq!(at_once.act.map(|entry| entry.act), Ok(Act::Send));
}

/// A guard on messages lowered between a plan and its apply ends the plan at its pass, with the
/// guard's refusal, and a later apply carries its code.
///
/// Scenario: under the burst's line of 3 a minute ana plans `x` to the selection of `agent/bo` and
/// `agent/cy`, which counts 2; the line is lowered to 1 a minute; she applies it, and applies it
/// again (§5; §6.7).
///
/// Expected behavior:
/// - the first apply ends the plan with the plane's `end` stating `burst`, the plan ended refused
///   `burst` at the line of 1 a minute, from 60; no task is opened;
/// - the second is refused `plan_ended`, carrying the state `burst`.
#[test]
fn a_burst_lowered_between_a_plan_and_its_apply_ends_it() {
    let (verdict, mut world, plan) = passing(
        to(&["bo", "cy"], "x"),
        vec![lined("burst", per(3, 60))],
        Some(vec![lined("burst", per(1, 60))]),
    );

    let again = applied(&mut world, "ana", "ana", &plan);

    assert_eq!(ending(&verdict).as_deref(), Some("burst"));
    assert_eq!(how(&verdict), Some(past("burst", (1, 60), Some(60))));
    assert_eq!(world.tasks().len(), 0);
    assert_eq!(again, Ok(Err(ended("burst"))));
}

/// A line on a selection's size lowered between a plan and its apply ends the plan at its pass,
/// past the line, and a later apply carries its code.
///
/// Scenario: ana plans `x` to the selection of `agent/bo`, `agent/cy` and `agent/di`; the line on
/// selections is set to 2; she applies it, and applies it again (§4.7; §5; §6.7).
///
/// Expected behavior:
/// - the first apply ends the plan with the plane's `end` stating `selection_cap`, the plan ended
///   refused `selection_cap` under the guard `selections`, carrying its line, 2; no task is opened;
/// - the second is refused `plan_ended`, carrying the state `selection_cap`.
#[test]
fn a_line_on_selections_lowered_between_a_plan_and_its_apply_ends_it() {
    let (verdict, mut world, plan) = passing(
        to(&["bo", "cy", "di"], "x"),
        Vec::new(),
        Some(vec![lined("selections", Bound::Count(2))]),
    );

    let again = applied(&mut world, "ana", "ana", &plan);

    assert_eq!(ending(&verdict).as_deref(), Some("selection_cap"));
    assert_eq!(how(&verdict), Some(capped(2)));
    assert_eq!(world.tasks().len(), 0);
    assert_eq!(again, Ok(Err(ended("selection_cap"))));
}

/// A plan's pass looks up its addresses: one whose role nobody declared ends the plan
/// `undeclared`, and nothing opens, at that address or any other.
///
/// Scenario: ana plans `x` to the selection of `ghost/x`, a seat of a role nobody declared, and
/// `agent/bo`, which its making does not look up; she applies it (§5: the lookups at its pass;
/// §8.1).
///
/// Expected behavior:
/// - the apply ends the plan, the plane's `end` stating `undeclared`;
/// - no task is opened.
#[test]
fn a_plan_to_an_address_whose_role_nobody_declared_ends_undeclared_at_its_pass() {
    let ghost = Send {
        to: Addressed::Selection(vec![seat("ghost", "x"), seat("agent", "bo")]),
        ..to(&["bo"], "x")
    };

    let (verdict, world, _) = passing(ghost, Vec::new(), None);

    assert_eq!(ending(&verdict).as_deref(), Some("undeclared"));
    assert_eq!(
        world.tasks(),
        Vec::<&munus_kernel::shape::task::Task>::new()
    );
}

/// A plan's pass meets the caps on open tasks: past the cap of gated tasks at an address, it ends
/// with the cap's code under the rule `open tasks`, and nothing opens; past the cap of unattended
/// tasks alone, its task there opens gated, the plane's `gate` following its send.
///
/// Scenario: the cap of unattended tasks at 1, and in one space the cap of gated tasks at 0 too;
/// di sends `a` to `agent/bo`, which fills its unattended cap; ana plans `x` to the selection of
/// `agent/bo` and applies it (§5: the caps at its pass; §6.7).
///
/// Expected behavior:
/// - under both caps, the apply ends the plan, the plane's `end` stating `cap`, the plan ended
///   refused `cap` under the rule `open tasks`; only di's task is open;
/// - under the cap of unattended tasks alone, the apply is ana's `send`, followed by the plane's
///   `gate` stating `cap`, and her task at bo is gated.
#[test]
fn a_plans_pass_meets_the_caps_on_open_tasks() {
    let caps = |gated: Option<u32>| {
        let mut lines = vec![lined("unattended", Bound::Count(1))];
        lines.extend(gated.map(|count| lined("gated", Bound::Count(count))));
        let mut world = World::new(&AGENTS, &[]);
        world.lines = lines;
        world.must(
            "di",
            Some(seat("agent", "di")),
            Stated::Send(send(&seat("agent", "bo"), Vec::new())),
        );
        let plan = made_plan(&mut world, to(&["bo"], "x"));
        let verdict = applied(&mut world, "ana", "ana", &plan)
            .expect("built")
            .expect("admitted");
        (verdict, world)
    };

    let (past, refused) = caps(Some(0));
    let (gated, opened) = caps(None);

    assert_eq!(ending(&past).as_deref(), Some("cap"));
    assert_eq!(how(&past), Some(ruled("cap", "open tasks")));
    assert_eq!(refused.tasks().len(), 1);
    assert_eq!(gated.act.map(|entry| entry.act), Ok(Act::Send));
    assert_eq!(
        gated
            .follows
            .iter()
            .map(|entry| (entry.act, entry.declared.said.clone()))
            .collect::<Vec<_>>(),
        [(Act::Reaction(Reaction::Gate), vec![Said::Name(name("cap"))])]
    );
    assert_eq!(
        opened.task(&Id("task-2".to_owned())).map(task::position),
        Some(Position::Gated)
    );
}

/// The refusal the plan an apply ended at its pass was ended with, where it ended one.
fn how(verdict: &Verdict) -> Option<Refusal> {
    verdict.facts.iter().find_map(|fact| match fact {
        Fact::Gated(Gated::Ended(found)) => match &found.ending {
            Ending::Refused(refusal) => Some(refusal.clone()),
            Ending::CapacityGone | Ending::Expired | Ending::Revoke | Ending::Stop => None,
        },
        Fact::Gated(Gated::Waiting(_) | Gated::Passed(_))
        | Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    })
}
