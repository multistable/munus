// SPDX-License-Identifier: Apache-2.0
//! What is told of many messages that join one task, of two authors' acts under one id, and of a
//! cancel that ends several copies of one message.

use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Stated};
use kernel::shape::seats::Places;
use munus_machine::Landed;
use wire::{ActName, Ending};

use super::super::wait::bells::Bells;
use super::super::wait::{act, sent};
use super::{ended, lands, said, told, word};
use crate::showing::{id, landed};
use crate::space::{World, agent, answered, declare, lines, register, send, take};

/// Returns the ids each of `each` opened.
fn opened(each: &[Landed]) -> Vec<Vec<String>> {
    each.iter().map(|landed| landed.opened.clone()).collect()
}

/// Many messages that joined one task, told late, cost the store a few reads each, however many
/// joined after them: each is found among the task's messages, read in one call.
///
/// Scenario: `bo` took `task-1`; the telling begins; ana and bo say twelve words about the task in
/// turn, and only then is it all told, the store counting its reads from there.
///
/// Expected behavior:
/// - each word opened its own message, `message-2` to `message-13`, in their order;
/// - the store was read 35 times: three for each word, the task, its last message and the rest,
///   and two for the last word, its own message being the last.
#[test]
fn many_joins_told_late_cost_a_few_reads_each() {
    let (_world, machine, _bells) = sent("told after many", None);
    lands(&machine, "bo", "take", take("task-1"));
    let through = answered(machine.present()).unwrap();
    for number in 0..12 {
        let (who, to) = if number % 2 == 0 {
            ("ana", "bo")
        } else {
            ("bo", "ana")
        };
        lands(&machine, who, &format!("word {number}"), word(to, "a word"));
    }
    let before = machine.store().reads();

    let each = told(&machine, &through).unwrap();

    let reads = machine.store().reads() - before;
    let messages: Vec<Vec<String>> = (2..14).map(|n| vec![format!("message-{n}")]).collect();
    assert_eq!(opened(&each), messages);
    assert_eq!(reads, 35);
}

/// Two authors' acts under one id, each a word about one task, are each told with its own message:
/// an act's id is its author's, so the message is found by its act and its author.
///
/// Scenario: `bo` took `task-1`; the telling begins; ana says a word about the task under the id
/// `word`, and bo one back under the same id; then both are told.
///
/// Expected behavior:
/// - ana's word opened `message-2` and bo's `message-3`, each to the role `agent`.
#[test]
fn two_authors_acts_under_one_id_are_each_told_with_its_own_message() {
    let (_world, machine, _bells) = sent("one id, two authors", None);
    lands(&machine, "bo", "take", take("task-1"));
    let through = answered(machine.present()).unwrap();
    lands(&machine, "ana", "word", word("bo", "a word"));
    lands(&machine, "bo", "word", word("ana", "a word back"));

    let each = told(&machine, &through).unwrap();

    let to: Vec<&[String]> = each.iter().map(|landed| landed.to.as_slice()).collect();
    assert_eq!(opened(&each), [["message-2"], ["message-3"]]);
    assert_eq!(to, [["agent"], ["agent"]]);
}

/// A cancel of a message with two copies ends both in its one entry, and each is told.
///
/// Scenario: the owner declares `agent` with two places a seat; `bo` and `ana` take theirs; ana
/// sends `status?` to `agent/bo` in two copies, opening `task-1` and `task-2` of `message-1`
/// (§4.7); the telling begins; at 15 ana cancels `message-1`.
///
/// Expected behavior:
/// - the one entry told is the cancel, on no one task, which ended `task-1` and `task-2`, each
///   canceled with no detail after 15 seconds, in that order.
#[test]
fn a_cancel_of_two_copies_ends_each_in_its_one_entry() {
    let world = World::new("two copies canceled", lines());
    let machine = world.nudged(Bells::new(world.clock()));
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
    let mut twice = send(agent("bo"), "status?");
    if let Stated::Send(send) = &mut twice {
        send.copies = 2;
    }
    landed(act(&machine, "ana", Some(agent("ana")), "status?", twice));
    let through = answered(machine.present()).unwrap();
    world.at(15);
    let cancel = Stated::Cancel(Canceling::Message(id("message-1")));
    lands(&machine, "ana", "cancel", cancel);

    let each = told(&machine, &through).unwrap();

    let both = [
        ended("task-1", Ending::Canceled, None, 15),
        ended("task-2", Ending::Canceled, None, 15),
    ];
    let canceled = Landed {
        ended: both.concat(),
        ..said(&world, 5, ActName::Cancel, Some("agent"))
    };
    assert_eq!(each, [canceled]);
}
