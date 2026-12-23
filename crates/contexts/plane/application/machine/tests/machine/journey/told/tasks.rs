// SPDX-License-Identifier: Apache-2.0
//! Which task each entry told is on: the one task among the facts it names, or none.

use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Stated};
use kernel::shape::machine::Referred;
use kernel::shape::seats::Places;
use munus_machine::Landed;
use wire::ActName;

use super::super::wait::bells::Bells;
use super::super::wait::{Nudged, act};
use super::{lands, told};
use crate::showing::{id, landed};
use crate::space::{World, agent, answer, answered, declare, lines, register, send, take};

/// Returns the word of each of `each`, with the task it is on.
fn on(each: &[Landed]) -> Vec<(ActName, Option<&str>)> {
    (each.iter())
        .map(|landed| (landed.act, landed.task.as_deref()))
        .collect()
}

/// Lands the owner's declaration of `agent` with two places a seat, then `bo`'s and `ana`'s takes
/// of theirs.
fn two_places(machine: &Nudged) {
    let mut declared = declare();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut declared {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    landed(act(machine, "owner", None, "declare", declared));
    landed(act(machine, "bo", None, "bo's seat", register("bo")));
    landed(act(machine, "ana", None, "ana's seat", register("ana")));
}

/// Returns `send`, made to go in two copies.
fn twice(mut stated: Stated) -> Stated {
    if let Stated::Send(send) = &mut stated {
        send.copies = 2;
    }
    stated
}

/// An entry is told on the one task among the facts it names, and on none where it names none or
/// several.
///
/// Scenario: the telling begins on a space with nothing in it; the owner declares `agent` with two
/// places a seat; `bo` and `ana` take theirs; ana sends `status?` to `agent/bo`, opening `task-1`;
/// bo takes it and answers it, which the plane's `end` follows; ana sends `ping?` to `agent/bo` in
/// two copies, opening two tasks of one message, and cancels that message.
///
/// Expected behavior:
/// - each entry's word and task are, asserted whole: the rule and the two takes of a seat on none;
///   the send, the take of the task, the answer and the `end` on `task-1`; the send of two copies
///   and its cancel, which each name both copies, on none.
#[test]
fn an_entry_is_told_on_the_one_task_it_names_and_on_none_where_it_names_none_or_several() {
    let world = World::new("on a task", lines());
    let machine = world.nudged(Bells::new(world.clock()));
    let through = answered(machine.present()).unwrap();
    two_places(&machine);
    lands(&machine, "ana", "status?", send(agent("bo"), "status?"));
    lands(&machine, "bo", "take", take("task-1"));
    lands(&machine, "bo", "answer", answer("task-1"));
    let ping = twice(send(agent("bo"), "ping?"));
    let copied = landed(act(&machine, "ana", Some(agent("ana")), "ping?", ping)).receipt;
    let Some(Referred::Message(message)) = copied.map(|receipt| receipt.refers) else {
        panic!("the send of two copies names no message");
    };
    let cancel = Stated::Cancel(Canceling::Message(message));
    lands(&machine, "ana", "cancel", cancel);

    let each = told(&machine, &through).unwrap();

    let one = Some("task-1");
    assert_eq!(
        on(&each),
        [
            (ActName::Rule, None),
            (ActName::Take, None),
            (ActName::Take, None),
            (ActName::Send, one),
            (ActName::Take, one),
            (ActName::Answer, one),
            (ActName::End, one),
            (ActName::Send, None),
            (ActName::Cancel, None),
        ]
    );
}

/// A cancel of a message is told on the one copy it ends where the message's other copies had
/// ended: the entry names only the copies still open.
///
/// Scenario: the owner declares `agent` with two places a seat; `bo` and `ana` take theirs; ana
/// sends `status?` to `agent/bo` in two copies, opening `task-1` and `task-2` of `message-1`
/// (§4.7); the telling begins; ana cancels `task-1` alone, then `message-1`.
///
/// Expected behavior:
/// - the two cancels are told, the first on `task-1` and the second on `task-2`, the one copy
///   still open, which it ended.
#[test]
fn a_cancel_of_a_message_with_one_copy_open_is_told_on_that_copy() {
    let world = World::new("one copy left", lines());
    let machine = world.nudged(Bells::new(world.clock()));
    two_places(&machine);
    let status = twice(send(agent("bo"), "status?"));
    landed(act(&machine, "ana", Some(agent("ana")), "status?", status));
    let through = answered(machine.present()).unwrap();
    let first = Stated::Cancel(Canceling::Task(id("task-1")));
    lands(&machine, "ana", "first", first);
    let rest = Stated::Cancel(Canceling::Message(id("message-1")));
    lands(&machine, "ana", "rest", rest);

    let each = told(&machine, &through).unwrap();

    let ended: Vec<Vec<&str>> = (each.iter())
        .map(|landed| {
            landed
                .ended
                .iter()
                .map(|ended| ended.task.as_str())
                .collect()
        })
        .collect();
    assert_eq!(
        on(&each),
        [
            (ActName::Cancel, Some("task-1")),
            (ActName::Cancel, Some("task-2")),
        ]
    );
    assert_eq!(ended, [["task-1"], ["task-2"]]);
}
