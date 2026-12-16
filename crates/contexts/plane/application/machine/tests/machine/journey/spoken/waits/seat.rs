// SPDX-License-Identifier: Apache-2.0
//! A wait on a seat: its waiter's own seat, answered `waiting` once a task waits there for a
//! holder, and `not_ended` once its length passes, each with the seat as it then stands; and
//! refused `not_holder` to a waiter that does not attend it, as an act made as that seat is.

use std::pin::pin;
use std::task::Poll;

use munus_machine::{Awaited, Failed, follow};
use wire::{Open, Read};

use crate::journey::wait::{act, follows, poll, sent};
use crate::showing::landed;
use crate::space::{agent, send, take};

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
const TASK_1_WAITING: &str =
    r#"{"waited":"waiting","seen":[{"seat":{"unattended":"1","gated":"0","waiting":["task-1"]}}]}"#;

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
///   `task-1`, which bo holds.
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
    let waiting = r#"{"waited":"waiting","seen":[{"seat":{"unattended":"2","gated":"0","waiting":["task-2"]}}]}"#;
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
    let nothing =
        r#"{"waited":"not_ended","seen":[{"seat":{"unattended":"1","gated":"0","waiting":[]}}]}"#;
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
