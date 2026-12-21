// SPDX-License-Identifier: Apache-2.0
//! What a plan's making does not read and does not build (§5): its shape is read at its pass, and
//! a capacity, a budget, a time to reply by, a wake and a rule that gates it stop it.

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::{Addressed, Closing, Send, Topic};
use munus_kernel::shape::act::Opens;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Amount, Id, Meter, Time};
use munus_kernel::shape::machine::Referred;
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};

use super::{planned, waiting};
use crate::saying::acts::{AGENTS, send};
use crate::saying::world::{World, plan_digest};
use crate::send::selection::seats;
use crate::talk::{made, name, seat};
use crate::time::waits::gating;

/// What a plan's making does not build stops it, each in words that name it: a capacity it names,
/// a budget, a time to reply by, a wake, and a rule that gates it.
///
/// Scenario: ana plans `x` to the selection of `agent/bo`, in turn: in the capacity of a hold;
/// with a budget of 5 on `money`; stating a time to reply by; asking for a wake; and under a
/// charter's clause that gates a send (§1.5; §4.3; §5; §8.4, rule 7).
///
/// Expected behavior:
/// - each stops as not built, in words that hold what it states; nothing is recorded.
#[test]
fn what_a_plans_making_does_not_build_stops_it() {
    let base = || planned(Addressed::Selection(seats(&["bo"])), "x");
    let budgeted = Send {
        budget: vec![(Meter(name("money")), Amount(5))],
        ..base()
    };
    let replied = Send {
        reply_by: Some(Time(60)),
        ..base()
    };
    let woken = Send {
        wake: true,
        ..base()
    };
    let cases: [(&str, Send, bool, bool); 5] = [
        ("capacity", base(), true, false),
        ("budget", budgeted, false, false),
        ("reply by", replied, false, false),
        ("wake", woken, false, false),
        ("gates", base(), false, true),
    ];
    for (words, stated, lent, gated) in cases {
        let mut world = World::new(&AGENTS, &[]);
        if gated {
            world.charter = vec![gating(&[])];
        }
        let before = world.state.entries.len();
        let mut act = made("ana", Some(seat("agent", "ana")), "p", Stated::Send(stated));
        if lent {
            act.capacity = Some(munus_kernel::shape::parties::Capacity::Hold(Id(
                "hold-1".to_owned()
            )));
        }

        let came = world.decided(&act);

        match came {
            Err(NotBuilt(what)) => assert!(what.contains(words), "{words}: {what}"),
            other => panic!("{words}: {other:?}"),
        }
        assert_eq!(world.state.entries.len(), before, "{words}");
    }
}

/// A plan's shape is not read when it is made: what it is about, its copies, a seat named twice,
/// a selection of none and a line are each read at its pass, and the plan is gated, its digest
/// covering each.
///
/// Scenario: ana sends `x` to bo, opening `task-1`; then, each in a space of its own, plans `x` to
/// the selection of `agent/cy` about `task-1`; with 2 copies; to `agent/cy` and `agent/cy`; to no
/// seat; and to `agent/cy` and `agent/di` under a line of one (§4.7; §5).
///
/// Expected behavior:
/// - each is gated, its form holding what it stated, and its count is its number of addresses.
#[test]
fn a_plans_shape_is_not_read_when_it_is_made() {
    let base = |points: &[&str]| planned(Addressed::Selection(seats(points)), "x");
    let about = Send {
        about: Some(Topic::Task(Id("task-1".to_owned()))),
        ..base(&["cy"])
    };
    let copied = Send {
        copies: 2,
        ..base(&["cy"])
    };
    let lined = Send {
        set: Some(Closing {
            line: ClosingRule::One,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        ..base(&["cy", "di"])
    };
    let cases = [
        ("about", about, 1),
        ("copies", copied, 1),
        ("twice", base(&["cy", "cy"]), 2),
        ("none", base(&[]), 0),
        ("line", lined, 2),
    ];
    for (what, stated, count) in cases {
        let mut world = World::new(&AGENTS, &[]);
        world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(send(&seat("agent", "bo"), Vec::new())),
        );

        let made = world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(stated.clone()),
        );

        let Some(Referred::Plan(answered)) = made.receipt.map(|receipt| receipt.refers) else {
            panic!("{what}: no plan answered");
        };
        assert_eq!(answered.count, count, "{what}");
        let Opens::Plan(opened) = waiting(&world, "gated-act-1").opens else {
            panic!("{what}: the act opens no plan");
        };
        assert_eq!(opened.form.copies, stated.copies, "{what}");
        assert_eq!(
            opened.form.about.as_ref(),
            stated.about.as_ref().map(Topic::id),
            "{what}"
        );
        assert_eq!(
            opened.form.set.map(|closing| closing.line),
            stated.set.map(|closing| closing.line),
            "{what}"
        );
        assert_eq!(opened.digest, plan_digest(&opened.form), "{what}");
    }
}
