// SPDX-License-Identifier: Apache-2.0
//! Which task each entry told is on: the one task among the facts it names, or none.

use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Stated};
use kernel::shape::machine::Referred;
use kernel::shape::seats::Places;
use munus_machine::Landed;
use wire::ActName;

use super::super::wait::act;
use super::super::wait::bells::Bells;
use super::{lands, told};
use crate::showing::landed;
use crate::space::{World, agent, answer, answered, declare, lines, register, send, take};

/// Returns the word of each of `each`, with the task it is on.
fn on(each: &[Landed]) -> Vec<(ActName, Option<&str>)> {
    (each.iter())
        .map(|landed| (landed.act, landed.task.as_deref()))
        .collect()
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
    let mut declared = declare();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut declared {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    landed(act(&machine, "owner", None, "declare", declared));
    landed(act(&machine, "bo", None, "bo's seat", register("bo")));
    landed(act(&machine, "ana", None, "ana's seat", register("ana")));
    lands(&machine, "ana", "status?", send(agent("bo"), "status?"));
    lands(&machine, "bo", "take", take("task-1"));
    lands(&machine, "bo", "answer", answer("task-1"));
    let mut twice = send(agent("bo"), "ping?");
    if let Stated::Send(send) = &mut twice {
        send.copies = 2;
    }
    let copied = landed(act(&machine, "ana", Some(agent("ana")), "ping?", twice)).receipt;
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
