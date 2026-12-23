// SPDX-License-Identifier: Apache-2.0
//! Who sees a task because it may assign it again once it is set aside (§4.5, §8.3, §12): the
//! scope's owner, and the declarer of the role of the task's seat, see it as any seat they act as.
//! This holds on every path that asks sight: an answer of a set of its copies, a message about the
//! task or the set, and an `assign`. An `assign` also brings every hold of the seat it is made as
//! up to date first, whoever makes it and whatever its id names, so a hold past its lease lets
//! nothing be seen, and its end is recorded.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Assigned, Stated, Taking};
use munus_kernel::saying::ask::Answer;
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::{Breaks, Eligible, Lease};

use crate::saying::acts::{AGENTS, bare, one, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{declaration, name, seat};

/// The code of `came`'s refusal; `admitted` where it was admitted or gated; none where it is not
/// built.
fn code(came: &Came) -> Option<String> {
    match came {
        Ok(Ok(_)) => Some("admitted".to_owned()),
        Ok(Err(refusal)) => Some(refusal.code.0.clone()),
        Err(_) => None,
    }
}

/// What the entries appended since `before` said first, in order.
fn said_since(world: &World, before: usize) -> Vec<munus_kernel::shape::envelope::Said> {
    world.state.entries[before..]
        .iter()
        .map(|entry| entry.declared.said[0].clone())
        .collect()
}

/// A take of the seat `role/point`.
fn taking(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// The id of the first fact of `world` that `fact` matches.
fn found(world: &World, fact: fn(&Fact) -> bool) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, each)| fact(each).then(|| id.clone()))
        .expect("the fact")
}

/// A space of ana, bo, cy, di and ed, each at its own agent's seat, and the owner at
/// `agent/owner`. di, as `agent/di`, declared `bench`, which bo binds at `bench/one`. ana sent `x`
/// to `bench/one`, opening `task-1`, then `either of you` to the selection of `bench/one` and
/// `agent/cy` under the line `one`. Returns the space and the selection's set.
fn benched() -> (World, Id) {
    let mut world = World::new(&["ana", "bo", "cy", "di", "ed"], &[]);
    world.must("owner", None, taking("agent", "owner"));
    let bench = Rule::Role {
        name: name("bench"),
        declaration: munus_kernel::seats::declare::Declaration {
            keys: Some(false),
            eligible: Some(Eligible::Any),
            ..declaration()
        },
    };
    world.must("di", Some(seat("agent", "di")), Stated::Rule(bench));
    world.must("bo", Some(seat("agent", "bo")), taking("bench", "one"));
    let ana = Some(seat("agent", "ana"));
    world.must(
        "ana",
        ana.clone(),
        Stated::Send(send(&seat("bench", "one"), Vec::new())),
    );
    let selection = Send {
        to: Addressed::Selection(vec![seat("bench", "one"), seat("agent", "cy")]),
        set: Some(Closing {
            line: ClosingRule::One,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        content: Digest("either of you".to_owned()),
        ..send(&seat("agent", "cy"), Vec::new())
    };
    world.must("ana", ana, Stated::Send(selection));
    let set = found(&world, |fact| matches!(fact, Fact::Set(_)));
    (world, set)
}

/// `who`'s act, as `agent/<who>`.
fn as_agent(world: &mut World, who: &str, stated: Stated) -> Came {
    world.act(who, Some(seat("agent", who)), stated)
}

/// The declarer of the role of a task's seat sees the task as any seat it acts as: it answers a set
/// of its copies as one that sees the set, and cites the task and the set; a stranger does not.
///
/// Scenario: as `benched`. As `agent/di`, di answers the selection's set, sends `agent/ed` a
/// message about the set, and one about `task-1`; as `agent/ed`, ed answers the set and sends
/// `agent/cy` a message about `task-1` (§4.5, §12: the declarer may assign it again; §8.3).
///
/// Expected behavior:
/// - di's answer is refused `answer_a_copy`, as one that sees the set, which is no ask, and its
///   two messages are admitted;
/// - ed's answer is refused `not_custodian`, and its message `no_such_fact`.
#[test]
fn the_declarer_of_a_task_s_seat_s_role_answers_its_set_as_one_that_sees_it_and_cites_both() {
    let (mut world, set) = benched();
    let answer = || {
        Stated::Answer(Answering::Set(Answer {
            set: set.clone(),
            kind: name("answer"),
        }))
    };
    let ed = seat("agent", "ed");
    let cy = seat("agent", "cy");

    let came = [
        as_agent(&mut world.clone(), "di", answer()),
        as_agent(&mut world.clone(), "di", Stated::Send(about(&ed, &set.0))),
        as_agent(&mut world.clone(), "di", Stated::Send(about(&ed, &one().0))),
        as_agent(&mut world.clone(), "ed", answer()),
        as_agent(&mut world, "ed", Stated::Send(about(&cy, &one().0))),
    ];

    assert_eq!(
        came.iter().map(code).collect::<Vec<_>>(),
        [
            "answer_a_copy",
            "admitted",
            "admitted",
            "not_custodian",
            "no_such_fact"
        ]
        .map(|code| Some(code.to_owned()))
    );
}

/// The scope's owner sees every task as any seat it acts as, beside the declarer of its seat's
/// role: as `agent/owner`, it cites a task at a seat of a role another declared, and its `assign`
/// of the task is judged as the owner's.
///
/// Scenario: as `benched`. As `agent/owner`, the owner sends `agent/cy` a message about `task-1`,
/// at `bench/one`, which di declared, and assigns it; as `agent/ed`, ed does both (§4.5, §12: the
/// owner may assign every task again; §8.3).
///
/// Expected behavior:
/// - the owner's message is admitted, opening a task of its own, and its `assign` is refused
///   `not_set_aside`, as the task is not set aside;
/// - ed's message is refused `no_such_fact`, and so is its `assign`.
#[test]
fn the_owner_sees_every_task_as_any_seat_it_acts_as() {
    let (world, _) = benched();
    let cy = seat("agent", "cy");
    let redrive = || Stated::Assign(Assigned::Task(one()));

    let came = [
        as_agent(
            &mut world.clone(),
            "owner",
            Stated::Send(about(&cy, &one().0)),
        ),
        as_agent(&mut world.clone(), "owner", redrive()),
        as_agent(&mut world.clone(), "ed", Stated::Send(about(&cy, &one().0))),
        as_agent(&mut world.clone(), "ed", redrive()),
    ];

    assert_eq!(
        came.iter().map(code).collect::<Vec<_>>(),
        ["admitted", "not_set_aside", "no_such_fact", "no_such_fact"]
            .map(|code| Some(code.to_owned()))
    );
}

/// An `assign` of a task answers one that does not exist as one its author may not see, whoever
/// makes it, after the seat it is made as and before power: its checks are `not_holder`,
/// `no_such_fact`, `no_power`, then `not_set_aside`.
///
/// Scenario: as `benched`; `task-9` names nothing. As `agent/ed`, ed assigns `task-9` and
/// `task-1`, which it may not see; as `agent/bo`, bo, which holds `bench/one` and so sees `task-1`,
/// assigns it; di, as `agent/di`, the declarer of `bench`, and the owner, as no seat, each assign
/// `task-9` and `task-1`; and ed, as `owner`, which it is not, assigns `task-9` (§4.5; §8.1,
/// "Whose before what"; §8.3; §12).
///
/// Expected behavior:
/// - ed's two are refused `no_such_fact`, alike;
/// - bo's is refused `no_power`;
/// - di's and the owner's of `task-9` are refused `no_such_fact`, and of `task-1` `not_set_aside`;
/// - ed's as `owner` is refused `not_holder`, before the task is looked up.
#[test]
fn an_assign_of_a_task_that_does_not_exist_is_answered_as_one_its_author_may_not_see() {
    let (world, _) = benched();
    let none = || Stated::Assign(Assigned::Task(Id("task-9".to_owned())));
    let redrive = || Stated::Assign(Assigned::Task(one()));

    let came = [
        as_agent(&mut world.clone(), "ed", none()),
        as_agent(&mut world.clone(), "ed", redrive()),
        as_agent(&mut world.clone(), "bo", redrive()),
        as_agent(&mut world.clone(), "di", none()),
        as_agent(&mut world.clone(), "di", redrive()),
        world.clone().act("owner", None, none()),
        world.clone().act("owner", None, redrive()),
        world.clone().act("ed", None, none()),
    ];

    assert_eq!(
        came.iter().map(code).collect::<Vec<_>>(),
        [
            "no_such_fact",
            "no_such_fact",
            "no_power",
            "no_such_fact",
            "not_set_aside",
            "no_such_fact",
            "not_set_aside",
            "not_holder"
        ]
        .map(|code| Some(code.to_owned()))
    );
}

/// An `assign` brings the holds its sight of the task rests on up to date before it judges sight:
/// a hold past its lease lets nothing be seen, so the `assign` is answered as one naming an id
/// that names no fact, and carries that end, its author's own fact.
///
/// Scenario: bo binds `review/space`, and ana sends `x` to it, opening `task-1`. bo, as
/// `agent/bo`, assigns `task-1`; then `review` takes a lease of 100 seconds of silence, and at 150
/// bo assigns `task-1` again (§8.1, step 4; §8.3).
///
/// Expected behavior:
/// - the first is refused `no_power`, recording nothing: bo sees the task, as a holder of its seat;
/// - the second is refused `no_such_fact`, recording the end of bo's hold, `lapsed`, alone.
#[test]
fn an_assign_by_a_seat_whose_hold_of_the_task_s_seat_lapsed_records_that_end_and_is_answered_as_no_fact()
 {
    let mut world = World::new(&AGENTS, &["bo"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let redrive = || Stated::Assign(Assigned::Task(one()));
    let before = world.state.entries.len();

    let live = as_agent(&mut world, "bo", redrive());
    let live_kept = said_since(&world, before);
    if let Some(role) = world.state.roles.get_mut(&name("review")) {
        role.lease = Some(Lease {
            silence: Time(100),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(150);
    let before = world.state.entries.len();
    let lapsed = as_agent(&mut world, "bo", redrive());

    assert_eq!(
        (
            code(&live),
            live_kept,
            code(&lapsed),
            said_since(&world, before)
        ),
        (
            Some("no_power".to_owned()),
            Vec::new(),
            Some("no_such_fact".to_owned()),
            vec![bare("lapsed")]
        )
    );
}

/// A redrive by a seat whose hold of a task's seat lapsed records that end, its author's own fact,
/// whether the id names a task at that seat, a task elsewhere that the seat may not see, or
/// nothing: the three are refused alike, with the same entries, so the author learns nothing of
/// which ids name a task.
///
/// Scenario: bo, as `agent/bo`, binds `review/space`; ana sends `review/space` `task-1` and
/// `agent/cy` `task-2`. `review` takes a lease of 100 seconds of silence that work breaks. At 150,
/// bo, as `agent/bo`, assigns `task-1`, `task-2` and `task-9`, which names nothing, each in its own
/// copy of the space (§8.1, step 4 and "Whose before what"; §8.3).
///
/// Expected behavior:
/// - each is refused `no_such_fact`, recording the end of bo's hold, `lapsed`, alone.
#[test]
fn a_redrive_by_a_seat_whose_hold_lapsed_records_that_end_whatever_its_id_names() {
    let mut world = World::new(&AGENTS, &["bo"]);
    let ana = Some(seat("agent", "ana"));
    world.must(
        "ana",
        ana.clone(),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let to_cy = Send {
        content: Digest("y".to_owned()),
        ..send(&seat("agent", "cy"), Vec::new())
    };
    world.must("ana", ana, Stated::Send(to_cy));
    if let Some(role) = world.state.roles.get_mut(&name("review")) {
        role.lease = Some(Lease {
            silence: Time(100),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(150);

    let redrives = ["task-1", "task-2", "task-9"].map(|task| {
        let mut world = world.clone();
        let before = world.state.entries.len();
        let came = as_agent(
            &mut world,
            "bo",
            Stated::Assign(Assigned::Task(Id(task.to_owned()))),
        );
        (code(&came), said_since(&world, before))
    });

    assert_eq!(
        redrives,
        [(); 3].map(|()| (Some("no_such_fact".to_owned()), vec![bare("lapsed")]))
    );
}

/// The owner and the declarer bring up to date the holds that sight rests on as anyone does,
/// though they see every task they may assign: an `assign` by either, made as a seat whose hold of
/// the task's seat lapsed, records that end, its author's own fact, before it is judged.
///
/// Scenario: di, as `agent/di`, declared `bench`. The owner binds `review/space` as
/// `agent/owner`, and di binds `bench/one` as `agent/di`; ana sends `x` to `review/space`,
/// opening `task-1`, and `y` to `bench/one`, opening `task-2`. Then `review` and `bench` take a
/// lease of 100 seconds of silence that work breaks. At 150, the owner, as `agent/owner`, assigns
/// `task-1`, and di, as `agent/di`, assigns `task-2` (§4.5, §12; §8.1, step 4: every act made as a
/// seat; §8.3).
///
/// Expected behavior:
/// - each is refused `not_set_aside`, as its task is not set aside;
/// - each records the end of its author's binding, `lapsed`, alone.
#[test]
fn an_assign_by_the_owner_or_the_declarer_whose_hold_of_the_task_s_seat_lapsed_records_that_end() {
    let mut world = World::new(&["ana", "di", "owner"], &["owner"]);
    let bench = Rule::Role {
        name: name("bench"),
        declaration: munus_kernel::seats::declare::Declaration {
            keys: Some(false),
            eligible: Some(Eligible::Any),
            ..declaration()
        },
    };
    world.must("di", Some(seat("agent", "di")), Stated::Rule(bench));
    world.must("di", Some(seat("agent", "di")), taking("bench", "one"));
    let ana = Some(seat("agent", "ana"));
    world.must(
        "ana",
        ana.clone(),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let to_bench = Send {
        content: Digest("y".to_owned()),
        ..send(&seat("bench", "one"), Vec::new())
    };
    world.must("ana", ana, Stated::Send(to_bench));
    for role in ["review", "bench"] {
        if let Some(role) = world.state.roles.get_mut(&name(role)) {
            role.lease = Some(Lease {
                silence: Time(100),
                breaks: Breaks::Work,
            });
        }
    }
    world.now = Time(150);

    let redrives = [("owner", one()), ("di", Id("task-2".to_owned()))].map(|(who, task)| {
        let mut world = world.clone();
        let before = world.state.entries.len();
        let came = as_agent(&mut world, who, Stated::Assign(Assigned::Task(task)));
        (code(&came), said_since(&world, before))
    });

    assert_eq!(
        redrives,
        ["not_set_aside"; 2].map(|code| (Some(code.to_owned()), vec![bare("lapsed")]))
    );
}
