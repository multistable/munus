// SPDX-License-Identifier: Apache-2.0
//! A wait through the machine, as a read held open: a sender waits on its message and is answered
//! its ending, at a nudge of the seam or at the interval when the nudge is lost, at once when it
//! had already ended, "not ended" at its deadline, again after a restart, and at an expiry by the
//! courier; a stranger is answered at once, as for an id that names nothing. The seam is the
//! tests' own, over the store's clock, which the test moves; each future is polled by hand, and
//! each journey's test names the invariants it holds, in the kit's words.

pub mod bells;
mod follower;
mod rules;
mod timed;

use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

use kernel::acts::Stated;
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::task::Position;
use kernel::shape::ledger::Time;
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use kernel::shape::task::{By, Ending, Task};
use munus_machine::follow::{self, EVERY};
use munus_machine::{Admission, Failed, Machine, Waited, courier};

use crate::moving::Shared;
use crate::showing::{id, landed};
use crate::space::{
    Store, World, agent, answer, answered, declare, lines, made, principal, register, send, space,
    take,
};

use bells::Bells;

/// A machine of the space `work` that nudges the tests' seam.
pub type Nudged = Machine<Store, Shared>;

/// What a wait came to, its tasks each as their id, position and ending.
#[derive(Debug, PartialEq, Eq)]
pub enum Told {
    /// It is held.
    Held,
    /// It ended.
    Ended(Vec<(String, Position, Option<Ending>)>),
    /// Its deadline passed first.
    NotEnded(Vec<(String, Position, Option<Ending>)>),
    /// Nothing the waiter sees.
    Nothing,
    /// It failed.
    Failed(Failed),
}

/// What one poll of a wait came to.
pub fn told(polled: Poll<Result<Waited, Failed>>) -> Told {
    let tasks = |seen: Vec<Seen>| -> Vec<_> {
        seen.into_iter()
            .map(|one| match one {
                Seen::Task { task, position, .. } => (id_of(&task), position, ending(&task)),
                other @ (Seen::Nothing
                | Seen::Hold { .. }
                | Seen::Seat { .. }
                | Seen::Head(_)
                | Seen::News(_)
                | Seen::Message(_)
                | Seen::Budget(_)
                | Seen::Turn { .. }
                | Seen::Gated(_)
                | Seen::Set(_)
                | Seen::Door { .. }
                | Seen::Wakes(_)) => panic!("a wait answered what is no task: {other:?}"),
            })
            .collect()
    };
    match polled {
        Poll::Pending => Told::Held,
        Poll::Ready(Ok(Waited::Ended(seen))) => Told::Ended(tasks(seen)),
        Poll::Ready(Ok(Waited::NotEnded(seen))) => Told::NotEnded(tasks(seen)),
        Poll::Ready(Ok(Waited::Asked(seen))) => {
            panic!("a wait until the end answered that it asks: {seen:?}")
        }
        Poll::Ready(Ok(Waited::Nothing)) => Told::Nothing,
        Poll::Ready(Err(failed)) => Told::Failed(failed),
    }
}

/// A task's id.
fn id_of(task: &Task) -> String {
    kernel::saying::task::id(task).0.clone()
}

/// The way a closed task ended.
fn ending(task: &Task) -> Option<Ending> {
    match task {
        Task::Closed(closed) => Some(closed.ending),
        Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
    }
}

/// `task-1` as a wait tells it.
pub fn task_1(position: Position, ending: Option<Ending>) -> (String, Position, Option<Ending>) {
    ("task-1".to_owned(), position, ending)
}

/// Polls `future` once, with a waker that does nothing.
pub fn poll<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

/// Polls the follower once, which runs until its caller drops it; one that stops names what it
/// came to.
pub fn follows(follower: Pin<&mut impl Future<Output = Failed>>) {
    if let Poll::Ready(failed) = poll(follower) {
        panic!("the follower stopped: {failed:?}");
    }
}

/// Polls a wait once, which is held; one that is not names what it came to.
pub fn held(wait: Pin<&mut impl Future<Output = Result<Waited, Failed>>>) {
    assert_eq!(told(poll(wait)), Told::Held, "the wait was not held");
}

/// Polls `future` once, then drops it.
pub fn once<F: Future>(future: F) -> Poll<F::Output> {
    let mut future = pin!(future);
    poll(future.as_mut())
}

/// A read of `of` by `who`, as `agent/<who>`.
pub fn reading(who: &str, of: Thing) -> Read {
    Read {
        reader: Reader {
            credential: Credential(who.to_owned()),
            seat: agent(who),
            capacity: None,
        },
        of,
    }
}

/// The message `ana` sent.
pub fn message() -> Thing {
    Thing::Message(id("message-1"))
}

/// Makes an act by `who`, as `seat`, under the id `act`, through `machine`.
pub fn act(
    machine: &Nudged,
    who: &str,
    seat: Option<Seat>,
    act: &str,
    stated: Stated,
) -> Result<Admission, Failed> {
    answered(machine.admit(&principal(who), &made(who, seat, act, stated), b"content"))
}

/// `send` with the deadline `deadline`, where one is given.
pub fn by(mut stated: Stated, deadline: Option<u64>) -> Stated {
    if let Stated::Send(send) = &mut stated {
        send.deadline = deadline.map(Time);
    }
    stated
}

/// The space where the owner declared `agent`, `bo` and `ana` each took its seat, and `ana` sent
/// `status?` to `agent/bo`, opening `task-1` of `message-1` with the deadline `deadline`, all at
/// 0, through a machine that nudges the tests' seam over the store's clock.
pub fn sent(name: &str, deadline: Option<u64>) -> (World, Nudged, Bells) {
    let world = World::new(name, lines());
    let bells = Bells::new(world.clock());
    let machine = world.nudged(bells.clone());
    landed(act(&machine, "owner", None, "declare", declare()));
    landed(act(&machine, "bo", None, "bo's seat", register("bo")));
    landed(act(&machine, "ana", None, "ana's seat", register("ana")));
    let status = by(send(agent("bo"), "status?"), deadline);
    landed(act(&machine, "ana", Some(agent("ana")), "status?", status));
    (world, machine, bells)
}

/// A sender waits on its message, and is answered its ending when the answer's step lands, with
/// no read at the interval.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1` of `message-1`; the space's
/// follower runs; `ana` waits on `message-1`, as `agent/ana`, with no length stated; `bo` takes
/// `task-1`, then answers it, each through the machine, the follower polled after each; the clock
/// stays at 0.
///
/// Expected behavior:
/// - the wait is held after it begins, and still after the take, which names the task but ends
///   nothing;
/// - after the answer it ends: `task-1` closed, ended `completed` by `answer`;
/// - the follower never read at the interval, and every nudge named the space `work`.
#[test]
fn a_sender_waiting_on_its_message_is_answered_its_ending_when_the_answer_lands() {
    let (_world, machine, bells) = sent("waits for its answer", None);
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut follower = pin!(follow::follow(&machine, &bells));
    let started = poll(follower.as_mut()).is_pending();

    let mut wait = pin!(machine.wait(&ana, &read, None));
    let begun = told(poll(wait.as_mut()));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    let taken = told(poll(wait.as_mut()));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let answered = told(poll(wait.as_mut()));

    assert!(started);
    assert_eq!((begun, taken), (Told::Held, Told::Held));
    assert_eq!(
        answered,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
    assert_eq!(bells.reached(), 0);
    assert!(bells.named().iter().all(|named| *named == space()));
}

/// A wait that begins after the ending is answered at once, with no follower.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; `bo` takes `task-1` and answers it; then
/// `ana` waits on `message-1`, and the wait is polled once; no follower runs.
///
/// Expected behavior:
/// - the wait is answered at its first poll: `task-1` closed, ended `completed` by `answer`.
#[test]
fn a_wait_that_begins_after_the_ending_is_answered_at_once() {
    let (_world, machine, _bells) = sent("after the ending", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));

    let waited = told(once(machine.wait(
        &principal("ana"),
        &reading("ana", message()),
        None,
    )));

    assert_eq!(
        waited,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
}

/// A wait past its deadline, 60 seconds where none is stated, answers "not ended", and a wait
/// made again gets the ending.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` waits on `message-1` at 0, with no length stated, the follower running; the
/// clock moves to 60, then 61, the second past the 60 seconds, the follower polled after each;
/// then `bo` takes and answers `task-1` at 62, and `ana` waits again.
///
/// Expected behavior:
/// - the wait is held at 0 and at 60;
/// - at 61 it answers "not ended", with `task-1` waiting as it stands;
/// - the wait made again is answered at once with the ending: `task-1` closed by `answer`.
#[test]
fn a_wait_past_its_deadline_answers_not_ended_and_a_wait_again_gets_the_ending() {
    let (world, machine, bells) = sent("past its deadline", None);
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());

    let mut wait = pin!(machine.wait(&ana, &read, None));
    let begun = told(poll(wait.as_mut()));
    world.at(60);
    follows(follower.as_mut());
    let before = told(poll(wait.as_mut()));
    world.at(61);
    follows(follower.as_mut());
    let at_its_deadline = told(poll(wait.as_mut()));
    world.at(62);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    let again = told(once(machine.wait(&ana, &read, None)));

    assert_eq!((begun, before), (Told::Held, Told::Held));
    assert_eq!(
        at_its_deadline,
        Told::NotEnded(vec![task_1(Position::Waiting, None)])
    );
    assert_eq!(
        again,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
}

/// A nudge lost is made good by the follower's read at the interval.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` waits on `message-1`, the follower running; `bo` takes `task-1`; the seam
/// loses the next nudge, and `bo` answers `task-1`; the clock moves to one second before the
/// interval, then to the interval, the follower polled after each.
///
/// Expected behavior:
/// - the wait is held after the answer, and still one second before the interval;
/// - at the interval the follower reads, once, and the wait ends: `task-1` closed by `answer`.
#[test]
fn a_nudge_lost_is_made_good_by_the_read_at_the_interval() {
    let (world, machine, bells) = sent("a nudge to a wait lost", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let read = reading("ana", message());
    let ana = principal("ana");
    let mut wait = pin!(machine.wait(&ana, &read, None));
    held(wait.as_mut());
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    held(wait.as_mut());

    bells.lose(1);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let lost = told(poll(wait.as_mut()));
    world.at(EVERY.0 - 1);
    follows(follower.as_mut());
    let before = told(poll(wait.as_mut()));
    world.at(EVERY.0);
    follows(follower.as_mut());
    let read_at_the_interval = told(poll(wait.as_mut()));

    assert_eq!((lost, before), (Told::Held, Told::Held));
    assert_eq!(
        read_at_the_interval,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
    assert_eq!(bells.reached(), 1);
}

/// A stranger's wait is answered at once, as a wait on an id that names nothing is: neither the
/// answer nor its time says that the thing exists.
///
/// Holds `audience-only`.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; `cy` takes the seat `agent/cy`; `cy`, as
/// `agent/cy`, waits on `task-1`, on `message-1` and on `task-9`, which names nothing; `ana`
/// waits on `task-9`; each polled once.
///
/// Expected behavior:
/// - each is answered at its first poll, and each the same: nothing the waiter sees.
#[test]
fn a_stranger_s_wait_is_answered_at_once_as_for_an_id_that_names_nothing() {
    let (_world, machine, _bells) = sent("a stranger", None);
    landed(act(&machine, "cy", None, "cy's seat", register("cy")));
    let cy = principal("cy");

    let on_the_task = told(once(machine.wait(
        &cy,
        &reading("cy", Thing::Task(id("task-1"))),
        None,
    )));
    let on_the_message = told(once(machine.wait(&cy, &reading("cy", message()), None)));
    let on_nothing = told(once(machine.wait(
        &cy,
        &reading("cy", Thing::Task(id("task-9"))),
        None,
    )));
    let ana_on_nothing = told(once(machine.wait(
        &principal("ana"),
        &reading("ana", Thing::Task(id("task-9"))),
        None,
    )));

    assert_eq!(
        [on_the_task, on_the_message, on_nothing, ana_on_nothing],
        [Told::Nothing, Told::Nothing, Told::Nothing, Told::Nothing]
    );
}

/// A wait dropped at a restart of the machine is made again, and gets the ending: its follower
/// starts again at the head.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `bo` has taken `task-1`; `ana` waits on `message-1` with the follower running; the
/// machine restarts, its held wait and its follower gone with it; `ana` waits again, through a
/// machine made again over the same store and anchor; `bo` answers `task-1` through it; then its
/// follower first runs.
///
/// Expected behavior:
/// - the first wait was held when the machine restarted, and so is the one made again;
/// - once the new follower runs, which starts at the head, after the answer, the wait ends:
///   `task-1` closed by `answer`.
#[test]
fn a_wait_dropped_at_a_restart_is_made_again_and_gets_the_ending() {
    let (world, machine, bells) = sent("a restart", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let ana = principal("ana");
    let read = reading("ana", message());
    let first = {
        let mut follower = pin!(follow::follow(&machine, &bells));
        follows(follower.as_mut());
        told(once(machine.wait(&ana, &read, None)))
    };
    drop(machine);

    let restarted = world.nudged(bells.clone());
    let mut wait = pin!(restarted.wait(&ana, &read, None));
    let again = told(poll(wait.as_mut()));
    landed(act(
        &restarted,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    let mut follower = pin!(follow::follow(&restarted, &bells));
    follows(follower.as_mut());
    let ended = told(poll(wait.as_mut()));

    assert_eq!((first, again), (Told::Held, Told::Held));
    assert_eq!(
        ended,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
}

/// An expiry by the courier ends a wait: its pass's step nudges the follower.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: `ana` has sent `status?` to `agent/bo` with a deadline of 5; `ana` waits on
/// `message-1`, the follower running; the clock moves to 5, and the courier's loop passes over the
/// space through the machine; the follower is polled.
///
/// Expected behavior:
/// - the wait is held before the pass;
/// - after it the wait ends: `task-1` closed, `expired`, with no read at the interval.
#[test]
fn an_expiry_by_the_courier_ends_a_wait() {
    let (world, machine, bells) = sent("an expiry", Some(5));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let ana = principal("ana");
    let read = reading("ana", message());
    let mut wait = pin!(machine.wait(&ana, &read, None));
    let before = told(poll(wait.as_mut()));

    world.at(5);
    let passes = answered(courier::pass(machine.store(), &[&machine], None, 8));
    follows(follower.as_mut());
    let expired = told(poll(wait.as_mut()));

    assert_eq!(before, Told::Held);
    assert_eq!(passes.map(|passes| passes.spaces.len()), Ok(1));
    assert_eq!(
        expired,
        Told::Ended(vec![task_1(Position::Closed, Some(Ending::Expired))])
    );
    assert_eq!(bells.reached(), 0);
}
