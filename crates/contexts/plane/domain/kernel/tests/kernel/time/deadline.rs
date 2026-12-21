// SPDX-License-Identifier: Apache-2.0
//! When a task's deadline comes, and what the task is once it has expired (§5), or closed in any
//! other way: it keeps when its seat first took it on (§4.4, §4.5).

use munus_kernel::acts::Stated;
use munus_kernel::saying::ending;
use munus_kernel::shape::ask::Fault;
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::parties::Principal;
use munus_kernel::shape::task::{
    By, Canceled, Changed, Closed, Custodian, Custody, Ending, Gated, Milestones, Reason, Taken,
    Task, Waiting, Working,
};
use munus_kernel::time::deadline;

use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// Returns `task-1`, which ana sent bo at time 0 with a deadline of 30, waiting.
fn waiting() -> Waiting {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let mut stated = send(&seat("agent", "bo"), Vec::new());
    stated.deadline = Some(Time(30));
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    match world.task(&one()).cloned() {
        Some(Task::Waiting(waiting)) => waiting,
        other => panic!("no task waiting: {other:?}"),
    }
}

/// Returns `waiting` in each open position, gated, waiting, taken under `hold-2` at its address
/// and taken on there at 5; and closed at 10 in each of the eight ways of closing.
fn positions(waiting: &Waiting) -> ([Task; 4], [Task; 8]) {
    let custody = Custody {
        custodian: Custodian::Seat {
            seat: waiting.to.clone(),
            principal: Principal(name("bo")),
        },
        source: Id("hold-2".to_owned()),
        milestones: Milestones::default(),
    };
    let open = [
        Task::Gated(Gated {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            history: waiting.history.clone(),
        }),
        Task::Waiting(waiting.clone()),
        Task::Taken(Taken {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            custody: custody.clone(),
            taken_on: None,
            history: waiting.history.clone(),
        }),
        Task::Working(Working {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            custody,
            taken_on: Time(5),
            history: waiting.history.clone(),
        }),
    ];
    let closed = [
        Ending::Completed(By::Attention),
        Ending::Completed(By::Answer),
        Ending::Completed(By::Report),
        Ending::Refused(Reason::Declined),
        Ending::Refused(Reason::Failed),
        Ending::Refused(Reason::Gone),
        Ending::Canceled(Canceled::Party),
        Ending::Expired,
    ]
    .map(|ending| {
        Task::Closed(Closed {
            id: waiting.id.clone(),
            envelope: waiting.envelope.clone(),
            message: waiting.message.clone(),
            to: waiting.to.clone(),
            ended: Time(10),
            ending,
            taken_on: None,
            aside: None,
            history: waiting.history.clone(),
        })
    });
    (open, closed)
}

/// A task's deadline comes at its instant, in each open position, and never once it has ended.
///
/// Scenario: `task-1`, whose deadline is 30, in each of its four open positions and closed at 10
/// in each of the eight ways of closing, looked at one second before its deadline, at it, and
/// after it (§5; §8.2). What varies is the position and the time.
///
/// Expected behavior:
/// - in each open position nothing has come at 29, and the deadline of 30 has come at 30 and at
///   40;
/// - in each closed one nothing comes, at 30 or at 40.
#[test]
fn a_deadline_comes_at_its_instant_in_each_open_position_and_never_once_ended() {
    let (open, closed) = positions(&waiting());

    for task in &open {
        assert_eq!(
            [29, 30, 40].map(|at| deadline::come(task, Time(at))),
            [None, Some(Time(30)), Some(Time(30))],
            "{task:?}"
        );
    }
    for task in &closed {
        assert_eq!(
            [30, 40].map(|at| deadline::come(task, Time(at))),
            [None, None],
            "{task:?}"
        );
    }
}

/// A task that expires is closed `expired` at its deadline, the custody it was under ending with
/// it, and a task that has ended expires no more.
///
/// Scenario: `task-1`, whose deadline is 30, taken under `hold-2` by bo, and closed at 10 as
/// canceled, each expired at its deadline (§4.5, §5).
///
/// Expected behavior:
/// - the taken task is closed `expired`, ended at 30, and its custody is a former one, ended at
///   30 with the task;
/// - the closed one is a fault: a task ends once.
#[test]
fn a_task_that_expires_is_closed_at_its_deadline_and_ends_once() {
    let (open, closed) = positions(&waiting());
    let [_, _, taken, _] = open;
    let [.., canceled, _] = closed;

    let expired = deadline::expired(taken, Time(30));
    let again = deadline::expired(canceled, Time(30));

    let expired = match expired {
        Ok(Task::Closed(closed)) => closed,
        other @ (Ok(Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_))
        | Err(_)) => panic!("not closed: {other:?}"),
    };
    assert_eq!((expired.ending, expired.ended), (Ending::Expired, Time(30)));
    assert_eq!(
        expired
            .history
            .formers
            .iter()
            .map(|former| (former.ended, former.changed))
            .collect::<Vec<_>>(),
        vec![(Time(30), Changed::Ended)]
    );
    assert_eq!(
        again.map(|_| ()),
        Err(Fault("an ending of a task that has ended"))
    );
}

/// A task closed from each open position where its seat took it on keeps when it first did,
/// whichever way it closes; one never taken on closes with no such time.
///
/// Scenario: `task-1`, taken on by bo at 5, in the three open positions that hold that time:
/// waiting after its custody ended, taken again under `hold-2`, and working; and waiting, never
/// taken on; each closed at 10 as canceled, expired, refused declined and completed by a report
/// (§4.4, §4.5). What varies is the position and the ending.
///
/// Expected behavior:
/// - each of the three closes keeping 5 as when it was taken on, under each ending;
/// - the one never taken on closes keeping none.
#[test]
fn a_task_closed_from_any_open_position_keeps_when_its_seat_first_took_it_on() {
    let waiting = waiting();
    let (open, _) = positions(&waiting);
    let [_, never, taken, working] = open;
    let returned = Task::Waiting(Waiting {
        taken_on: Some(Time(5)),
        ..waiting
    });
    let taken = match taken {
        Task::Taken(taken) => Task::Taken(Taken {
            taken_on: Some(Time(5)),
            ..taken
        }),
        other @ (Task::Gated(_) | Task::Waiting(_) | Task::Working(_) | Task::Closed(_)) => {
            panic!("not taken: {other:?}")
        }
    };
    let endings = [
        Ending::Canceled(Canceled::Party),
        Ending::Expired,
        Ending::Refused(Reason::Declined),
        Ending::Completed(By::Report),
    ];

    let kept = |task: &Task| {
        endings.map(
            |ending| match ending::closed(task.clone(), ending, Time(10)) {
                Ok(Task::Closed(closed)) => closed.taken_on,
                other @ (Ok(
                    Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_),
                )
                | Err(_)) => panic!("not closed: {other:?}"),
            },
        )
    };

    assert_eq!(
        [&returned, &taken, &working, &never].map(kept),
        [
            [Some(Time(5)); 4],
            [Some(Time(5)); 4],
            [Some(Time(5)); 4],
            [None; 4]
        ]
    );
}
