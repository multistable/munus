// SPDX-License-Identifier: Apache-2.0
//! The journey through the machine: one message from a send to its ending, which its sender
//! reads; and a send of the same content refused as a repeat while the first waits unattended, for
//! a day.

use kernel::project::{Seen, Thing};
use kernel::saying::task::Position;
use kernel::shape::act::Act;
use kernel::shape::ask::Verdict;
use kernel::shape::ledger::{Entry, Fact, Id};
use kernel::shape::machine::{Receipt, Referred};
use kernel::shape::parties::Author;
use kernel::shape::task::Task;
use kernel::shape::turn::{Item, Served};
use munus_machine::{Admission, Failed};

use crate::space::{DAY, World, agent, answer, declare, lines, principal, register, send, take};

mod missed;
mod spoken;
mod told;
pub mod wait;

/// The verdict of an act that landed; a failure names what it came to.
fn landed(came: Result<Admission, Failed>) -> Verdict {
    match came {
        Ok(Admission::Landed { verdict, .. }) => *verdict,
        other => panic!("the act did not land: {other:?}"),
    }
}

/// The code and the rule of an act refused, with the count of its refusals after it, and whether
/// anything was committed; a failure names what it came to.
fn refused(came: Result<Admission, Failed>) -> (String, Option<String>, u64, bool) {
    match came {
        Ok(Admission::Refused {
            verdict,
            at,
            counted,
        }) => match verdict.act {
            Err(refusal) => (
                refusal.code.0,
                refusal.rule.map(|rule| rule.0),
                counted,
                at.is_some(),
            ),
            Ok(entry) => panic!("a refusal with an entry: {entry:?}"),
        },
        other => panic!("the act was not refused: {other:?}"),
    }
}

/// The task among a verdict's facts.
fn task(verdict: &Verdict) -> Task {
    verdict
        .facts
        .iter()
        .find_map(|fact| match fact {
            Fact::Task(task) => Some(task.clone()),
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .unwrap()
}

/// An id.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// One message goes from a send to its ending, which its sender reads.
///
/// Scenario: on the embedded store in memory, a space whose lines are the kit's defaults (§6.7)
/// declares the role `agent`; `bo` and `ana` each take a seat of it; `ana` sends to `agent/bo`;
/// `bo` takes the task and answers it (§4.3, §4.5); then `ana`, as `agent/ana`, reads the task,
/// her seat's head and her seat (§4.6, §8.3).
///
/// Expected behavior:
/// - each act lands, and the ledger reads back the seven entries their verdicts made, whole and
///   in revision order, of the anchor's first generation, the last the plane's `end` of the task;
/// - each act's content is kept with its own entry, and the plane's `end`, which no client made,
///   keeps none;
/// - the send's receipt names the task, admitted;
/// - `ana` reads the task as the answer's verdict left it: closed, ended `completed` by `answer`;
/// - `ana`'s head reads `joined` with the answer's message, then `ending` with the task;
/// - `ana`'s seat reads no task unattended and none gated, as the store counts them.
#[test]
fn one_message_goes_from_a_send_to_its_ending_which_its_sender_reads() {
    let mut world = World::new("journey", lines());

    let rule = landed(world.act("owner", None, declare()));
    let bo = landed(world.act("bo", None, register("bo")));
    let ana = landed(world.act("ana", None, register("ana")));
    let sent = landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));
    let taken = landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let answered = landed(world.act("bo", Some(agent("bo")), answer("task-1")));
    let made: Vec<Entry> = [&rule, &bo, &ana, &sent, &taken, &answered]
        .iter()
        .flat_map(|verdict| verdict.entries().cloned())
        .collect();
    let ledger = world.ledger();
    let read = |thing| world.read("ana", agent("ana"), thing);

    assert_eq!(ledger, made);
    let content = b"content".to_vec();
    assert_eq!(
        world.contents(),
        (1..=6)
            .map(|act| (format!("act-{act}"), content.clone()))
            .chain([("end:task-1/completed:1:1".to_owned(), Vec::new())])
            .collect::<Vec<_>>()
    );
    assert_eq!(
        ledger
            .iter()
            .map(|entry| (entry.generation.0, entry.revision.0))
            .collect::<Vec<_>>(),
        (1..=7).map(|revision| (1, revision)).collect::<Vec<_>>()
    );
    assert_eq!(
        ledger.last().map(|entry| entry.id.clone()),
        Some(id("end:task-1/completed:1:1"))
    );
    assert_eq!(
        sent.receipt,
        Some(Receipt {
            refers: Referred::One(id("task-1")),
            outcome: Some(kernel::shape::ledger::Outcome::Admitted),
            wake: None,
            incarnation: None,
        })
    );
    assert_eq!(
        read(Thing::Task(id("task-1"))),
        Ok(Seen::Task {
            task: task(&answered),
            position: Position::Closed,
            unattended: false,
            showings: 0,
        })
    );
    assert_eq!(
        read(Thing::Head(agent("ana"))),
        Ok(Seen::Head(vec![
            Served {
                seat: agent("ana"),
                word: Item::Joined,
                fact: id("message-2"),
            },
            Served {
                seat: agent("ana"),
                word: Item::Ending,
                fact: id("task-1"),
            },
        ]))
    );
    assert_eq!(
        read(Thing::Seat(agent("ana"))),
        Ok(Seen::Seat {
            unattended: 0,
            gated: 0,
            vacant: false,
        })
    );
}

/// A send of the same content, from the same seat to the same seat, is refused as a repeat while
/// an earlier one waits unattended within a day, and lands once none does.
///
/// Scenario: the journey's space, whose `repeats` line counts over a day (§6.7); `ana` sends
/// `status?` to `agent/bo`, and again at once; `bo` takes and answers the first, and `ana` sends
/// again, which lands; she sends a fourth at once, and a fifth a day and a second later, while
/// the third's task still waits.
///
/// Expected behavior:
/// - the second send is refused `repeat` under `repeats`, counted once, and commits nothing; `bo`'s seat reads
///   one task unattended;
/// - the third lands once the first is answered: a task that leaves `unattended` leaves the
///   count (§1.4);
/// - the fourth is refused so, the second refusal counted; the fifth lands, since the
///   window holds the third no longer.
#[test]
fn a_repeat_is_refused_while_an_earlier_send_waits_unattended_within_a_day() {
    let mut world = World::new("repeats", lines());
    landed(world.act("owner", None, declare()));
    landed(world.act("bo", None, register("bo")));
    landed(world.act("ana", None, register("ana")));
    let again =
        |world: &mut World| world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    landed(again(&mut world));
    let second = refused(again(&mut world));
    let waiting = world.read("bo", agent("bo"), Thing::Seat(agent("bo")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), answer("task-1")));
    let third = again(&mut world);
    let fourth = refused(again(&mut world));
    world.at(DAY + 1);
    let fifth = again(&mut world);

    let opened = |verdict: Verdict| verdict.receipt.map(|receipt| receipt.refers);
    assert_eq!(
        second,
        ("repeat".to_owned(), Some("repeats".to_owned()), 1, false)
    );
    assert_eq!(
        waiting,
        Ok(Seen::Seat {
            unattended: 1,
            gated: 0,
            vacant: false,
        })
    );
    assert_eq!(opened(landed(third)), Some(Referred::One(id("task-2"))));
    assert_eq!(
        fourth,
        ("repeat".to_owned(), Some("repeats".to_owned()), 2, false)
    );
    assert_eq!(opened(landed(fifth)), Some(Referred::One(id("task-3"))));
}

/// An answer on a task nobody took lands the take on its way and the answer as one act: both of
/// its author, under its one id, each at its place, and the ledger holds them in that order.
///
/// Scenario: on the embedded store in memory, the owner declares `agent`, `bo` and `ana` each take
/// a seat of it, and `ana` sends to `agent/bo`; `bo` answers the task without taking it first, so
/// the answer lands the take (§8.4, rule 3; §9, clause 3; §11, P7: one act for each author and id,
/// its entries in their order).
///
/// Expected behavior:
/// - the answer lands, its verdict holding the take it landed and then the answer;
/// - the ledger holds the take and the answer under the answer's id, `act-5`, both `bo`'s at
///   `agent/bo`, in that order, and then the plane's end of the task.
#[test]
fn an_answer_on_a_task_nobody_took_lands_its_take_and_itself_as_one_act() {
    let mut world = World::new("landing", lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        landed(world.act(who, None, stated));
    }
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));

    let answered = landed(world.act("bo", Some(agent("bo")), answer("task-1")));

    let acts = |entries: Vec<Entry>| -> Vec<(Author, Act)> {
        (entries.into_iter())
            .filter(|entry| entry.id == id("act-5"))
            .map(|entry| (entry.author, entry.act))
            .collect()
    };
    let bo = Author::Principal {
        principal: principal("bo"),
        seat: agent("bo"),
        capacity: None,
        chain: Vec::new(),
    };
    let mine = vec![(bo.clone(), Act::Take), (bo, Act::Answer)];
    assert_eq!(acts(answered.entries().cloned().collect()), mine);
    let ledger = world.ledger();
    assert_eq!(acts(ledger.clone()), mine);
    assert_eq!(
        ledger.last().map(|entry| entry.id.clone()),
        Some(id("end:task-1/completed:1:1"))
    );
}
