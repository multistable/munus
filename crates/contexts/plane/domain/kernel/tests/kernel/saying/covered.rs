// SPDX-License-Identifier: Apache-2.0
//! A hold of a seat that parties hold is any hold that covers it (§3.1, §4.4): a task there is
//! held under a binding of a region that covers its seat, read as a send's capacity is read.

use std::collections::BTreeMap;

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, Asked, Fault, Question, decide, kind};
use munus_kernel::shape::ledger::{Digest, Fact, Time};
use munus_kernel::shape::seats::{
    Breaks, Eligible, Hold, Holder, Lease, Live, Match, Places, Region, Worked,
};
use munus_kernel::shape::task::Custodian;

use crate::saying::acts::one;
use crate::saying::world::World;
use crate::talk::{declaration, made, name, principal, seat};

/// A world where `review` matches by prefix under `lease`, no heartbeat keeping it alive; bo and
/// ana register their own agent's seats; bo binds the prefix `a` of `review` as `agent/bo`; and ana
/// sends `x` to `review/a/x`. Returns it, with bo's binding.
fn prefixed(lease: Option<Lease>) -> (World, Live) {
    prefixed_in(lease, None)
}

/// As [`prefixed`], with `review` of `places`.
fn prefixed_in(lease: Option<Lease>, places: Option<Places>) -> (World, Live) {
    let mut world = World::default();
    let mut review = declaration();
    review.keys = Some(false);
    review.eligible = Some(Eligible::Any);
    review.matching = Some(Match::Prefix);
    review.lease = lease;
    review.places = places;
    review.keepalive = Some(false);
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
    let take = |at: &str, point: &str| {
        Stated::Take(Taking::Seat(Take {
            seat: seat(at, point),
            incarnation: None,
        }))
    };
    world.must("bo", None, take("agent", "bo"));
    world.must("ana", None, take("agent", "ana"));
    let bound = world.must("bo", Some(seat("agent", "bo")), take("review", "a"));
    let binding = bound
        .facts
        .iter()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => Some(live.clone()),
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
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Seat(seat("review", "a/x")),
            content: Digest("x".to_owned()),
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
    (world, binding)
}

/// A binding of a region that covers a task's seat is the hold its holder's act is made under:
/// its take is admitted under it, and is work under it.
///
/// Scenario: `review` matches by prefix; bo binds the prefix `a` as `agent/bo`, and ana sends `x`
/// to `review/a/x`; bo takes it as `agent/bo` at 0 (§3.1, a hold covers a region; §4.4; §3.2).
/// What varies is `review`'s lease: none, and one of 100 seconds that work breaks.
///
/// Expected behavior:
/// - under no lease, the take is admitted, and the task's custody is `agent/bo` with bo, its
///   source bo's binding of the prefix;
/// - under a lease that work breaks, the take is admitted, and keeps work under bo's binding of
///   the prefix at 0, next due at 100.
#[test]
fn a_binding_that_covers_a_task_s_seat_holds_the_task() {
    let taken = |lease: Option<Lease>| {
        let (mut world, binding) = prefixed(lease);
        let came = world.act(
            "bo",
            Some(seat("agent", "bo")),
            Stated::Take(Taking::Task(one())),
        );
        let custody = world
            .task(&one())
            .and_then(task::custody)
            .map(|custody| (custody.custodian.clone(), custody.source.clone()));
        let worked = match &came {
            Ok(Ok(verdict)) => verdict.worked.clone(),
            Ok(Err(_)) | Err(_) => None,
        };
        (
            came.map(|decided| decided.is_ok()),
            custody,
            binding.id,
            worked,
        )
    };

    let (admitted, custody, binding, _) = taken(None);
    let (by_work, _, leased, worked) = taken(Some(Lease {
        silence: Time(100),
        breaks: Breaks::Work,
    }));

    assert_eq!(admitted, Ok(true));
    assert_eq!(
        custody,
        Some((
            Custodian::Seat {
                seat: seat("agent", "bo"),
                principal: principal("bo"),
            },
            binding
        ))
    );
    assert_eq!(by_work, Ok(true));
    assert_eq!(
        worked,
        Some(Worked {
            hold: leased,
            at: Time(0),
            due: Some(Time(100)),
        })
    );
}

/// Of the bindings that cover a task's seat, its holder's act is made under the one taken of
/// exactly that seat, where its role matches by prefix as where it matches exactly, before a wider
/// one taken first.
///
/// Scenario: `review`, of two places, matches by prefix under a lease of 100 seconds that work
/// breaks; bo binds the prefix `a` as `agent/bo`, ana sends `x` to `review/a/x`, and bo then binds
/// `review/a/x` itself, which covers `review/a/x` and every seat under it; bo takes the task as
/// `agent/bo` at 0 (§2, an act at a seat that several holds cover; §3.1).
///
/// Expected behavior:
/// - the take is admitted, and keeps work under bo's binding of `review/a/x` at 0, next due at
///   100, and not under his binding of the prefix `a`.
#[test]
fn a_binding_taken_of_exactly_a_task_s_seat_holds_the_task_before_a_wider_one_taken_first() {
    let lease = Lease {
        silence: Time(100),
        breaks: Breaks::Work,
    };
    let two = Places {
        lower: 1,
        upper: Some(2),
    };
    let (mut world, wider) = prefixed_in(Some(lease), Some(two));
    let bound = world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Seat(Take {
            seat: seat("review", "a/x"),
            incarnation: None,
        })),
    );
    let exact = (bound.facts.iter())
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

    let came = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );

    let worked = match &came {
        Ok(Ok(verdict)) => verdict.worked.clone(),
        Ok(Err(_)) | Err(_) => None,
    };
    assert_ne!(exact, wider.id);
    assert_eq!(
        worked,
        Some(Worked {
            hold: exact,
            at: Time(0),
            due: Some(Time(100)),
        })
    );
}

/// The holds a seat holds, answered with one that another holds, are a fault of whoever answered;
/// answered with one that covers another seat, they hold no hold of the task's seat.
///
/// Scenario: bo, bound to the prefix `a` of `review`, takes the task sent to `review/a/x` as
/// `agent/bo`; the holds of `agent/bo` answer his binding held by `agent/ana` instead; and, apart,
/// his binding of the seat `review/b` (§2; §3.1). What varies is the binding answered.
///
/// Expected behavior:
/// - the first is the fault of a hold answered as a seat's that another holds;
/// - the second is no fault: the take is decided.
#[test]
fn a_binding_answered_that_is_not_the_seat_s_or_does_not_cover_the_task_s_seat_is_a_fault() {
    let decided = |changed: &dyn Fn(Live) -> Live| {
        let (world, _) = prefixed(None);
        let act = made(
            "bo",
            Some(seat("agent", "bo")),
            "t1",
            Stated::Take(Taking::Task(one())),
        );
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..16 {
            match decide::<Admit>(&act, world.now, &known) {
                Ok(Asked::Questions(questions)) => {
                    for question in &questions {
                        world.answer(question, &mut handed, &mut known);
                        if let Question::Held(key) = question
                            && let Some(holds) = known.get::<kind::Held>(key).cloned()
                        {
                            let holds = (holds.into_iter())
                                .map(|hold| match hold {
                                    Hold::Live(live) => Hold::Live(changed(live)),
                                    Hold::Ended(ended) => Hold::Ended(ended),
                                })
                                .collect();
                            known.put::<kind::Held>(key.clone(), holds);
                        }
                    }
                }
                Ok(Asked::Output(_) | Asked::NotBuilt(_) | Asked::Missed(_)) => return None,
                Err(fault) => return Some(fault),
            }
        }
        None
    };

    let another_holder = decided(&|live| Live {
        holder: Holder::Seat(seat("agent", "ana")),
        ..live
    });
    let another_seat = decided(&|live| Live {
        region: Region::Seat(seat("review", "b")),
        ..live
    });

    assert_eq!(
        another_holder,
        Some(Fault("a hold answered as a seat's that another holds"))
    );
    assert_eq!(another_seat, None);
}
