// SPDX-License-Identifier: Apache-2.0
//! A fault met inside a decision: each call answers it as the fault it is, from its first
//! conversation, and never decides again until its tries are spent, which would answer the store's
//! `unavailable`, a call a client sends again. Here a store whose rows no spelling reads back, met
//! by each call; each other place the machine finds a fault, one test each: the decider's own and
//! the conversation's in `decided`, a value the store holds that does not fit in `kept`, what a
//! read finds missing in `read`, and the follower's feed in `fed`.

mod decided;
mod fed;
mod kept;
mod read;

use kernel::admit::pull::Fetch;
use kernel::project::{Read, Reader, Thing};
use kernel::saying::turn::Pull;
use kernel::shape::ledger::Id;
use kernel::shape::parties::Credential;
use munus_machine::Failed;

use crate::journey::wait::{message, reading, sent};
use crate::space::{Store, agent, answered, made, name, principal, send};

/// What `call` came to through `store`, and how many times it read the store's time: one for each
/// try, at the least, so one where the call never decided again.
pub fn tried<T>(store: &Store, call: impl FnOnce() -> T) -> (T, usize) {
    let before = store.times();
    let came = call();
    (came, store.times() - before)
}

/// A fault met inside a decision is answered as that fault, from the call's first conversation,
/// and never as the store's `unavailable`.
///
/// Scenario: a space where `ana` has sent `status?` to `agent/bo`, due at 5, the clock at 5; the
/// store then answers every read by an index with bytes that no spelling reads back, so that each
/// conversation meets a fault at its first such read. Through the machine: `ana` sends `ping?` to
/// `agent/bo`; `bo` reads his seat; `ana` waits on `message-1`; `bo` pulls `task-1` in the turn
/// `u1`; and the courier passes over the space. The reads each call makes are counted.
///
/// Expected behavior:
/// - each of the five fails as a fault;
/// - each read the store as one conversation does up to its first fault, its first round's reads
///   by id gathered into one read before the rest: the act three times and the others twice, where
///   a call decided again until its tries were spent would read it 64 times at least.
#[test]
fn a_fault_inside_a_decision_is_answered_as_that_fault_and_never_decided_again() {
    let (world, machine, _bells) = sent("faulted", Some(5));
    world.at(5);
    let (ana, bo) = (principal("ana"), principal("bo"));
    let ping = made(
        "ana",
        Some(agent("ana")),
        "ping?",
        send(agent("bo"), "ping?"),
    );
    let seat = Read {
        reader: Reader {
            credential: Credential("bo".to_owned()),
            seat: agent("bo"),
            capacity: None,
        },
        of: Thing::Seat(agent("bo")),
    };
    let pull = Pull {
        credential: Credential("bo".to_owned()),
        seat: agent("bo"),
        at: agent("bo"),
        turn: name("u1"),
        fetch: vec![Id("task-1".to_owned())],
    };
    machine.store().twist().garble_rows();
    let counted = |call: &dyn Fn() -> Option<Failed>| {
        let before = machine.store().reads();
        let failed = call();
        let fault = matches!(failed, Some(Failed::Fault(_)));
        (fault, machine.store().reads() - before)
    };

    let calls = [
        counted(&|| answered(machine.admit(&ana, &ping, b"content")).err()),
        counted(&|| answered(machine.read(&bo, &seat)).err()),
        counted(&|| answered(machine.wait(&ana, &reading("ana", message()), None)).err()),
        counted(&|| answered(machine.signal::<Fetch>(&bo, &pull)).err()),
        counted(&|| answered(machine.react()).err()),
    ];

    assert_eq!(
        calls,
        [(true, 3), (true, 2), (true, 2), (true, 2), (true, 2)]
    );
}
