// SPDX-License-Identifier: Apache-2.0
//! The anchor by blocks: it is written once a block of steps and never on a read, and a machine
//! that stops in the middle of a block leaves the one after it no id and no revision to make
//! again, since what a machine loads of its anchor it takes as used (§1.1; §9, clause 3).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use kernel::acts::{Canceling, Stated};
use kernel::project::{Read, Reader, Thing};
use kernel::saying::send::Addressed;
use kernel::shape::ledger::{Fact, Id, Name};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use munus_machine::{Admission, BLOCK, Failed, Machine};
use store::{Anchor, Error};
use store_embedded::Embedded;

use super::seated;
use crate::moving::Point;
use crate::space::{Hands, Store, World, agent, answered, declare, lines, made, principal, send};

/// What a landed send opened, by its receipt; none where it did not land.
fn opened(sent: &Result<Admission, Failed>) -> Option<Referred> {
    match sent {
        Ok(Admission::Landed { verdict, .. }) => {
            (verdict.receipt.as_ref()).map(|receipt| receipt.refers.clone())
        }
        Ok(_) | Err(_) => None,
    }
}

/// The task `task-<n>`, as a receipt refers to it.
fn task(n: u64) -> Referred {
    Referred::One(Id(format!("task-{n}")))
}

/// A send of `content` to the selection of `agent/s0` to `agent/s<count - 1>`, which opens a
/// task at each.
fn to_each(count: u64, content: &str) -> Stated {
    let Stated::Send(mut sending) = send(agent("s0"), content) else {
        panic!("a send is a send");
    };
    sending.to = Addressed::Selection((0..count).map(|n| agent(&format!("s{n}"))).collect());
    Stated::Send(sending)
}

/// `ana`'s send under `id` of `content` to `agent/bo`, through `machine`.
fn sent_by(
    machine: &Machine<Embedded<Hands>, crate::moving::Shared>,
    id: &str,
    content: &str,
) -> Result<Admission, Failed> {
    let sending = made("ana", Some(agent("ana")), id, send(agent("bo"), content));
    answered(machine.admit(&principal("ana"), &sending, b"content"))
}

/// The anchor is written once a block of sends, and a read writes nothing of it.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat; then `ana`
/// sends `agent/bo` two blocks of messages and one more, each saying a text of its own, each one
/// entry, one task and one message; then `bo` reads his seat.
///
/// Expected behavior:
/// - every send lands;
/// - the anchor was asked three advances over the sends: at the first, which made the space's
///   first task and message, and at the first send past each block;
/// - the read asked it none.
#[test]
fn the_anchor_is_written_once_a_block_and_never_on_a_read() {
    let mut world = seated("by blocks");
    let before = world.anchor().advances();

    let sends = 2 * BLOCK + 1;
    let landed = (1..=sends)
        .map(|n| {
            world.act(
                "ana",
                Some(agent("ana")),
                send(agent("bo"), &format!("m{n}")),
            )
        })
        .filter(|sent| matches!(sent, Ok(Admission::Landed { .. })))
        .count();
    let after_sends = world.anchor().advances();
    let read = world.read("bo", agent("bo"), Thing::Seat(agent("bo")));

    assert_eq!(u64::try_from(landed), Ok(sends));
    assert_eq!(after_sends - before, 3);
    assert!(read.is_ok(), "{read:?}");
    assert_eq!(world.anchor().advances(), after_sends);
}

/// A machine stopped in the middle of a block leaves the next no id and no revision to make again:
/// it takes what it reads of the anchor as used, and goes on past it.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat; `ana`
/// sends `agent/bo` three messages through its machine, which then stops in the middle of the
/// block it reserved; another machine starts on the same store and anchor, and she sends three more
/// through it.
///
/// Expected behavior:
/// - the first three open `task-1` to `task-3`;
/// - the next three open the three tasks past the block the first machine reserved, `task-65` to
///   `task-67`;
/// - the ledger's revisions each follow the one before, none twice.
#[test]
fn a_machine_stopped_in_the_middle_of_a_block_leaves_no_id_or_revision_to_make_again() {
    let mut world = seated("stopped");
    let first: Vec<Option<Referred>> = (1..=3)
        .map(|n| {
            opened(&world.act(
                "ana",
                Some(agent("ana")),
                send(agent("bo"), &format!("m{n}")),
            ))
        })
        .collect();

    let started = world.another();
    let then: Vec<Option<Referred>> = (4..=6)
        .map(|n| opened(&sent_by(&started, &format!("again-{n}"), &format!("m{n}"))))
        .collect();

    assert_eq!(first, [1, 2, 3].map(|n| Some(task(n))));
    assert_eq!(then, [1, 2, 3].map(|n| Some(task(BLOCK + n))));
    let revisions: Vec<u64> = (world.ledger().iter())
        .map(|entry| entry.revision.0)
        .collect();
    assert!(
        revisions.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "{revisions:?}"
    );
}

/// An advance whose count another writer passed is refused, and the act decided again past that
/// writer's block, so that two machines never make one id.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat; `ana`
/// sends `agent/bo` a message through her machine, which reserves the block of tasks from
/// `task-1`; another machine starts on the same store and anchor, and `ana` sends `agent/bo`
/// another through it, which reserves the block after; then she sends one message to a selection
/// of 70 seats through her first machine, which needs more tasks than her block holds.
///
/// Expected behavior:
/// - the first opens `task-1`, the second the first task past the first block;
/// - the send to the selection lands: none of its tasks is one the other machine made.
#[test]
fn an_advance_another_writer_passed_is_decided_again_past_its_block() {
    let mut world = seated("passed by a block");
    let first = world.act("ana", Some(agent("ana")), send(agent("bo"), "m1"));
    let other = world.another();
    let second = sent_by(&other, "other-1", "m2");

    let selected = world.act("ana", Some(agent("ana")), to_each(70, "to all"));

    assert_eq!(opened(&first), Some(task(1)));
    assert_eq!(opened(&second), Some(task(BLOCK + 1)));
    assert!(
        matches!(selected, Ok(Admission::Landed { .. })),
        "{selected:?}"
    );
}

/// A landing of the same machine between a conversation's start and its first read takes the ids
/// the conversation would make, which then decides again and makes the next.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it; as `ana` sends `status?` to `agent/bo` through it, the same machine
/// lands `bo`'s send of `hello` to `agent/ana` after her conversation began and before its first
/// read.
///
/// Expected behavior:
/// - `bo`'s send opens `task-1`;
/// - hers lands after it, and opens `task-2`.
#[test]
fn a_landing_of_the_same_machine_before_a_first_read_leaves_the_next_ids() {
    let world = seated("claimed");
    let machine: Arc<Machine<Store, crate::moving::Shared>> = Arc::new(world.restarted());
    let inner = Arc::downgrade(&machine);
    let his = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&his);
    machine.store().arm(Point::Read(0), move || {
        if let Some(machine) = inner.upgrade() {
            let hello = made(
                "bo",
                Some(agent("bo")),
                "bo's send",
                send(agent("ana"), "hello"),
            );
            let came = answered(machine.admit(&principal("bo"), &hello, b"content"));
            *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(came);
        }
    });

    let status = made(
        "ana",
        Some(agent("ana")),
        "ana's send",
        send(agent("bo"), "status?"),
    );
    let hers = answered(machine.admit(&principal("ana"), &status, b"content"));

    let his = his.lock().unwrap_or_else(PoisonError::into_inner).take();
    assert_eq!(his.as_ref().and_then(opened), Some(task(1)));
    assert_eq!(opened(&hers), Some(task(2)));
}

/// An advance answered after the machine loaded its anchor again leaves the machine to load it
/// once more, since the load may have read the anchor before the advance and would hold the ids
/// the advance's step made as its own.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat, served by
/// a machine started on it; as `ana` sends `status?` to `agent/bo` through it, the space's first
/// send, and just before her advance of the anchor, the anchor refuses the advance of `bo`'s send
/// of `hello` to `agent/ana` through the same machine as unavailable, which drops what the
/// machine held of its anchor, and `bo` then reads his seat, which loads it again. Then `ana`
/// sends `again?` to `agent/bo`.
///
/// Expected behavior:
/// - `bo`'s send fails as the anchor's refusal, unavailable;
/// - her first send opens `task-1`;
/// - her second opens the first task past the block her first reserved, `task-65`.
#[test]
fn an_advance_answered_after_a_load_leaves_the_machine_to_load_again() {
    let world = seated("loaded between");
    let machine: Arc<Machine<Store, crate::moving::Shared>> = Arc::new(world.restarted());
    let (inner, anchor) = (Arc::downgrade(&machine), world.anchor().clone());
    let his = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&his);
    world.anchor().arm(move || {
        let Some(machine) = inner.upgrade() else {
            return;
        };
        anchor.refuse(Error::Unavailable);
        let hello = made(
            "bo",
            Some(agent("bo")),
            "bo's send",
            send(agent("ana"), "hello"),
        );
        let came = answered(machine.admit(&principal("bo"), &hello, b"content"));
        *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(came);
        let seat = Read {
            reader: Reader {
                credential: Credential("bo".to_owned()),
                seat: agent("bo"),
                capacity: None,
            },
            of: Thing::Seat(agent("bo")),
        };
        assert!(answered(machine.read(&principal("bo"), &seat)).is_ok());
    });

    let status = made(
        "ana",
        Some(agent("ana")),
        "ana's send",
        send(agent("bo"), "status?"),
    );
    let first = answered(machine.admit(&principal("ana"), &status, b"content"));
    let again = made(
        "ana",
        Some(agent("ana")),
        "ana's again",
        send(agent("bo"), "again?"),
    );
    let second = answered(machine.admit(&principal("ana"), &again, b"content"));

    let his = his.lock().unwrap_or_else(PoisonError::into_inner).take();
    assert_eq!(his, Some(Err(Failed::Store(Error::Unavailable))));
    assert_eq!(opened(&first), Some(task(1)));
    assert_eq!(opened(&second), Some(task(BLOCK + 1)));
}

/// A space made after a conversation found it unmade is served: what the machine held of its
/// anchor before the making is read again.
///
/// Scenario: a space whose anchor holds no generation of it; the owner declares `agent` through
/// its machine; the machine makes the space; the owner declares `agent` again.
///
/// Expected behavior:
/// - the first declaration stops as not built, and lands nothing;
/// - the second lands.
#[test]
fn a_space_made_after_a_conversation_found_it_unmade_is_served() {
    let mut world = World::unanchored("made late", lines());

    let unmade = world.act("owner", None, declare());
    answered(world.machine.make()).unwrap();
    let made = world.act("owner", None, declare());

    assert!(matches!(unmade, Err(Failed::NotBuilt(_))), "{unmade:?}");
    assert!(matches!(made, Ok(Admission::Landed { .. })), "{made:?}");
}

/// What the ids and the revisions of a space came to over its steps: the head's revision, and the
/// highest number of each kind of id made, by the kind's word.
#[derive(Default)]
struct Made {
    /// The revision of the last step landed.
    head: u64,
    /// The highest id of each kind made, by its word.
    highest: BTreeMap<Name, u64>,
}

impl Made {
    /// Holds what `landed` landed at and made, and returns the task it opened, where it opened
    /// one.
    fn landed(&mut self, landed: &Result<Admission, Failed>) -> Option<Id> {
        let Ok(Admission::Landed { at, verdict }) = landed else {
            panic!("every step lands: {landed:?}");
        };
        self.head = self.head.max(at.revision.0);
        let messages = (verdict.facts.iter()).filter_map(|fact| {
            if let Fact::Message(message) = fact {
                Some(message.id.clone())
            } else {
                None
            }
        });
        let task = opened(landed).and_then(|referred| match referred {
            Referred::One(id) => Some(id),
            Referred::Message(_) | Referred::Plan(_) => None,
        });
        for id in messages.chain(task.clone()) {
            let (word, number) = id.0.rsplit_once('-').expect("an id the plane made");
            let number: u64 = number
                .parse()
                .expect("an id the plane made ends in its number");
            let highest = self.highest.entry(Name(word.to_owned())).or_default();
            *highest = (*highest).max(number);
        }
        task
    }

    /// Asserts that the anchor `world` holds, as read from it, is at or past the head and past
    /// every id made, after the step `step`.
    fn held(&self, world: &World, step: &str) {
        let anchored = answered(world.anchor().read()).unwrap();
        let space = crate::space::space();
        let issued = anchored.issued.get(&space).map_or(0, |issued| issued.0);
        assert!(
            issued >= self.head,
            "after {step}: issued {issued}, head {}",
            self.head
        );
        for (word, highest) in &self.highest {
            let count = (anchored.counts.get(&(space.clone(), word.clone()))).copied();
            assert!(
                count.is_some_and(|count| count >= *highest),
                "after {step}: the count of {} at {count:?}, {highest} made",
                word.0
            );
        }
    }
}

/// Sends `agent/bo` two blocks of messages and two more, each canceled after it, through the
/// world's machine, or, where `other` is given, through it and `other` in turn, holding the anchor
/// after each step; and returns what the steps made.
fn each_step_held(
    world: &mut World,
    other: Option<&Machine<Embedded<Hands>, crate::moving::Shared>>,
) -> Made {
    let mut made = Made::default();
    for n in 1..=2 * BLOCK + 2 {
        let through = other.filter(|_| n % 2 == 0);
        let content = format!("m{n}");
        let sent = if let Some(other) = through {
            sent_by(other, &format!("other-{n}"), &content)
        } else {
            world.act("ana", Some(agent("ana")), send(agent("bo"), &content))
        };
        let task = made.landed(&sent).expect("a send opens a task");
        made.held(world, &format!("send {n}"));
        let cancel = Stated::Cancel(Canceling::Task(task));
        let canceled = if let Some(other) = through {
            let cancel =
                crate::space::made("ana", Some(agent("ana")), &format!("cancel-{n}"), cancel);
            answered(other.admit(&principal("ana"), &cancel, b"content"))
        } else {
            world.act("ana", Some(agent("ana")), cancel)
        };
        made.landed(&canceled);
        made.held(world, &format!("cancel {n}"));
    }
    made
}

/// The anchor stands at or past the head and every id made after each step of one machine, as
/// the revisions run ahead of the ids across blocks of both.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat; `ana`
/// sends `agent/bo` a message and cancels the task it opened, 130 times, so that each send makes
/// one message and one task and lands one entry, and each cancel lands one entry and makes no id:
/// the revisions pass four blocks, the ids of each kind two. After every step the anchor is read
/// as it stands.
///
/// Expected behavior:
/// - every step lands;
/// - after each, the highest revision issued is at or past the ledger's last revision;
/// - after each, the count of messages and of tasks is at or past the highest of its kind made.
#[test]
fn the_anchor_stands_past_the_head_and_every_id_after_each_step_of_one_machine() {
    let mut world = seated("held past");

    let made = each_step_held(&mut world, None);

    assert_eq!(
        made.highest.values().copied().collect::<Vec<_>>(),
        [2 * BLOCK + 2; 2]
    );
}

/// The anchor stands at or past the head and every id made after each step of two machines that
/// take turns on one store and anchor, as the revisions run ahead of the ids.
///
/// Scenario: the space where the owner declared `agent` and `bo` and `ana` took a seat; `ana`
/// sends `agent/bo` a message and cancels the task it opened, 130 times, by turns through the
/// world's machine and through another on its store and anchor, each send and its cancel through
/// the same machine. After every step the anchor is read as it stands.
///
/// Expected behavior:
/// - every step lands;
/// - after each, the highest revision issued is at or past the ledger's last revision;
/// - after each, the count of messages and of tasks is at or past the highest of its kind made.
#[test]
fn the_anchor_stands_past_the_head_and_every_id_after_each_step_of_two_machines() {
    let mut world = seated("held past by two");

    let other = world.another();
    let made = each_step_held(&mut world, Some(&other));

    assert_eq!(made.highest.len(), 2);
}
