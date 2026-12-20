// SPDX-License-Identifier: Apache-2.0
//! One copy each (§4.7, P1): a principal holds, or has held to its end, at most one copy of what
//! was said at one seat, however its take lands, decided by admission over a space that answers
//! from its own state, and held as a table over the ways a custody stands.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Canceling, Releasing, Stated, Taking};
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::saying::{copies, custody, ending};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::seats::{Places, Seat};
use munus_kernel::shape::task::{By, Canceled, Changed, Ending, Reason, Task};

use crate::saying::acts::{AGENTS, by, refusal};
use crate::saying::world::World;
use crate::talk::{declaration, kinds, name, principal, seat};

/// The seat that parties hold, of two places.
fn review() -> Seat {
    seat("review", "space")
}

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// cy's send of `x` to `to` in two copies.
fn two(to: &Seat) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(to.clone()),
        content: Digest("x".to_owned()),
        deadline: None,
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies: 2,
        set: None,
        wake: false,
        plan: false,
    })
}

/// A space where ana binds `review/space`, a seat of two places, as `agent/ana` and as a second
/// agent's seat she registers, `agent/ana2`, and cy has sent `x` there in two copies, `task-1`
/// and `task-2`.
fn pooled() -> World {
    let mut world = World::new(&AGENTS, &["ana"]);
    let ana2 = seat("agent", "ana2");
    let take = |at: Seat| {
        Stated::Take(Taking::Seat(Take {
            seat: at,
            incarnation: None,
        }))
    };
    world.must("ana", None, take(ana2.clone()));
    world.must("ana", Some(ana2), take(review()));
    world.must("cy", Some(seat("agent", "cy")), two(&review()));
    world
}

/// An act by ana as `agent/ana2`.
fn as_ana2(world: &mut World, stated: Stated) -> crate::saying::world::Came {
    world.act("ana", Some(seat("agent", "ana2")), stated)
}

/// One principal takes one copy at a seat, however its take lands, and the checks before it come
/// first.
///
/// Scenario: in a space where ana binds `review/space` as two agents' seats and cy sent two copies
/// there, ana takes `task-1` as `agent/ana`; then, as `agent/ana2`, she takes `task-2`, reports on
/// its work, says `x` about it to cy, and answers it, each of which would land a take of it (§4.4,
/// §4.7, §8.4, rule 3); di, who binds nothing, takes it; then cy cancels it and ana takes it as
/// `agent/ana2` (§8.1, which refusal).
///
/// Expected behavior:
/// - ana's take of `task-1` is admitted;
/// - each act of ana's as `agent/ana2` on `task-2` is refused `one_copy_each`, and `task-2` stays
///   waiting;
/// - di's take is refused `not_holder`, and the take of the canceled copy `closed`, each a check
///   before one copy each.
#[test]
fn one_principal_takes_one_copy_however_its_take_lands() {
    let mut world = pooled();
    let mut said = two(&seat("agent", "cy"));
    if let Stated::Send(send) = &mut said {
        send.about = Some(Topic::Fact(id("task-2")));
        send.copies = 1;
    }
    let report = Stated::Report(Report {
        task: id("task-2"),
        completion: false,
    });

    let first = by(&mut world, "ana", Stated::Take(Taking::Task(id("task-1"))));
    let landing = [
        as_ana2(&mut world, Stated::Take(Taking::Task(id("task-2")))),
        as_ana2(&mut world, report),
        as_ana2(&mut world, said),
        as_ana2(&mut world, Stated::Answer(Answering::Task(id("task-2")))),
    ];
    let waiting = world.task(&id("task-2")).cloned();
    let stranger = by(&mut world, "di", Stated::Take(Taking::Task(id("task-2"))));
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Cancel(Canceling::Task(id("task-2"))),
    );
    let closed = as_ana2(&mut world, Stated::Take(Taking::Task(id("task-2"))));

    assert!(matches!(first, Ok(Ok(_))));
    for came in landing {
        assert_eq!(came, Ok(Err(refusal("one_copy_each"))));
    }
    assert!(matches!(waiting, Some(Task::Waiting(_))));
    assert_eq!(stranger, Ok(Err(refusal("not_holder"))));
    assert_eq!(closed, Ok(Err(refusal("closed"))));
}

/// A take of a copy that nobody holds names the copies of its message in its first half, once the
/// copy is known.
///
/// Scenario: in a space where ana binds `review/space` as two agents' seats and cy sent two copies
/// there, the rounds of ana's take of `task-1` as `agent/ana`, which nobody holds (§4.7; the
/// kernel's two halves).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Task`
///   and `Revision`, then `Copies` with the reads of the holds of the task's seat, `Role` and
///   `Held`, the holds `agent/ana` holds, and `Measure`, the count of tasks gated at the task's
///   seat, where the take frees a place; and last `Hands`, the hands at the door of the hold the
///   take is made under, where a hand of the task it takes would end, beside `Holders`, the holds
///   of the task's seat, at whose door its entry would leave the door's queue (§8.4, rule 4).
#[test]
fn a_take_of_a_copy_nobody_holds_names_its_message_s_copies_in_its_first_half() {
    let world = pooled();

    let rounds = world.rounds(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Task(id("task-1"))),
    );

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Task Revision",
            "Copies Role Held Measure",
            "Holders Hands"
        ]
    );
}

/// A copy its principal released frees it to take another; one it held to its end, completed or
/// refused, does not.
///
/// Scenario: three spaces where ana binds `review/space` as two agents' seats and cy sent two
/// copies there; in each ana takes `task-1` as `agent/ana`, and then releases it, completes it by a
/// report, or refuses it; then she takes `task-2` as `agent/ana2` (§4.4, §4.5, §4.7).
///
/// Expected behavior:
/// - after the release, her take of `task-2` is admitted;
/// - after the completion and after the refusal, it is refused `one_copy_each`.
#[test]
fn a_copy_released_frees_its_principal_and_one_held_to_its_end_does_not() {
    let ends = [
        (Stated::Release(Releasing::Task(id("task-1"))), true),
        (
            Stated::Report(Report {
                task: id("task-1"),
                completion: true,
            }),
            false,
        ),
        (
            Stated::Refuse(Refuse {
                task: id("task-1"),
                reason: None,
            }),
            false,
        ),
    ];

    for (end, frees) in ends {
        let mut world = pooled();
        world.must(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Take(Taking::Task(id("task-1"))),
        );
        world.must("ana", Some(seat("agent", "ana")), end.clone());
        let second = as_ana2(&mut world, Stated::Take(Taking::Task(id("task-2"))));

        if frees {
            assert!(matches!(second, Ok(Ok(_))), "{end:?}: {second:?}");
        } else {
            assert_eq!(second, Ok(Err(refusal("one_copy_each"))), "{end:?}");
        }
    }
}

/// A refusal that lands its take is held to one copy each as any act that lands one, at an agent's
/// seat too.
///
/// Scenario: the owner declares `pool`, an agent's role of two places; ana registers `pool/x`; cy
/// sends two copies there; ana takes `task-1` and refuses `task-2`, an act that lands its take
/// first (§4.5, §4.7, §8.4, rule 3). The text holds a take to the rule however it lands; the model
/// lands a refusal's take without it.
///
/// Expected behavior:
/// - the refusal is refused `one_copy_each`, and `task-2` stays waiting.
#[test]
fn a_refusal_that_lands_its_take_at_an_agent_s_seat_meets_one_copy_each() {
    let mut world = World::new(&AGENTS, &[]);
    let mut pool = declaration();
    pool.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let rule = Rule::Role {
        name: name("pool"),
        declaration: pool,
    };
    world.must("owner", None, Stated::Rule(rule));
    let at = seat("pool", "x");
    let take = Take {
        seat: at.clone(),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    world.must("cy", Some(seat("agent", "cy")), two(&at));
    world.must(
        "ana",
        Some(at.clone()),
        Stated::Take(Taking::Task(id("task-1"))),
    );

    let refused = world.act(
        "ana",
        Some(at),
        Stated::Refuse(Refuse {
            task: id("task-2"),
            reason: None,
        }),
    );

    assert_eq!(refused, Ok(Err(refusal("one_copy_each"))));
    assert!(matches!(world.task(&id("task-2")), Some(Task::Waiting(_))));
}

/// P1's clause of one copy each: a principal holds another copy exactly where it holds one now or
/// held one to the task's end.
///
/// Scenario: a space where ana binds `review/space` as two agents' seats, cy sent two copies there,
/// and ana took `task-1` as `agent/ana`; the table puts `task-1` beside `task-2`, waiting, in each
/// way its custody can stand: held now; given back by a release, a transfer, a return and a
/// take-back; ended while held, completed or refused; and ended while nobody held it; and, held
/// now, at another seat or as the copy of another message (§4.4, §4.7, P1). What varies is how
/// `task-1` stands, and the principal asked about, ana or bo.
///
/// Expected behavior:
/// - ana holds another copy than `task-2` exactly where `task-1`, a copy of the same message at
///   the same seat, is held now or was held to its end, and bo never does;
/// - a copy is never another copy of itself.
#[test]
fn p1_one_copy_each_counts_a_custody_held_now_or_held_to_the_task_s_end() {
    let mut world = pooled();
    let unheld = world.task(&id("task-1")).cloned().unwrap();
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    let held = world.task(&id("task-1")).cloned().unwrap();
    let waiting = world.task(&id("task-2")).cloned().unwrap();
    let now = Time(5);
    let back = |changed| custody::back(held.clone(), changed, now).unwrap();
    let ended = |how| ending::closed(held.clone(), how, now).unwrap();
    let moved = |to: Option<Seat>, message: Option<Id>| match held.clone() {
        Task::Working(mut working) => {
            working.to = to.unwrap_or(working.to);
            working.message = message.unwrap_or(working.message);
            Task::Working(working)
        }
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Closed(_) => {
            panic!("no copy held")
        }
    };
    let rows = [
        ("held now", held.clone(), true),
        ("released", back(Changed::Released), false),
        ("transferred", back(Changed::Transferred), false),
        ("returned", back(Changed::Returned), false),
        ("taken back", back(Changed::TakenBack), false),
        ("completed", ended(Ending::Completed(By::Report)), true),
        ("refused", ended(Ending::Refused(Reason::Declined)), true),
        (
            "canceled unheld",
            ending::closed(unheld, Ending::Canceled(Canceled::Party), now).unwrap(),
            false,
        ),
        (
            "at another seat",
            moved(Some(seat("review", "other")), None),
            false,
        ),
        (
            "of another message",
            moved(None, Some(id("message-9"))),
            false,
        ),
    ];

    for (how, first, holds) in rows {
        let both = [first, waiting.clone()];
        assert_eq!(
            copies::held_another(&both, &waiting, &principal("ana")),
            holds,
            "{how}"
        );
        assert!(
            !copies::held_another(&both, &waiting, &principal("bo")),
            "{how}"
        );
    }
    assert!(!copies::held_another(
        std::slice::from_ref(&held),
        &held,
        &principal("ana")
    ));
}
