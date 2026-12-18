// SPDX-License-Identifier: Apache-2.0
//! A wait on a seat: its waiter's own seat, answered `waiting` once a task waits there for a
//! holder, and `not_ended` once its length passes, each with the seat as it then stands; and
//! refused `not_holder` to a waiter that does not attend it, as an act made as that seat is.

use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};

use kernel::acts::{Releasing, Stated};
use kernel::seats::end::Release;
use kernel::shape::ledger::Id;
use munus_machine::{Awaited, Failed, follow};
use wire::{Open, Read};

use crate::journey::wait::{act, follows, poll, sent};
use crate::showing::landed;
use crate::space::{agent, answer, send, take};

/// What counts each time it is woken.
#[derive(Default)]
struct Wakes(AtomicUsize);

impl Wake for Wakes {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl Wakes {
    /// How often it was woken.
    fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// Polls `future` once with `wakes` as its waker, so that each time what holds it wakes it is
/// counted.
fn poll_counted<F: Future>(future: Pin<&mut F>, wakes: &Arc<Wakes>) -> Poll<F::Output> {
    let counting = Waker::from(Arc::clone(wakes));
    future.poll(&mut Context::from_waker(&counting))
}

/// A `release` of the hold `hold`.
fn release(hold: &str) -> Stated {
    Stated::Release(Releasing::Hold(Release {
        hold: Id(hold.to_owned()),
    }))
}

/// A read made as `made_as` of the seat `of`, as the wire writes it.
fn of_the_seat(made_as: &str, of: &str) -> Read {
    let line = format!(r#"{{"as":{{"seat":"{made_as}"}},"of":{{"seat":"{of}"}}}}"#);
    serde_json::from_str(&line).unwrap()
}

/// What a wait came to, as a line: its answer as the wire writes it, or its refusal's reason;
/// none while it is held.
fn came(polled: Poll<Result<Awaited, Failed>>) -> Option<String> {
    match polled {
        Poll::Pending => None,
        Poll::Ready(Ok(Awaited::Answered(waited))) => Some(serde_json::to_string(&waited).unwrap()),
        Poll::Ready(Ok(Awaited::Refused(refusal))) => match refusal.reason() {
            Open::Known(reason) => Some(format!("refused {}", reason.name())),
            Open::Unknown(other) => Some(format!("refused {other:?}")),
        },
        Poll::Ready(Err(failed)) => panic!("the wait failed: {failed:?}"),
    }
}

/// bo's seat with `task-1` waiting at it for a holder, as a wait answers it.
const TASK_1_WAITING: &str = r#"{"waited":"waiting","seen":[{"seat":{"unattended":"1","gated":"0","waiting":["task-1"],"held":[]}}]}"#;

/// A wait on a seat where a task waits for a holder is answered `waiting` at once, with the seat.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1`, which no one has taken; bo
/// waits on his own seat, with no length stated.
///
/// Expected behavior:
/// - the wait is answered at its first poll, `waiting`, the seat seen with `task-1` waiting.
#[test]
fn a_wait_on_a_seat_where_a_task_waits_is_answered_waiting_at_once() {
    let (_world, machine, _bells) = sent("seat waited at once", None);

    let answered = came(poll(
        pin!(machine.waited(
            &super::super::who("bo"),
            &of_the_seat("agent/bo", "agent/bo"),
            None
        ))
        .as_mut(),
    ));

    assert_eq!(answered.as_deref(), Some(TASK_1_WAITING));
}

/// A wait on a seat where nothing waits is held, and answered `waiting` once a send opens a task
/// there.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, and bo has taken `task-1`; the follower runs;
/// bo waits on his own seat, with no length stated; then ana sends `again?` to bo, opening
/// `task-2`, and the follower is polled.
///
/// Expected behavior:
/// - the wait is held after it begins;
/// - after the send, it is answered `waiting`, the seat seen with `task-2` waiting, and not
///   `task-1`, which bo holds, and which a wait on the seat names nowhere: it reads none held.
#[test]
fn a_wait_on_a_seat_is_held_until_a_task_comes_to_wait_there() {
    let (_world, machine, bells) = sent("seat waited until", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = super::super::who("bo");
    let read = of_the_seat("agent/bo", "agent/bo");
    let mut wait = pin!(machine.waited(&bo, &read, None));

    let begun = came(poll(wait.as_mut()));
    let again = send(agent("bo"), "again?");
    landed(act(&machine, "ana", Some(agent("ana")), "again?", again));
    follows(follower.as_mut());
    let after = came(poll(wait.as_mut()));

    assert_eq!(begun, None);
    let waiting = r#"{"waited":"waiting","seen":[{"seat":{"unattended":"2","gated":"0","waiting":["task-2"],"held":[]}}]}"#;
    assert_eq!(after.as_deref(), Some(waiting));
}

/// A wait on a seat where nothing comes is answered `not_ended` once its length passes, with the
/// seat as it stands, and not before.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, and bo has taken `task-1`; the follower runs;
/// at 0 bo waits on his own seat for 30 seconds; the clock moves to 30, then to 31, the follower
/// polled after each.
///
/// Expected behavior:
/// - the wait is held at 0 and at 30;
/// - at 31 it is answered `not_ended`, the seat seen with nothing waiting.
#[test]
fn a_wait_on_a_seat_where_nothing_comes_is_answered_not_ended_past_its_length() {
    let (world, machine, bells) = sent("seat waited out", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = super::super::who("bo");
    let read = of_the_seat("agent/bo", "agent/bo");
    let mut wait = pin!(machine.waited(&bo, &read, Some(30)));

    let begun = came(poll(wait.as_mut()));
    world.at(30);
    follows(follower.as_mut());
    let before = came(poll(wait.as_mut()));
    world.at(31);
    follows(follower.as_mut());
    let after = came(poll(wait.as_mut()));

    assert_eq!((begun, before), (None, None));
    let nothing = r#"{"waited":"not_ended","seen":[{"seat":{"unattended":"1","gated":"0","waiting":[],"held":[]}}]}"#;
    assert_eq!(after.as_deref(), Some(nothing));
}

/// A wait on a seat its waiter does not attend is refused `not_holder`, as an act made as that
/// seat is, whether it is made as that seat or as the waiter's own.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; ana waits on `agent/bo` made as `agent/bo`,
/// then made as her own seat, `agent/ana`.
///
/// Expected behavior:
/// - each wait is refused `not_holder` at its first poll.
#[test]
fn a_wait_on_a_seat_its_waiter_does_not_attend_is_refused_not_holder() {
    let (_world, machine, _bells) = sent("seat waited by another", None);
    let ana = super::super::who("ana");

    let as_bo = came(poll(
        pin!(machine.waited(&ana, &of_the_seat("agent/bo", "agent/bo"), None)).as_mut(),
    ));
    let as_herself = came(poll(
        pin!(machine.waited(&ana, &of_the_seat("agent/ana", "agent/bo"), None)).as_mut(),
    ));

    let refused = Some("refused not_holder".to_owned());
    assert_eq!((as_bo, as_herself), (refused.clone(), refused));
}

/// A wait on a seat is woken by an act that brings a task to wait at that seat, and by no act at
/// another seat, so that a wait costs nothing for what is done elsewhere in the space.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, and bo has taken `task-1`; the follower runs;
/// bo waits on his own seat, with no length stated, polled with a waker that counts; bo sends
/// `hello` to `agent/ana`, opening `task-2` there, and the follower is polled; then ana sends
/// `again?` to bo, opening `task-3`, and the follower is polled.
///
/// Expected behavior:
/// - after the send to ana's seat the wait has been woken no time, and is still held;
/// - after the send to bo's it has been woken once, and is answered `waiting` with `task-3`.
#[test]
fn a_wait_on_a_seat_is_woken_by_what_comes_to_wait_there_and_by_no_act_at_another() {
    let (_world, machine, bells) = sent("seat woken alone", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = super::super::who("bo");
    let read = of_the_seat("agent/bo", "agent/bo");
    let mut wait = pin!(machine.waited(&bo, &read, None));
    let wakes = Arc::new(Wakes::default());

    let begun = came(poll_counted(wait.as_mut(), &wakes));
    let hello = send(agent("ana"), "hello");
    landed(act(&machine, "bo", Some(agent("bo")), "hello", hello));
    follows(follower.as_mut());
    let elsewhere = wakes.count();
    let still = came(poll_counted(wait.as_mut(), &wakes));
    let again = send(agent("bo"), "again?");
    landed(act(&machine, "ana", Some(agent("ana")), "again?", again));
    follows(follower.as_mut());
    let here = wakes.count();
    let after = came(poll_counted(wait.as_mut(), &wakes));

    assert_eq!((begun, elsewhere, still), (None, 0, None));
    assert_eq!(here, 1);
    let waiting = r#"{"waited":"waiting","seen":[{"seat":{"unattended":"2","gated":"0","waiting":["task-3"],"held":[]}}]}"#;
    assert_eq!(after.as_deref(), Some(waiting));
}

/// A wait on a seat is woken when its waiter's hold of the seat ends, and refused `not_holder`
/// then, as a wait begun after it is, not left to run its length.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, and bo has taken `task-1`; the follower runs;
/// bo waits on his own seat, with no length stated, polled with a waker that counts; bo releases
/// his registration, `hold-1`, and the follower is polled; the clock stays at 0.
///
/// Expected behavior:
/// - the wait is held after it begins;
/// - after the release it has been woken, and is refused `not_holder`.
#[test]
fn a_wait_on_a_seat_whose_waiter_leaves_it_is_refused_not_holder_when_it_leaves() {
    let (_world, machine, bells) = sent("seat left", None);
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = super::super::who("bo");
    let read = of_the_seat("agent/bo", "agent/bo");
    let mut wait = pin!(machine.waited(&bo, &read, None));
    let wakes = Arc::new(Wakes::default());

    let begun = came(poll_counted(wait.as_mut(), &wakes));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "leave",
        release("hold-1"),
    ));
    follows(follower.as_mut());
    let woken = wakes.count();
    let after = came(poll_counted(wait.as_mut(), &wakes));

    assert_eq!((begun, woken), (None, 1));
    assert_eq!(after.as_deref(), Some("refused not_holder"));
}

/// A wait on a seat reads no seat's head, at its start or when it is woken, however many tasks the
/// seat has served, so that it costs by what waits there and not by the seat's history; a read of
/// the seat reads the head once, for the order of what waits.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, and bo has taken and answered `task-1` and
/// thirty more; the follower runs; bo waits on his own seat; ana sends `again?`, opening a task
/// there, and the follower is polled; then bo reads his seat.
///
/// Expected behavior:
/// - the wait is held, then answered `waiting`, and the seat's head was read no time for it;
/// - the read of the seat read the head once.
#[test]
fn a_wait_on_a_seat_reads_no_head_however_much_the_seat_has_served() {
    let (_world, machine, bells) = sent("seat no head", None);
    for n in 1..=31 {
        let task = format!("task-{n}");
        if n > 1 {
            let more = send(agent("bo"), &format!("more {n}"));
            landed(act(
                &machine,
                "ana",
                Some(agent("ana")),
                &format!("s{n}"),
                more,
            ));
        }
        landed(act(
            &machine,
            "bo",
            Some(agent("bo")),
            &format!("t{n}"),
            take(&task),
        ));
        landed(act(
            &machine,
            "bo",
            Some(agent("bo")),
            &format!("a{n}"),
            answer(&task),
        ));
    }
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let bo = super::super::who("bo");
    let read = of_the_seat("agent/bo", "agent/bo");
    let before = machine.store().heads();
    let mut wait = pin!(machine.waited(&bo, &read, None));

    let begun = came(poll(wait.as_mut()));
    let again = send(agent("bo"), "again?");
    landed(act(&machine, "ana", Some(agent("ana")), "again?", again));
    follows(follower.as_mut());
    let after = came(poll(wait.as_mut()));
    let waited = machine.store().heads() - before;
    let _seen = crate::space::answered(machine.viewed(&bo, &read)).unwrap();
    let read_once = machine.store().heads() - before - waited;

    assert_eq!(begun, None);
    assert!(after.is_some_and(|line| line.contains(r#""waited":"waiting""#)));
    assert_eq!((waited, read_once), (0, 1));
}
