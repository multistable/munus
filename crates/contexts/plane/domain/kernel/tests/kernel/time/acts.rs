// SPDX-License-Identifier: Apache-2.0
//! What an act records first of what fell due on the facts it names (§8.1, step 4), in the order
//! §8.2 gives, and what it, a signal and a read take as it stands; an attend's many tasks in
//! `attend`.

mod attend;

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Assigned, Canceling, Stated, Taking, Witnessed};
use munus_kernel::admit::pull::Fetch;
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::task::{self, Position};
use munus_kernel::saying::turn::Pull;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Amount, Digest, Effect, Entry, Id, Meter, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::seats::{Breaks, Lease, Seat};
use munus_kernel::shape::task::{Ending, Task};
use munus_kernel::shape::turn::Item;

use crate::saying::acts::{AGENTS, bare, one, send};
use crate::saying::world::{Came, World};
use crate::talk::{declaration, name, seat};

/// Returns a space in which ana sent bo `task-1`, with a deadline of 5 and a budget of 10 on
/// `money`, and `task-2` with a deadline of 5.
fn due_at_five() -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    for (budget, said) in [(vec![(money(), Amount(10))], "x"), (Vec::new(), "y")] {
        let mut stated = send(&seat("agent", "bo"), budget);
        stated.deadline = Some(Time(5));
        stated.content = Digest(said.to_owned());
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    }
    world
}

/// Returns `world` once bo took `task-1`.
fn taken(mut world: World) -> World {
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world
}

/// Returns `world` as it is.
const fn kept(world: World) -> World {
    world
}

/// One case of the test of each act: what comes before it, who makes it, as which seat, and what it states.
type Case = (fn(World) -> World, &'static str, Option<Seat>, Stated);

/// The meter `money`.
fn money() -> Meter {
    Meter(name("money"))
}

/// Each `end` the plane recorded, as its word, when it was due, when it was recorded and what it
/// names.
fn ends(world: &World) -> Vec<(Said, Outcome, Time, Vec<Effect>)> {
    world
        .state
        .entries
        .iter()
        .filter(|entry| entry.act == Act::Reaction(Reaction::End))
        .map(|entry: &Entry| {
            (
                entry.declared.said[0].clone(),
                entry.outcome,
                entry.time,
                entry.effects.clone(),
            )
        })
        .collect()
}

/// The plane's end of `task-1` at its deadline of 5, recorded at 6.
fn expired_at_six() -> (Said, Outcome, Time, Vec<Effect>) {
    (
        bare("expired"),
        Outcome::Applied { due: Time(5) },
        Time(6),
        vec![Effect::from(one())],
    )
}

/// Each act on a task admitted past its deadline records first the end of the task it names, and
/// each refused records nothing: a refused act commits only what fell due on its author's own
/// facts, and the task's end is the plane's own step.
///
/// Scenario: ana sent bo `task-1` with a deadline of 5; at 6 one act names it (§5; §8.1, step 4;
/// "Whose before what"): bo's take of it; and, bo having taken it at 0, his answer, his completion
/// report, his report on work, his release, his refuse and his cost of 3 on `money`; ana's cancel
/// and her amend to 100; the owner's redrive. What varies is the act.
///
/// Expected behavior:
/// - each is decided, and none stops as not built;
/// - the answer, the completion report and the cost are admitted, and each records first the
///   plane's one `end`, of `task-1`, `expired`, due at 5 and recorded at 6, before the act's own
///   entry; `task-1` is closed `expired` at 5, its ending the last thing served to ana's head, its
///   budget no longer open; and the ledger's revisions run on one by one;
/// - every other act is refused, and records nothing: `task-1` has not closed.
#[test]
fn each_act_on_a_task_admitted_past_its_deadline_records_first_its_end_and_one_refused_nothing() {
    let bo = || Some(seat("agent", "bo"));
    let ana = || Some(seat("agent", "ana"));
    let report = |completion| {
        Stated::Report(Report {
            task: one(),
            completion,
        })
    };
    let cases: [Case; 11] = [
        (kept, "bo", bo(), Stated::Take(Taking::Task(one()))),
        (taken, "bo", bo(), Stated::Answer(Answering::Task(one()))),
        (taken, "bo", bo(), report(true)),
        (taken, "bo", bo(), report(false)),
        (
            taken,
            "bo",
            bo(),
            Stated::Release(munus_kernel::acts::Releasing::Task(one())),
        ),
        (
            taken,
            "bo",
            bo(),
            Stated::Refuse(Refuse {
                task: one(),
                reason: None,
            }),
        ),
        (
            taken,
            "bo",
            bo(),
            Stated::Witness(Witnessed::Cost(Cost {
                task: one(),
                meter: money(),
                amount: Amount(3),
            })),
        ),
        (kept, "ana", ana(), Stated::Cancel(Canceling::Task(one()))),
        (
            kept,
            "ana",
            ana(),
            Stated::Amend(Amend {
                task: one(),
                deadline: Time(100),
            }),
        ),
        (kept, "owner", None, Stated::Assign(Assigned::Task(one()))),
        (taken, "owner", None, Stated::Assign(Assigned::Task(one()))),
    ];

    for (before_it, who, at, stated) in cases {
        let mut world = before_it(due_at_five());
        world.now = Time(6);
        let before = world.state.entries.len();
        let came = world.act(who, at, stated.clone());

        let admits = matches!(
            stated,
            Stated::Answer(_)
                | Stated::Witness(_)
                | Stated::Report(Report {
                    completion: true,
                    ..
                })
        );
        assert_eq!(matches!(came, Ok(Ok(_))), admits, "{stated:?}: {came:?}");
        if admits {
            expired_first(&world, before, &stated);
        } else {
            assert!(matches!(came, Ok(Err(_))), "{stated:?}: {came:?}");
            assert_eq!(world.state.entries.len(), before, "{stated:?}");
            assert!(
                !matches!(world.task(&one()), Some(Task::Closed(_))),
                "{stated:?}"
            );
        }
    }
}

/// Holds what each act of the test above leaves: the one `end`, of `task-1` at 5, recorded at 6 and
/// first of the entries after `before`; `task-1` closed, its ending served to ana, its budget no
/// longer open; and the revisions running on one by one.
fn expired_first(world: &World, before: usize, stated: &Stated) {
    assert_eq!(ends(world), vec![expired_at_six()], "{stated:?}");
    assert_eq!(
        world.state.entries[before].act,
        Act::Reaction(Reaction::End),
        "{stated:?}"
    );
    assert!(
        matches!(world.task(&one()), Some(Task::Closed(closed))
            if closed.ending == Ending::Expired && closed.ended == Time(5)),
        "{stated:?}"
    );
    assert_eq!(
        world
            .state
            .heads
            .get(&seat("agent", "ana"))
            .and_then(|served| served.last())
            .map(|served| (served.word, served.fact.clone())),
        Some((Item::Ending, one())),
        "{stated:?}"
    );
    assert!(
        world
            .state
            .budgets
            .get(&(one(), money()))
            .is_some_and(|carried| !carried.open),
        "{stated:?}"
    );
    assert_eq!(
        revisions(world),
        (1..=revisions(world).len() as u64).collect::<Vec<_>>(),
        "{stated:?}"
    );
}

/// Each entry's revision, in the order of the ledger.
fn revisions(world: &World) -> Vec<u64> {
    world
        .state
        .entries
        .iter()
        .map(|entry| entry.revision.0)
        .collect()
}

/// An act whose author's registration has lapsed by its time is refused, with that lapse, its own
/// fact, recorded, and not the end of a task it names, which is what it acts on.
///
/// Scenario: `agent` states a lease of 3 that work breaks; ana sent bo `task-1` and `task-2`,
/// each with a deadline of 5, and bo took `task-1` and pulled it in turn `u`; at 6 ana cancels
/// `task-2`, sends bo `z`, or declares the role `desk`, and bo records a cost of 3 on `task-1`, or
/// attends turn `u` (§8.1, steps 3 and 4: every act, whatever it is; §8.2). What varies is the act.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - each records the end of its author's registration, `lapsed`, alone: the cancel and the cost
///   record nothing of the task they name, past its deadline (§8.1, "Whose before what");
/// - the ledger's revisions run on one by one.
#[test]
fn an_act_whose_author_s_registration_lapsed_is_refused_after_the_lapse() {
    let cancel = Stated::Cancel(Canceling::Task(Id("task-2".to_owned())));
    let mut sent = send(&seat("agent", "bo"), Vec::new());
    sent.content = Digest("z".to_owned());
    let cost = Stated::Witness(Witnessed::Cost(Cost {
        task: one(),
        meter: money(),
        amount: Amount(3),
    }));
    let declare = Stated::Rule(Rule::Role {
        name: name("desk"),
        declaration: declaration(),
    });
    let cases = [
        ("ana", cancel, vec![bare("lapsed")]),
        ("ana", Stated::Send(sent), vec![bare("lapsed")]),
        ("ana", declare, vec![bare("lapsed")]),
        ("bo", cost, vec![bare("lapsed")]),
        ("bo", Stated::Attend(name("u")), vec![bare("lapsed")]),
    ];

    for (who, stated, recorded) in cases {
        let mut world = taken(due_at_five());
        world.pull("bo", &seat("agent", "bo"), "u", &[&one()]);
        if let Some(role) = world.state.roles.get_mut(&name("agent")) {
            role.lease = Some(Lease {
                silence: Time(3),
                breaks: Breaks::Work,
            });
        }
        world.now = Time(6);
        let before = world.state.entries.len();

        let came = world.act(who, Some(seat("agent", who)), stated.clone());

        assert!(
            matches!(&came, Ok(Err(refusal)) if refusal.code == name("not_holder")),
            "{stated:?}: {came:?}"
        );
        assert_eq!(
            world.state.entries[before..]
                .iter()
                .map(|entry| entry.declared.said[0].clone())
                .collect::<Vec<_>>(),
            recorded,
            "{stated:?}"
        );
        assert_eq!(
            revisions(&world),
            (1..=revisions(&world).len() as u64).collect::<Vec<_>>(),
            "{stated:?}"
        );
    }
}

/// An act on a task whose binding's lease ran out by its time, at that instant or after, is no
/// custodian's: the binding it is made under is a link of its chain, so its end is recorded first,
/// its author's own fact, and the act is refused.
///
/// Scenario: `review` states a lease of 100 that work breaks, and bo's seat binds `review/space` at
/// 0; ana sends `x` there, which bo takes as `agent/bo` at 0, and she amends it to a deadline of
/// 900, an offer. At 100, then at 150, with nothing brought up to date since, bo answers it,
/// reports its completion, refuses it, releases it, and takes the amendment, each as `agent/bo`
/// (§2: each link must be live when the act is admitted; §3.2; §8.1, step 4). What varies is the
/// act and its time.
///
/// Expected behavior:
/// - the take of the amendment is refused `no_offer`, and every other act `not_custodian`;
/// - each records the end of bo's binding, `lapsed`, alone.
#[test]
fn an_act_on_a_task_whose_binding_lapsed_on_its_way_is_refused_after_the_lapse() {
    let acts = [
        (Stated::Answer(Answering::Task(one())), "not_custodian"),
        (
            Stated::Report(Report {
                task: one(),
                completion: true,
            }),
            "not_custodian",
        ),
        (
            Stated::Refuse(Refuse {
                task: one(),
                reason: None,
            }),
            "not_custodian",
        ),
        (
            Stated::Release(munus_kernel::acts::Releasing::Task(one())),
            "not_custodian",
        ),
        (Stated::Take(Taking::Amendment(one())), "no_offer"),
    ];

    for at in [100, 150] {
        for (stated, code) in acts.clone() {
            let mut world = World::new(&AGENTS, &["bo"]);
            if let Some(role) = world.state.roles.get_mut(&name("review")) {
                role.lease = Some(Lease {
                    silence: Time(100),
                    breaks: Breaks::Work,
                });
            }
            world.must(
                "ana",
                Some(seat("agent", "ana")),
                Stated::Send(send(&seat("review", "space"), Vec::new())),
            );
            world.must(
                "bo",
                Some(seat("agent", "bo")),
                Stated::Take(Taking::Task(one())),
            );
            world.must(
                "ana",
                Some(seat("agent", "ana")),
                Stated::Amend(Amend {
                    task: one(),
                    deadline: Time(900),
                }),
            );
            world.now = Time(at);
            let before = world.state.entries.len();

            let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());

            assert!(
                matches!(&came, Ok(Err(refusal)) if refusal.code == name(code)),
                "{at} {stated:?}: {came:?}"
            );
            assert_eq!(
                world.state.entries[before..]
                    .iter()
                    .map(|entry| entry.declared.said[0].clone())
                    .collect::<Vec<_>>(),
                vec![bare("lapsed")],
                "{at} {stated:?}"
            );
        }
    }
}

/// An act brings up to date what it names and nothing else: a task it does not name is read as it
/// stands, past its deadline.
///
/// Scenario: ana sent bo `task-1` and `task-2`, each with a deadline of 5; at 6 bo answers
/// `task-2`, which he never took, as the seat it is at (§4.5: an answer after the end by a party
/// that holds its seat is late; §8.1, step 4: what falls due elsewhere is the courier's).
///
/// Expected behavior:
/// - the answer is admitted, late, after the plane's one `end`, of `task-2`;
/// - `task-1` still waits with the plane.
#[test]
fn an_act_brings_up_to_date_what_it_names_and_nothing_else() {
    let mut world = due_at_five();
    world.now = Time(6);
    let two = Id("task-2".to_owned());

    let came = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Answer(Answering::Task(two.clone())),
    );

    assert!(matches!(&came, Ok(Ok(_))), "{came:?}");
    assert_eq!(
        ends(&world)
            .into_iter()
            .map(|(_, _, _, effects)| effects)
            .collect::<Vec<_>>(),
        vec![vec![Effect::from(two)]]
    );
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(Position::Waiting)
    );
}

/// At one instant the lapse of the author's registration and its task's deadline both come, and
/// the act, refused, records the lapse alone: the task comes back with the plane, its deadline
/// left to the plane's own step.
///
/// Scenario: `agent` states a lease of 5 that work breaks; bo took `task-1`, whose deadline is 5,
/// at 0; at 5, when both have come, he reports on it (§8.1, step 4, and "Whose before what": a
/// refused act commits only what fell due on its author's own facts; §3.3, rule 5).
///
/// Expected behavior:
/// - the report is refused `not_holder`;
/// - the plane's one `end` is of bo's registration, `lapsed`, due at 5;
/// - `task-1` is back with the plane at its seat, and has not closed;
/// - the ledger's revisions run on one by one.
#[test]
fn a_refused_act_records_its_author_s_lapse_and_not_its_task_s_deadline_at_the_same_instant() {
    let mut world = taken(due_at_five());
    if let Some(role) = world.state.roles.get_mut(&name("agent")) {
        role.lease = Some(Lease {
            silence: Time(5),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(5);

    let came = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Report(Report {
            task: one(),
            completion: false,
        }),
    );

    assert!(
        matches!(&came, Ok(Err(refusal)) if refusal.code == name("not_holder")),
        "{came:?}"
    );
    assert_eq!(
        ends(&world)
            .into_iter()
            .map(|(said, outcome, _, _)| (said, outcome))
            .collect::<Vec<_>>(),
        vec![(bare("lapsed"), Outcome::Applied { due: Time(5) })]
    );
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(Position::Waiting)
    );
    assert_eq!(
        revisions(&world),
        (1..=revisions(&world).len() as u64).collect::<Vec<_>>()
    );
}

/// An expiry moves the budget its task carries, and a cost recorded after it in the same step
/// counts against the budget as the expiry left it.
///
/// Scenario: ana sent bo `task-1` with a budget of 10 on `money` and a deadline of 5; bo took it;
/// at 6 he records a cost of 3 on it (§1.5; §8.1, step 4).
///
/// Expected behavior:
/// - the cost is admitted after the plane's `end` of `task-1`;
/// - `task-1`'s budget is no longer open, and has 3 used under it.
#[test]
fn a_cost_after_an_expiry_counts_against_the_budget_as_the_expiry_left_it() {
    let mut world = taken(due_at_five());
    world.now = Time(6);

    let came: Came = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Witness(Witnessed::Cost(Cost {
            task: one(),
            meter: money(),
            amount: Amount(3),
        })),
    );

    assert!(matches!(came, Ok(Ok(_))), "{came:?}");
    assert_eq!(ends(&world), vec![expired_at_six()]);
    let kept = world.state.budgets.get(&(one(), money()));
    assert_eq!(
        kept.map(|carried| (carried.open, carried.used)),
        Some((false, Amount(3)))
    );
}

/// An attend names the tasks it completes, so what is due on them is recorded first: a task its
/// turn showed that is past its deadline has ended `expired` before the attend, which does not
/// complete it, as it would not had the courier passed first.
///
/// Scenario: ana sent bo `task-1` with a deadline of 5, which bo took, pulled in the turn `u` at 0
/// and showed; at 6, with nothing brought up to date since, bo attends `u` as `agent/bo` (§7:
/// `attend`; §8.1, step 4).
///
/// Expected behavior:
/// - the attend is admitted, and records first the plane's one `end`, of `task-1`, `expired`, due
///   at 5 and recorded at 6, then its own entry;
/// - `task-1` is closed `expired` at 5, and no `end` completes it.
#[test]
fn an_attend_records_first_the_end_of_a_task_its_turn_showed_past_its_deadline() {
    let mut world = taken(due_at_five());
    let bo = seat("agent", "bo");
    world.pull("bo", &bo, "u", &[&one()]);
    world.show(&[&one()]);
    world.now = Time(6);
    let before = world.state.entries.len();

    let came = world.act("bo", Some(bo), Stated::Attend(name("u")));

    assert!(matches!(came, Ok(Ok(_))), "{came:?}");
    assert_eq!(ends(&world), vec![expired_at_six()]);
    assert_eq!(
        world.state.entries[before..]
            .iter()
            .map(|entry| entry.act)
            .collect::<Vec<_>>(),
        vec![Act::Reaction(Reaction::End), Act::Attend]
    );
    assert!(matches!(world.task(&one()), Some(Task::Closed(closed))
        if closed.ending == Ending::Expired && closed.ended == Time(5)));
}

/// A signal brings nothing up to date: a pull reads a task past its deadline as it stands.
///
/// Scenario: bo took `task-1`, whose deadline is 5; at 6 he pulls it in the turn `u` (§1.3; §4.6;
/// §8.2: what falls due with no act is the courier's).
///
/// Expected behavior:
/// - the pull is heard, and nothing falls due on its way;
/// - `task-1` is still in bo's hand, and the plane recorded no `end`.
#[test]
fn a_pull_reads_a_task_past_its_deadline_as_it_stands() {
    let mut world = taken(due_at_five());
    world.now = Time(6);
    let pull = Pull {
        credential: Credential("bo".to_owned()),
        seat: seat("agent", "bo"),
        at: seat("agent", "bo"),
        turn: name("u"),
        fetch: vec![one()],
    };

    let heard = world.signal::<Fetch>(&pull);

    let heard: Result<_, NotBuilt> = heard.map(|heard| (heard.kept.is_ok(), heard.due.len()));
    assert_eq!(heard, Ok((true, 0)));
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(Position::Taken)
    );
    assert_eq!(ends(&world), Vec::new());
}
