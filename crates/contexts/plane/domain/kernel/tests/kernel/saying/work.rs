// SPDX-License-Identifier: Apache-2.0
//! Work under a hold (§3.2): an act on a task admitted under the hold of its seat, a binding of a
//! seat that parties hold or the registration of an agent's seat, names that hold as its custody,
//! and is work under it whatever its role states of a lease; its verdict keeps it, and it starts
//! the silence of a lease that work breaks again. A refused act and a late completion keep none.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Canceling, Releasing, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Fact, Id, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::seats::{Breaks, Eligible, Hold, Lease, Worked};

use crate::saying::acts::{one, refusal};
use crate::saying::world::{Came, World};
use crate::talk::{declaration, name, seat};

/// Returns the owner's declaration of `review` under `lease`, no heartbeat keeping it alive.
fn review(lease: Option<Lease>) -> Stated {
    let mut review = declaration();
    review.keys = Some(false);
    review.eligible = Some(Eligible::Any);
    review.lease = lease;
    review.keepalive = Some(false);
    Stated::Rule(Rule::Role {
        name: name("review"),
        declaration: review,
    })
}

/// Returns the lease of `silence` seconds that `breaks` breaks.
const fn lease(silence: u64, breaks: Breaks) -> Lease {
    Lease {
        silence: Time(silence),
        breaks,
    }
}

/// Returns a world where `review` is declared under `lease`, bo and ana each register their own
/// agent's seat, bo binds `review/space` as `agent/bo`, and ana sends `x` there; with the id of
/// bo's binding.
fn held(lease: Option<Lease>) -> (World, Id) {
    let mut world = World::default();
    let agent = Stated::Rule(Rule::Role {
        name: name("agent"),
        declaration: declaration(),
    });
    world.must("owner", None, agent);
    world.must("owner", None, review(lease));
    let take = |at: &str, point: &str| {
        Stated::Take(Taking::Seat(Take {
            seat: seat(at, point),
            incarnation: None,
        }))
    };
    world.must("bo", None, take("agent", "bo"));
    world.must("ana", None, take("agent", "ana"));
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
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Seat(seat("review", "space")),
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

/// Returns ana's offer of the deadline 100 for the task.
fn offer() -> Stated {
    Stated::Amend(Amend {
        task: one(),
        deadline: Time(100),
    })
}

/// Returns bo's binding, what his take of the task sent to `review/space` came to, and then what
/// his report on it and his take of the earlier deadline ana offers came to, `review` declared
/// under `first` and declared again under `then` after the offer, all at 0.
fn under(first: Option<Lease>, then: Option<Lease>) -> (Id, Came, Came, Came) {
    let (mut world, binding) = held(first);
    let taken = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.act("ana", Some(seat("agent", "ana")), offer()).ok();
    if first != then {
        world.must("owner", None, review(then));
    }
    let reported = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );
    let amended = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Amendment(one())),
    );
    (binding, taken, reported, amended)
}

/// Returns the work that an admitted act's verdict keeps, and none for a refused act or a check not
/// built.
fn kept(came: &Came) -> Option<Worked> {
    match came {
        Ok(Ok(verdict)) => verdict.worked.clone(),
        Ok(Err(_)) | Err(_) => None,
    }
}

/// An act on a task held under a binding is work under it, whatever the binding's role states of a
/// lease, whether it lands the take or is its custodian's; under a lease that work breaks that has
/// run out by the act's time, the act records the binding's end first and is refused.
///
/// Scenario: bo binds `review/space` as `agent/bo`, and ana sends `x` there; bo takes the task,
/// ana offers an earlier deadline, and bo reports on the task and takes the offer, as `agent/bo`,
/// all at 0 (§3.2, work under a hold; §4.4; §7; §8.1, step 4). What varies is `review`'s lease:
/// one of 100 seconds that work breaks; none at the take and that one at the report, declared
/// between them; one of no silence that work breaks, which has run out by the act's time; none;
/// and one of no silence that presence breaks, bo's registration attending `agent/bo`.
///
/// Expected behavior:
/// - under a lease of 100 that work breaks, the take, which lands nobody's task, is admitted and
///   keeps work under bo's binding at 0, next due at 100;
/// - declared under no lease, the take keeps work with no due time; declared again under that
///   lease, the report by the task's custodian and his take of the offered deadline keep work at
///   0, next due at 100;
/// - under a lease of no silence that work breaks, the binding has run out by the take, which
///   records its end first and, no longer holding the task's seat, is refused `not_holder`;
/// - under no lease, the take, the report and the take of the offered deadline each keep work
///   with no due time, and under a lease of no silence that presence breaks, next due at 0.
#[test]
fn an_act_on_a_task_held_under_a_binding_is_work_under_it_whatever_its_lease() {
    let worked = |hold: &Id, due: Option<u64>| {
        Some(Worked {
            hold: hold.clone(),
            at: Time(0),
            due: due.map(Time),
        })
    };

    let (by_work, taken, ..) = under(
        Some(lease(100, Breaks::Work)),
        Some(lease(100, Breaks::Work)),
    );
    let (before, taken_before, reported_after, amended_after) =
        under(None, Some(lease(100, Breaks::Work)));
    let (_, run_out, ..) = under(Some(lease(0, Breaks::Work)), Some(lease(0, Breaks::Work)));
    let unleased = under(None, None);
    let present = under(
        Some(lease(0, Breaks::Presence)),
        Some(lease(0, Breaks::Presence)),
    );

    assert_eq!(kept(&taken), worked(&by_work, Some(100)));
    assert_eq!(kept(&taken_before), worked(&before, None));
    assert_eq!(kept(&reported_after), worked(&before, Some(100)));
    assert_eq!(kept(&amended_after), worked(&before, Some(100)));
    assert_eq!(run_out, Ok(Err(refusal("not_holder"))));
    for (binding, due, acts) in [
        (&unleased.0, None, [&unleased.1, &unleased.2, &unleased.3]),
        (&present.0, Some(0), [&present.1, &present.2, &present.3]),
    ] {
        for came in acts {
            assert_eq!(kept(came), worked(binding, due), "{came:?}");
        }
    }
}

/// Returns the world of [`held`] under a lease of 100 that work breaks, bo having taken the task at
/// 10, the clock at 50; with the id of bo's binding.
fn taken() -> (World, Id) {
    let (mut world, binding) = held(Some(lease(100, Breaks::Work)));
    world.now = Time(10);
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.now = Time(50);
    (world, binding)
}

/// Each act of a task's holder made under the binding that holds the task is work under it: an
/// answer, a completion report, a refuse, a release and a take of an amendment.
///
/// Scenario: `review` states a lease of 100 that work breaks; bo binds `review/space` as `agent/bo`,
/// ana sends `x` there, and bo takes the task at 10; at 50 bo answers it, reports its completion,
/// refuses it as declined, releases it, or takes the earlier deadline ana offered at 50 (§3.2, work
/// under a hold, any admitted act that names the hold as its custody; §4.4; §4.5; §7). What varies
/// is the act.
///
/// Expected behavior:
/// - each is admitted and keeps work under bo's binding at 50, next due at 150;
/// - after each, the work kept under the binding reads 50.
#[test]
fn each_act_of_a_task_s_holder_under_a_binding_is_work_under_it() {
    let acts = [
        Stated::Answer(Answering::Task(one())),
        Stated::Report(Report {
            task: one(),
            completion: true,
        }),
        Stated::Refuse(Refuse {
            task: one(),
            reason: Some(name("declined")),
        }),
        Stated::Release(Releasing::Task(one())),
        Stated::Take(Taking::Amendment(one())),
    ];
    for stated in acts {
        let (mut world, binding) = taken();
        if let Stated::Take(Taking::Amendment(_)) = stated {
            world.must("ana", Some(seat("agent", "ana")), offer());
        }
        let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());

        assert_eq!(
            kept(&came),
            Some(Worked {
                hold: binding.clone(),
                at: Time(50),
                due: Some(Time(150)),
            }),
            "{stated:?}: {came:?}"
        );
        assert_eq!(
            world.state.worked.get(&binding),
            Some(&Time(50)),
            "{stated:?}"
        );
    }
}

/// A refused act and a completion recorded as late keep no work under the binding that held the
/// task.
///
/// Scenario: as above, bo takes the task under his binding at 10; at 50 he refuses it for a reason
/// of no class; and, apart, ana cancels it at 50 and bo then reports its completion (§3.2, work is
/// an admitted act; §4.5, a completion after the end is late). What varies is the act.
///
/// Expected behavior:
/// - the refuse is refused `reason_class`, and the work kept under the binding still reads 10;
/// - the late completion is admitted, keeps no work, and the work kept still reads 10.
#[test]
fn a_refused_act_and_a_late_completion_keep_no_work() {
    let (mut refusing, binding) = taken();
    let refused = refusing.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Refuse(Refuse {
            task: one(),
            reason: Some(name("bored")),
        }),
    );
    let (mut late, _) = taken();
    late.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Cancel(Canceling::Task(one())),
    );
    let completed = late.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Report(Report {
            task: one(),
            completion: true,
        }),
    );

    assert_eq!(refused, Ok(Err(refusal("reason_class"))));
    assert_eq!(refusing.state.worked.get(&binding), Some(&Time(10)));
    assert!(matches!(completed, Ok(Ok(_))), "{completed:?}");
    assert_eq!(kept(&completed), None);
    assert_eq!(late.state.worked.get(&binding), Some(&Time(10)));
}

/// Returns a world where `agent` states a lease of 100 that work breaks, and no heartbeat keeps it
/// alive; ana and bo register their own agent's seats at 0, ana sends `x` to `agent/bo`, and bo
/// takes the task at 10; with the id of bo's registration.
fn registered() -> (World, Id) {
    let mut world = World::default();
    let mut leased = declaration();
    leased.lease = Some(lease(100, Breaks::Work));
    leased.keepalive = Some(false);
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: leased,
        }),
    );
    let take = |point: &str| {
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", point),
            incarnation: None,
        }))
    };
    let taken = world.must("bo", None, take("bo"));
    let registration = taken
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
    world.must("ana", None, take("ana"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Seat(seat("agent", "bo")),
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
    world.now = Time(10);
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    (world, registration)
}

/// An entry as these tests read it: its act, what it states bare, its outcome and its effects.
type Recorded = (Act, Vec<Said>, Outcome, Vec<Effect>);

/// Returns what bo's report on work on the task, as `agent/bo` at `at`, came to, and each entry it
/// recorded.
fn reported(world: &mut World, at: u64) -> (Came, Vec<Recorded>) {
    world.now = Time(at);
    let before = world.state.entries.len();
    let came = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );
    let recorded = world
        .state
        .entries
        .iter()
        .skip(before)
        .map(|entry| {
            (
                entry.act,
                entry.declared.said.clone(),
                entry.outcome,
                entry.effects.clone(),
            )
        })
        .collect();
    (came, recorded)
}

/// A report on work under a registration whose lease work breaks keeps the work under it, and the
/// registration's end falls due a silence after that report.
///
/// Scenario: `agent` states a lease of 100 that work breaks, and no heartbeat keeps it alive; ana
/// and bo register their own agent's seats at 0, and ana sends `x` to `agent/bo`; bo takes the task
/// at 10 and reports on work on it at 60, as `agent/bo`, under his registration; then he reports
/// on it again at 155, and, apart, at 165 (§3.2, work under a hold, the custody of a task at an
/// agent's seat held under its registration; §8.1, step 4). What varies is the time of the last
/// report.
///
/// Expected behavior:
/// - the report at 60 keeps work under bo's registration at 60, next due at 160;
/// - at 155 the report is admitted, with nothing recorded before its entry;
/// - at 165 the report records first the plane's `end` of bo's registration, `lapsed`, due at 160,
///   and is refused `not_holder`.
#[test]
fn a_report_on_work_under_a_registration_keeps_the_work_and_its_end_falls_due_after_it() {
    let (mut world, registration) = registered();
    let (at_sixty, _) = reported(&mut world, 60);

    let (in_time, before_it) = reported(&mut world.clone(), 155);
    let (late, ended_first) = reported(&mut world.clone(), 165);

    assert_eq!(
        kept(&at_sixty),
        Some(Worked {
            hold: registration.clone(),
            at: Time(60),
            due: Some(Time(160)),
        })
    );
    assert!(matches!(in_time, Ok(Ok(_))), "{in_time:?}");
    assert_eq!(
        before_it.iter().map(|(act, ..)| *act).collect::<Vec<_>>(),
        vec![Act::Report]
    );
    assert_eq!(
        ended_first.first(),
        Some(&(
            Act::Reaction(Reaction::End),
            vec![Said::Name(name("lapsed"))],
            Outcome::Applied { due: Time(160) },
            vec![Effect::from(registration)],
        ))
    );
    assert_eq!(late, Ok(Err(refusal("not_holder"))));
}
