// SPDX-License-Identifier: Apache-2.0
//! What the kernel's lookup met where a check refuses it, and the refusal is not built, as the
//! machine says it: a refusal not built, in the case of what was met and the kernel's words.

use kernel::acts::{Asking, Canceling, Stated};
use kernel::saying::ask::{Addition, Member};
use kernel::saying::send::{Send, Topic};
use kernel::shape::ledger::Id;
use munus_machine::{Case, Failed, Refuses};

use crate::space::{World, agent, declare, lines, register, send, take};

/// An id.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The machine's stop in `case`, in the kernel's `words`.
fn refused(case: Case, words: &str) -> Failed {
    Failed::Refuses(Refuses {
        case,
        words: words.to_owned(),
    })
}

/// Each lookup that meets what its check refuses comes out of the machine as a refusal not built,
/// in the case of what it met and in the kernel's words, and writes nothing.
///
/// Scenario: a space that declares `agent`, where `bo` and `ana` take their seats. Then `bo` takes
/// `task-9`, which no task has; `ana` adds `agent/bo` to `set-9`, which no set has; the owner, as
/// no seat, cancels `message-9`, which no message has; and `ana` sends to `agent/bo` about `hold-1`,
/// bo's registration, a fact no message is about (§4.3, §8.1).
///
/// Expected behavior:
/// - the take stops in the case `Task`, "an act on a task that does not exist";
/// - the addition in the case `Set`, "an act on a set that does not exist";
/// - the cancel in the case `Message`, "an act on a message that does not exist";
/// - the send in the case `Thread`, "a message about a fact that is no task, set or message";
/// - the ledger reads as before them.
#[test]
fn each_lookup_that_meets_what_its_check_refuses_stops_in_its_case() {
    let mut world = World::new("missed", lines());
    for (who, act) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(world.act(who, None, act).is_ok());
    }
    let before = world.ledger();
    let addition = Stated::Ask(Asking::Addition(Addition {
        set: id("set-9"),
        members: vec![Member::Seat(agent("bo"))],
    }));
    let Stated::Send(sent) = send(agent("bo"), "about your hold") else {
        panic!("a send");
    };
    let about = Stated::Send(Send {
        about: Some(Topic::Fact(id("hold-1"))),
        ..sent
    });

    let stopped = [
        world.act("bo", Some(agent("bo")), take("task-9")),
        world.act("ana", Some(agent("ana")), addition),
        world.act(
            "owner",
            None,
            Stated::Cancel(Canceling::Message(id("message-9"))),
        ),
        world.act("ana", Some(agent("ana")), about),
    ]
    .map(|came| came.map(|_| ()));

    assert_eq!(
        stopped,
        [
            Err(refused(Case::Task, "an act on a task that does not exist")),
            Err(refused(Case::Set, "an act on a set that does not exist")),
            Err(refused(
                Case::Message,
                "an act on a message that does not exist"
            )),
            Err(refused(
                Case::Thread,
                "a message about a fact that is no task, set or message"
            )),
        ]
    );
    assert_eq!(world.ledger(), before);
}
