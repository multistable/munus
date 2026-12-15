// SPDX-License-Identifier: Apache-2.0
//! Three things that fall due on one act's way, of one copy under a line: the end of the hold it
//! was taken under, its question gone unanswered, and its set's deadline (§8.1, step 4; §8.2, steps
//! 1, 3, 5 and 6). Each finds the copy as the one before it left it.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Stated, Taking};
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Outcome, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest};
use munus_kernel::shape::seats::{Eligible, Match, Places};
use munus_kernel::shape::task::{Canceled, Changed, Ending as Ended};

use super::super::{ended, id, lined, takes};
use crate::saying::acts::{AGENTS, bare};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::{declaration, name, seat};

/// Ana's take, as `agent/ana`, of the seat `point` of `team`.
fn binds(world: &mut World, point: &str) {
    let taken = Stated::Take(Taking::Seat(Take {
        seat: seat("team", point),
        incarnation: None,
    }));
    world.must("ana", Some(seat("agent", "ana")), taken);
}

/// A copy that a hold's end returned to its seat, and whose question then went unanswered, is
/// closed by its set as the question's end left it, not as its return did.
///
/// Scenario: `team` is a role of seats that parties hold, matched by prefix, of two places and a
/// term of 800. Ana binds `team/space/a` at 0, cy sends two copies there under `one` with the
/// deadline 1000, and ana takes `task-1`. At 300 she binds `team/space` too, which covers the seat;
/// at 350 she asks cy about `task-1`, to be replied to by 900. At 1000, before any pass, she answers
/// `task-1` (§3.1; §4.3; §4.5, an answer after the end by a party that holds its seat is late;
/// §4.7).
///
/// Expected behavior:
/// - the answer is admitted, and first on its way are the end of her first binding, due at 800,
///   the `unanswered` of `task-1`, due at 900, the close of `set-1`, due at 1000, and the end of
///   each copy, due at the close;
/// - `task-1` is canceled at the close, returned once, with no question open and one unanswered.
#[test]
fn a_copy_returned_and_then_unanswered_is_closed_by_its_set_as_its_question_left_it() {
    let mut world = World::new(&AGENTS, &[]);
    let mut team = declaration();
    team.keys = Some(false);
    team.matching = Some(Match::Prefix);
    team.eligible = Some(Eligible::Any);
    team.term = Some(Time(800));
    team.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let declared = Rule::Role {
        name: name("team"),
        declaration: team,
    };
    world.must("owner", None, Stated::Rule(declared));
    binds(&mut world, "space/a");
    let copies = lined(&seat("team", "space/a"), 2, ClosingRule::One, Rest::Cancel);
    world.must("cy", Some(seat("agent", "cy")), copies);
    takes(&mut world, "ana", "task-1");
    world.now = Time(300);
    binds(&mut world, "space");
    world.now = Time(350);
    let asked = Send {
        reply_by: Some(Time(900)),
        ..about(&seat("agent", "cy"), "task-1")
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(asked));

    world.now = Time(1_000);
    let answered = world.act(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Answer(Answering::Task(id("task-1"))),
    );

    let verdict = answered.expect("built").expect("admitted");
    let fell: Vec<_> = (verdict.due.iter())
        .map(|entry| (entry.declared.said.clone(), entry.outcome))
        .collect();
    let due = |word, at| (vec![bare(word)], Outcome::Applied { due: Time(at) });
    assert_eq!(
        fell,
        [
            due("expired", 800),
            due("unanswered", 900),
            due("expired", 1_000),
            due("canceled", 1_000),
            due("canceled", 1_000),
        ]
    );
    let copy = world.task(&id("task-1")).expect("the copy");
    assert_eq!(
        ended(&world, &id("task-1")),
        Some(Ended::Canceled(Canceled::Close))
    );
    let pause = task::history(copy).pause;
    assert_eq!((pause.reply, pause.unanswered), (None, 1));
    let changed: Vec<_> = (task::history(copy).formers.iter())
        .map(|former| former.changed)
        .collect();
    assert_eq!(changed, [Changed::Returned]);
}
