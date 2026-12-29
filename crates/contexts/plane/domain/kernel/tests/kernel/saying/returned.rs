// SPDX-License-Identifier: Apache-2.0
//! Custody's source (§3.3, rule 5; §4.4): when the hold a task was taken under ends, by an act or
//! by what falls due on an act's way, the task returns to its seat, in the plane's hands, and a
//! task held under another hold stays where it is.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Releasing, Revoking, Stated, Taking};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task::{self, Position};
use munus_kernel::seats::end::{Release, Revoke};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::Verdict;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::seats::{Eligible, Hold};
use munus_kernel::shape::task::{Changed, Task};

use crate::saying::acts::one;
use crate::saying::world::World;
use crate::talk::{declaration, name, seat};

/// A world where bo, ana and cy each register their own agent's seat, `review` of one place is
/// declared with `term`, bo binds `review/space` as `agent/bo`, ana sends `x` there and `y` to
/// `agent/bo`, and bo takes both: the first under his binding, the second under his registration.
/// Returns it, with the binding's id.
fn held(term: Option<Time>) -> (World, Id) {
    let mut world = World::default();
    let mut review = declaration();
    review.keys = Some(false);
    review.eligible = Some(Eligible::Any);
    review.term = term;
    for (role, declared) in [("agent", declaration()), ("review", review)] {
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role {
                name: name(role),
                declaration: declared,
            }),
        );
    }
    for who in ["bo", "ana", "cy"] {
        world.must(who, None, take("agent", who));
    }
    let bound = world.must("bo", Some(seat("agent", "bo")), take("review", "space"));
    let binding = bound
        .facts
        .iter()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => Some(live.id.clone()),
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .unwrap();
    for (to, said) in [(seat("review", "space"), "x"), (seat("agent", "bo"), "y")] {
        world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(Send {
                to: Addressed::Seat(to),
                content: Digest(said.to_owned()),
                deadline: None,
                expires: None,
                budget: Vec::new(),
                turn: None,
                parent: None,
                about: None,
                context: None,
                reply_by: None,
                copies: 1,
                set: None,
                wake: false,
                plan: false,
            }),
        );
    }
    for id in [one(), second()] {
        world.must(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(id)),
        );
    }
    (world, binding)
}

/// A take of `at`'s seat `point`.
pub fn take(at: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(at, point),
        incarnation: None,
    }))
}

/// The id of the second task ana's sends open.
fn second() -> Id {
    Id("task-2".to_owned())
}

/// A task by its id, its position, and how and when its last former custody ended where it has
/// one.
type Standing = (Id, Position, Option<(Changed, Time)>);

/// The standing of each task a verdict carries.
fn returned(verdict: &Verdict) -> Vec<Standing> {
    verdict
        .facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::Task(found) => Some(found),
            Fact::Hold(_)
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .map(|found: &Task| {
            let last = task::history(found)
                .formers
                .last()
                .map(|former| (former.changed, former.ended));
            (task::id(found).clone(), task::position(found), last)
        })
        .collect()
}

/// The end of a hold by its holder's release or by the owner's revoke returns the task taken
/// under it to its seat, at the act's time, and leaves the task taken under another hold.
///
/// Scenario: bo holds `task-1` under his binding of `review/space` and `task-2` under his
/// registration of `agent/bo` (§3.3, rules 4 and 5; §4.4). Bo releases the binding at 30; in a
/// second world alike, the owner revokes it at 30.
///
/// Expected behavior:
/// - each verdict carries `task-1` with the plane, `waiting`, its custody ended as returned at 30;
/// - neither carries `task-2`, which bo still holds, `taken`.
#[test]
fn an_end_of_a_hold_by_an_act_returns_the_tasks_taken_under_it_and_no_other() {
    let ends = |binding: &Id| {
        [
            (
                "bo",
                Some(seat("agent", "bo")),
                Stated::Release(Releasing::Hold(Release {
                    hold: binding.clone(),
                })),
            ),
            (
                "owner",
                None,
                Stated::Revoke(Revoking::Hold(Revoke {
                    hold: binding.clone(),
                    ground: name("moved"),
                })),
            ),
        ]
    };

    let ended: Vec<_> = (0..2)
        .map(|which| {
            let (mut world, binding) = held(None);
            world.now = Time(30);
            let (who, as_seat, stated) = ends(&binding)[which].clone();
            let verdict = world.must(who, as_seat, stated);
            let kept = world.task(&second()).map(task::position);
            (returned(&verdict), kept)
        })
        .collect();

    for (carried, kept) in ended {
        assert_eq!(
            carried,
            [(
                one(),
                Position::Waiting,
                Some((Changed::Returned, Time(30)))
            )]
        );
        assert_eq!(kept, Some(Position::Taken));
    }
}

/// The end of a hold that falls due on an act's way returns the task taken under it to its seat,
/// at the hold's own end, in the act's step.
///
/// Scenario: `review` states a term of 10 seconds; bo holds `task-1` under his binding of
/// `review/space`, taken at 0, and `task-2` under his registration; at 20 cy takes `review/space`
/// as `agent/cy`, on whose way bo's binding ends by its term (§3.3, rule 5; §8.1, step 4).
///
/// Expected behavior:
/// - cy's take is admitted, and its verdict carries `task-1` with the plane, `waiting`, its custody
///   ended as returned at 10;
/// - it carries no `task-2`, which bo still holds, `taken`.
#[test]
fn an_end_that_falls_due_on_an_act_s_way_returns_the_tasks_taken_under_it() {
    let (mut world, _) = held(Some(Time(10)));
    world.now = Time(20);

    let verdict = world.must("cy", Some(seat("agent", "cy")), take("review", "space"));

    assert!(verdict.act.is_ok(), "{verdict:?}");
    assert_eq!(
        returned(&verdict),
        [(
            one(),
            Position::Waiting,
            Some((Changed::Returned, Time(10)))
        )]
    );
    assert_eq!(
        world.task(&second()).map(task::position),
        Some(Position::Taken)
    );
}

/// The end of the author's own registration, falling due on its take's way, returns the task
/// taken under it to its seat, though the take is refused.
///
/// Scenario: bo holds `task-1` under his binding of `review/space` and `task-2` under his
/// registration of `agent/bo`, both taken at 0; the owner then declares `agent` again with a term
/// of 10 seconds, and at 20 bo takes `review/desk` as `agent/bo`, on whose way his registration
/// ends by its term (§3.3, rule 5; §8.1, step 4; §1.1).
///
/// Expected behavior:
/// - the take is refused `not_holder`;
/// - `task-2` is with the plane, `waiting`, its custody ended as returned at 10;
/// - `task-1`, held under the binding, is still bo's, `working`.
#[test]
fn an_end_of_the_author_s_own_registration_on_its_way_returns_the_tasks_taken_under_it() {
    let (mut world, _) = held(None);
    let mut agent = declaration();
    agent.term = Some(Time(10));
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: agent,
        }),
    );
    world.now = Time(20);

    let came = world.act("bo", Some(seat("agent", "bo")), take("review", "desk"));

    assert_eq!(
        came.map(|decided| decided.map_err(|refusal| refusal.code.0)),
        Ok(Err("not_holder".to_owned()))
    );
    let standing = |id: &Id| {
        world.task(id).map(|found| {
            let last = task::history(found)
                .formers
                .last()
                .map(|former| (former.changed, former.ended));
            (task::position(found), last)
        })
    };
    assert_eq!(
        standing(&second()),
        Some((Position::Waiting, Some((Changed::Returned, Time(10)))))
    );
    assert_eq!(standing(&one()), Some((Position::Working, None)));
}
