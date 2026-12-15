// SPDX-License-Identifier: Apache-2.0
//! A send held to what its author says it is about (§4.1, §4.3): to joining a task, where it opens
//! none of its own and is refused instead; and to a fact of one kind, where the id of any other is
//! the id of no such fact.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::machine::{Receipt, Referred};

use crate::saying::acts::{AGENTS, one, refusal, send};
use crate::saying::world::{Came, World};
use crate::talk::seat;

/// A space in which ana, who also attends `agent/ana2`, sent bo `task-1` at 0 with a deadline of
/// 100, and bo took it.
fn taken() -> World {
    let mut world = World::new(&AGENTS, &[]);
    let take = Take {
        seat: seat("agent", "ana2"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    let sent = Send {
        deadline: Some(Time(100)),
        ..send(&seat("agent", "bo"), Vec::new())
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(sent));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world
}

/// What `who` says as `at`'s agent's seat to `to`'s, about `topic`, comes to.
fn says(world: &mut World, (who, at): (&str, &str), to: &str, topic: Topic) -> Came {
    let stated = Send {
        about: Some(topic),
        content: Digest("about it".to_owned()),
        ..send(&seat("agent", to), Vec::new())
    };
    world.act(who, Some(seat("agent", at)), Stated::Send(stated))
}

/// How many facts the space holds, and how many words its heads were served.
fn held(world: &World) -> (usize, usize) {
    (
        world.state.facts.len(),
        world.state.heads.values().map(Vec::len).sum(),
    )
}

/// A send that may only join a task is refused wherever it would open one of its own, by the reason
/// that is true of each case, and opens nothing.
///
/// Scenario: ana sent bo `task-1` with a deadline of 100, and bo took it. A send that may only join
/// is made about it: by ana to bo once she canceled it; by ana to bo at 100, its deadline come on
/// the way; by bo to cy, and by ana to cy, neither of whom is the other party; by cy to bo, who
/// does not see it, while it is open and once it was canceled; by ana about `message-1`, which
/// opened it; and by ana about `task-9`, which is no fact (§4.3; §8.1, "Whose before what"). What
/// varies is the case.
///
/// Expected behavior:
/// - the first two are refused `closed`;
/// - the next two, on an open task its author may see, `not_custodian`;
/// - the other four `no_such_fact`, so that whoever may not see a task learns nothing of its end;
/// - the space holds as many facts after each as before it, and serves nothing.
#[test]
fn a_send_that_may_only_join_opens_nothing() {
    let (ana, bo, cy) = (("ana", "ana"), ("bo", "bo"), ("cy", "cy"));
    let message = Id("message-1".to_owned());
    let no_fact = Id("task-9".to_owned());
    let cases = [
        ("canceled", ana, "bo", one(), true, 10, "closed"),
        ("past its deadline", ana, "bo", one(), false, 100, "closed"),
        ("bo to cy", bo, "cy", one(), false, 10, "not_custodian"),
        ("ana to cy", ana, "cy", one(), false, 10, "not_custodian"),
        ("unseen", cy, "bo", one(), false, 10, "no_such_fact"),
        ("unseen, ended", cy, "bo", one(), true, 10, "no_such_fact"),
        ("a message", ana, "bo", message, false, 10, "no_such_fact"),
        ("no fact", ana, "bo", no_fact, false, 10, "no_such_fact"),
    ];

    for (case, who, to, about, ended, at, code) in cases {
        let mut world = taken();
        if ended {
            world.must(
                "ana",
                Some(seat("agent", "ana")),
                Stated::Cancel(Canceling::Task(one())),
            );
        }
        world.now = Time(at);
        let before = held(&world);

        let came = says(&mut world, who, to, Topic::Joins(about));

        assert_eq!(came, Ok(Err(refusal(code))), "{case}");
        assert_eq!(held(&world), before, "{case}");
    }
}

/// A send that may only join an open task joins it, as a send about it does, from either side.
///
/// Scenario: on `task-1`, which ana sent bo and bo took, bo says to ana and ana to bo, each held to
/// joining it (§4.3).
///
/// Expected behavior:
/// - each is answered with its own message, and the task lists the two in order.
#[test]
fn a_send_that_may_only_join_an_open_task_joins_it_from_either_side() {
    let mut world = taken();
    let mut answered = Vec::new();

    for (who, to) in [(("bo", "bo"), "ana"), (("ana", "ana"), "bo")] {
        let came = says(&mut world, who, to, Topic::Joins(one()));
        match came.expect("built").expect("admitted").receipt {
            Some(Receipt {
                refers: Referred::Message(message),
                ..
            }) => answered.push(message),
            other => panic!("answered with {other:?}"),
        }
    }

    let found = world.task(&one()).expect("the task");
    assert_eq!(task::history(found).joined, answered);
    assert_eq!(answered.len(), 2);
}

/// A send about a fact of the kind it names is as one about the fact by its id alone; and the id of
/// a fact of another kind is the id of no fact.
///
/// Scenario: ana sent bo `task-1` by `message-1`, and bo took it. ana says to bo about the task, named
/// as a task and then as a message; and about the message, named as a message and then as a task;
/// and about `hold-1`, her registration, named as each; then cy, who sees neither, says to bo about
/// the message, named as one (§4.1, §4.3, §8.3).
///
/// Expected behavior:
/// - the task named as a task is joined, and the message named as a message opens a task of its own
///   in the thread `message-1`, which is the thread of the message itself;
/// - every other is refused `no_such_fact`.
#[test]
fn the_id_of_a_fact_of_another_kind_than_a_send_names_is_the_id_of_no_fact() {
    let mut world = taken();
    let ana = ("ana", "ana");
    let message = Id("message-1".to_owned());
    let hold = Id("hold-1".to_owned());

    let joined = says(&mut world, ana, "bo", Topic::Task(one()));
    let opened = says(&mut world, ana, "bo", Topic::Message(message.clone()));
    let misnamed = [
        says(&mut world, ana, "bo", Topic::Message(one())),
        says(&mut world, ana, "bo", Topic::Task(message.clone())),
        says(&mut world, ana, "bo", Topic::Message(hold.clone())),
        says(&mut world, ana, "bo", Topic::Task(hold)),
        says(
            &mut world,
            ("cy", "cy"),
            "bo",
            Topic::Message(message.clone()),
        ),
    ];

    let refers = |came: Came| {
        came.expect("built")
            .expect("admitted")
            .receipt
            .map(|got| got.refers)
    };
    assert!(matches!(refers(joined), Some(Referred::Message(_))));
    let Some(Referred::One(task)) = refers(opened) else {
        panic!("a message about a message opens a task");
    };
    let owed = world.task(&task).expect("its own task");
    let thread = |id: &Id| super::message(&world, &id.0).thread;
    assert_eq!(thread(task::message(owed)), thread(&message));
    for came in misnamed {
        assert_eq!(came, Ok(Err(refusal("no_such_fact"))));
    }
}
