// SPDX-License-Identifier: Apache-2.0
//! The machine speaks the wire for waits: a wait as the wire carries it is held as the kernel's
//! read held open is, and answered in the wire's words: `ended`, `asked` where it waits for a
//! question too, `not_ended` at its deadline, or `nothing`, each with what the waiter sees; what a wait is made as, and what stops. Each wait
//! through the wire is held beside the same wait made as the machine's own, on one machine, and
//! the two answers compared.

mod changed;
mod paged;
mod seat;

use std::pin::pin;
use std::task::Poll;

use kernel::acts::Stated;
use kernel::project::Thing;
use kernel::project::owner::OwnerRead;
use kernel::saying::send::{Send, Topic};
use kernel::saying::task::Position;
use kernel::shape::ledger::{Digest, Id, Time};
use kernel::shape::parties::Credential;
use kernel::shape::task::{By, Ending};
use munus_machine::{Awaited, Failed, follow};
use wire::{Read, Until};

use crate::journey::wait::{Told, act, follows, message, once, poll, reading, sent, task_1, told};
use crate::showing::{id, landed};
use crate::space::{agent, answer, principal, register, send, space, take};

/// The wire's read the line `line` carries, written back byte for byte.
fn wire_read(line: &str) -> Read {
    let read: Read = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), line);
    read
}

/// The line of what a wait through the wire answered; none while it is held.
fn line(polled: Poll<Result<Awaited, Failed>>) -> Option<Result<String, Failed>> {
    match polled {
        Poll::Pending => None,
        Poll::Ready(waited) => Some(waited.map(|awaited| {
            let Awaited::Answered(waited) = awaited else {
                panic!("the wait was refused: {awaited:?}");
            };
            let line = serde_json::to_string(&waited).unwrap();
            assert_eq!(serde_json::from_str::<wire::Waited>(&line).unwrap(), waited);
            line
        })),
    }
}

/// What a wait on `task-1` is answered once bo answered it, at 0, with `message-2`.
const ANSWERED: &str = r#"{"waited":"ended","seen":[{"task":{"position":"closed","ending":"completed","detail":"answer","unattended":false,"message":"message-1","joined_messages":["message-2"],"answer":"message-2","from":"agent/ana","to":"agent/bo","opened_at":"0","ended_at":"0","deadline":"1209600","custodies":[{"seat":"agent/bo","taken_at":"0","ended":"ended","ended_at":"0"}]}}]}"#;

/// Ana's wait on `message-1`, as `agent/ana`, as the wire writes it.
const ON_THE_MESSAGE: &str = r#"{"as":{"seat":"agent/ana"},"of":{"message":"message-1"}}"#;

/// The line `line` of a wait that sees `task-1` as a wait on `message-1` gives it, which names
/// the task it lists by its id, first (§1.3).
fn by_its_id(line: &str) -> String {
    line.replacen(r#"{"task":{"#, r#"{"task":{"id":"task-1","#, 1)
}

/// A wait in the wire's words that ends is answered `ended`, with what the waiter sees, when the
/// kernel's wait is.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1` of `message-1`; the follower
/// runs; ana waits on `message-1` through the wire, as `{"seat":"agent/ana"}`, and as the
/// machine's own wait, each with no length stated; bo takes `task-1`, then answers it, the
/// follower polled after each.
///
/// Expected behavior:
/// - both are held after they begin and after the take;
/// - after the answer, the wire's is answered `ended`, seeing `task-1`, by its id, closed,
///   completed by `answer`, and naming the answer, `message-2`, the one message that joined it; and
///   the kernel's ended: `task-1` closed, ended `completed` by `answer`.
#[test]
fn a_wait_in_the_wire_s_words_that_ends_is_answered_ended() {
    let (_world, machine, bells) = sent("spoken wait ends", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let (read, kernel_read) = (wire_read(ON_THE_MESSAGE), reading("ana", message()));
    let (wire_ana, ana) = (super::who("ana"), principal("ana"));
    let mut wired = pin!(machine.waited(&wire_ana, &read, None));
    let mut in_process = pin!(machine.wait(&ana, &kernel_read, None));

    let begun = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_take = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_answer = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));

    assert_eq!(begun, (None, Told::Held));
    assert_eq!(after_the_take, (None, Told::Held));
    assert_eq!(
        after_the_answer,
        (
            Some(Ok(by_its_id(ANSWERED))),
            Told::Ended(vec![task_1(
                Position::Closed,
                Some(Ending::Completed(By::Answer))
            )])
        )
    );
}

/// A wait in the wire's words whose deadline passes first is answered `not_ended`, with what the
/// waiter sees as it stands, when the kernel's wait is, and not before.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; the follower runs; at 0 ana waits on
/// `message-1` through the wire and as the machine's own wait, each for 30 seconds; the clock
/// moves to 30, then to 31, the second past them, the follower polled after each.
///
/// Expected behavior:
/// - both are held at 0 and at 30;
/// - at 31 the wire's is answered `not_ended`, seeing `task-1`, by its id, waiting, unattended, of
///   `message-1`, and naming no answer; and the kernel's not ended: `task-1` waiting.
#[test]
fn a_wait_in_the_wire_s_words_past_its_deadline_is_answered_not_ended() {
    let (world, machine, bells) = sent("spoken wait not ended", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let (read, kernel_read) = (wire_read(ON_THE_MESSAGE), reading("ana", message()));
    let (wire_ana, ana) = (super::who("ana"), principal("ana"));
    let mut wired = pin!(machine.waited(&wire_ana, &read, Some(30)));
    let mut in_process = pin!(machine.wait(&ana, &kernel_read, Some(Time(30))));

    let begun = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    world.at(30);
    follows(follower.as_mut());
    let before = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    world.at(31);
    follows(follower.as_mut());
    let at_its_deadline = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));

    assert_eq!((begun, before), ((None, Told::Held), (None, Told::Held)));
    assert_eq!(
        at_its_deadline,
        (
            Some(Ok(r#"{"waited":"not_ended","seen":[{"task":{"id":"task-1","position":"waiting","unattended":true,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"0","deadline":"1209600"}}]}"#.to_owned())),
            Told::NotEnded(vec![task_1(Position::Waiting, None)])
        )
    );
}

/// A wait in the wire's words on what its waiter sees nothing of is answered `nothing` at once, as
/// the kernel's wait is.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`; `cy` takes the seat `agent/cy`; no follower
/// runs. Through the wire and as the machine's own wait, each polled once: `cy`, as `agent/cy`,
/// waits on `message-1`, on `task-1`, and on `task-9`, which names nothing; ana, as `agent/ana`,
/// on `task-9`.
///
/// Expected behavior:
/// - each wire wait is answered at its first poll `{"waited":"nothing","seen":[]}`;
/// - each kernel wait is answered nothing at its first poll.
#[test]
fn a_wait_in_the_wire_s_words_on_nothing_it_sees_is_answered_nothing_at_once() {
    let (_world, machine, _bells) = sent("spoken wait nothing", None);
    landed(act(&machine, "cy", None, "cy's seat", register("cy")));
    let cases = [
        (
            "cy",
            r#"{"as":{"seat":"agent/cy"},"of":{"message":"message-1"}}"#,
            message(),
        ),
        (
            "cy",
            r#"{"as":{"seat":"agent/cy"},"of":{"task":"task-1"}}"#,
            Thing::Task(id("task-1")),
        ),
        (
            "cy",
            r#"{"as":{"seat":"agent/cy"},"of":{"task":"task-9"}}"#,
            Thing::Task(id("task-9")),
        ),
        (
            "ana",
            r#"{"as":{"seat":"agent/ana"},"of":{"task":"task-9"}}"#,
            Thing::Task(id("task-9")),
        ),
    ];

    let answers: Vec<_> = (cases.into_iter())
        .map(|(who, line_of, thing)| {
            let wired = line(once(machine.waited(
                &super::who(who),
                &wire_read(line_of),
                None,
            )));
            let in_process = told(once(machine.wait(
                &principal(who),
                &reading(who, thing),
                None,
            )));
            (wired, in_process)
        })
        .collect();

    let nothing = || {
        (
            Some(Ok(r#"{"waited":"nothing","seen":[]}"#.to_owned())),
            Told::Nothing,
        )
    };
    assert_eq!(answers, [nothing(), nothing(), nothing(), nothing()]);
}

/// The owner's wait on a task, made as `"owner"`, is held as a seat's is, and ends when the task
/// ends; its wait on the message, which as no seat it does not see, is answered nothing.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1` of `message-1`; the follower
/// runs; the space's owner waits on `task-1` through the wire, as `"owner"`, and as the machine's
/// own wait made as the owner, each with no length stated, and on `message-1` through the wire, as
/// `"owner"`, for no time; bo takes `task-1`, then answers it, the follower polled after each
/// (§1.3, §4.5, §8.3).
///
/// Expected behavior:
/// - the wait on the message is answered `nothing`;
/// - both waits on the task are held after they begin and after the take;
/// - after the answer, the wire's is answered `ended`, with `task-1` closed, ended `completed` by
///   `answer`, in the words its sender's wait is answered, and the kernel's ended so.
#[test]
fn an_owner_s_wait_on_a_task_ends_when_the_task_ends() {
    let (_world, machine, bells) = sent("spoken owner's wait", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let read = wire_read(r#"{"as":"owner","of":{"task":"task-1"}}"#);
    let on_the_message = wire_read(r#"{"as":"owner","of":{"message":"message-1"}}"#);
    let kernel_read = OwnerRead {
        credential: Credential("owner".to_owned()),
        space: space(),
        of: Thing::Task(id("task-1")),
    };
    let (wire_owner, owner) = (super::who("owner"), principal("owner"));
    let the_message = line(once(machine.waited(&wire_owner, &on_the_message, Some(0))));
    let mut wired = pin!(machine.waited(&wire_owner, &read, None));
    let mut in_process = pin!(machine.wait_as_owner(&owner, &kernel_read, None));

    let begun = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_take = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_answer = (line(poll(wired.as_mut())), told(poll(in_process.as_mut())));

    assert_eq!(
        the_message,
        Some(Ok(r#"{"waited":"nothing","seen":[]}"#.to_owned()))
    );
    assert_eq!(begun, (None, Told::Held));
    assert_eq!(after_the_take, (None, Told::Held));
    assert_eq!(
        after_the_answer,
        (
            Some(Ok(ANSWERED.to_owned())),
            Told::Ended(vec![task_1(
                Position::Closed,
                Some(Ending::Completed(By::Answer))
            )])
        )
    );
}

/// A wait is made as a seat or as the owner; one made as the owner by a principal that is not the
/// owner is answered nothing, and one on a set stops as not built, at once. A wait on a seat in the
/// wire's words is the machine's (`waits/seat.rs`), where the machine's own wait on a seat stops.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`. Through the wire, each polled once: ana
/// waits on `message-1` made as `"owner"`; on the set `set-1`; and for no length on the seat
/// `agent/ana`, as `{"seat":"agent/ana"}`, which is also waited on as the machine's own wait.
///
/// Expected behavior:
/// - made as the owner, it is answered `nothing`: ana is not the space's owner;
/// - on a set, it stops as not built, saying the wire's `Seen` names no set;
/// - on a seat, the wire's is answered `not_ended`, her seat seen with nothing waiting, and the
///   machine's own stops as not built.
#[test]
fn a_wait_is_made_as_a_seat_and_one_on_a_set_stops() {
    let (_world, machine, _bells) = sent("spoken wait stops", None);
    let ana = super::who("ana");

    let owner = line(once(machine.waited(
        &ana,
        &wire_read(r#"{"as":"owner","of":{"message":"message-1"}}"#),
        None,
    )));
    let of_a_set = line(once(machine.waited(
        &ana,
        &wire_read(r#"{"as":{"seat":"agent/ana"},"of":{"set":"set-1"}}"#),
        None,
    )));
    let at_a_seat = line(once(machine.waited(
        &ana,
        &wire_read(r#"{"as":{"seat":"agent/ana"},"of":{"seat":"agent/ana"}}"#),
        Some(0),
    )));
    let in_process = told(once(machine.wait(
        &principal("ana"),
        &reading("ana", Thing::Seat(agent("ana"))),
        None,
    )));

    let not_built = |what: &str| Some(Err(Failed::NotBuilt(what.to_owned())));
    assert_eq!(
        owner,
        Some(Ok(r#"{"waited":"nothing","seen":[]}"#.to_owned()))
    );
    assert_eq!(
        of_a_set,
        not_built("a wait on a set: the wire's `Seen` names no set in this version")
    );
    let Told::Failed(Failed::NotBuilt(_)) = in_process else {
        panic!("the kernel's wait on a seat came to {in_process:?}");
    };
    let nothing_waits = r#"{"waited":"not_ended","seen":[{"seat":{"unattended":"0","gated":"0","waiting":[],"held":[]}}]}"#;
    assert_eq!(at_a_seat, Some(Ok(nothing_waits.to_owned())));
}

/// A wait in the wire's words until asked is answered `asked` once its task has a question open,
/// while a wait until the end beside it is still held.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1` of `message-1`; the follower
/// runs; ana waits through the wire on `task-1` and on `message-1` until asked, and on `task-1`
/// until the end, each with no length stated; bo takes `task-1`, then asks ana `which?` about it,
/// to be replied to by 3600, the follower polled after each.
///
/// Expected behavior:
/// - all three are held after they begin and after the take;
/// - after the question, both waits until asked are answered `asked`, seeing `task-1`
///   input-required, the question joined to it and its reply due by 3600, the wait on the message
///   naming the task by its id; the wait until the end is still held.
#[test]
fn a_wait_in_the_wire_s_words_until_asked_is_answered_asked_once_its_task_asks() {
    let (_world, machine, bells) = sent("spoken wait asked", None);
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let on_the_task = wire_read(r#"{"as":{"seat":"agent/ana"},"of":{"task":"task-1"}}"#);
    let on_the_message = wire_read(ON_THE_MESSAGE);
    let ana = super::who("ana");
    let mut task_asked = pin!(machine.waited_until(&ana, &on_the_task, (None, Until::Asked)));
    let mut message_asked = pin!(machine.waited_until(&ana, &on_the_message, (None, Until::Asked)));
    let mut task_ended = pin!(machine.waited_until(&ana, &on_the_task, (None, Until::Ended)));
    let mut polled = || {
        [&mut task_asked, &mut message_asked, &mut task_ended]
            .map(|waiting| line(poll(waiting.as_mut())))
    };

    let begun = polled();
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "take",
        take("task-1"),
    ));
    follows(follower.as_mut());
    let after_the_take = polled();
    let Stated::Send(stated) = send(agent("ana"), "which?") else {
        panic!("a send");
    };
    let question = Send {
        about: Some(Topic::Fact(Id("task-1".to_owned()))),
        reply_by: Some(Time(3600)),
        content: Digest("which?".to_owned()),
        ..stated
    };
    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "which?",
        Stated::Send(question),
    ));
    follows(follower.as_mut());
    let after_the_question = polled();

    assert_eq!(begun, [None, None, None]);
    assert_eq!(after_the_take, [None, None, None]);
    let asked = r#"{"waited":"asked","seen":[{"task":{"position":"input_required","unattended":false,"message":"message-1","joined_messages":["message-2"],"from":"agent/ana","to":"agent/bo","opened_at":"0","deadline":"1209600","reply_by":"3600","taken_on_at":"0","custodies":[{"seat":"agent/bo","taken_at":"0"}]}}]}"#.to_owned();
    assert_eq!(
        after_the_question,
        [Some(Ok(asked.clone())), Some(Ok(by_its_id(&asked))), None]
    );
}
