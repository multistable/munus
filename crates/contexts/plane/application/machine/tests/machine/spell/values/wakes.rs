// SPDX-License-Identifier: Apache-2.0
//! What is owed of wakes at an address, as the machine's tests spell it: with a call out and a
//! request of each kind, and with nothing left of one answered; and what happened there.

use kernel::shape::ledger::{Revision, Time};
use kernel::shape::seats::wakes::{Called, Looked, Request, Wakes};

use super::{id, principal, seat};

/// What is owed at bo's address: a request that came, by ana, one that waits for its task to start,
/// and one a store kept on its task before, counted to nobody, the last call to them still out; then
/// what is left once a door has answered.
pub fn wakes() -> Vec<Wakes> {
    let request = |task: &str, came: Option<u64>, by: Option<&str>| Request {
        of: id(task),
        task: id(task),
        asked: Time(19),
        came: came.map(Revision),
        by: by.map(principal),
    };
    let called = Called {
        id: id("e9"),
        of: id("t1"),
        task: id("t1"),
        calls: 2,
        until: Time(51),
        again: Time(171),
        through: Revision(8),
        charged: Some(principal("ana")),
    };
    let kept = |requests, called, next| Wakes {
        id: id("wakes 5 agent bo"),
        to: seat("agent", "bo"),
        requests,
        called,
        next,
        moved: Revision(9),
    };
    vec![
        kept(
            vec![
                request("t0", Some(0), None),
                request("t1", Some(8), Some("ana")),
                request("t2", None, Some("ana")),
            ],
            Some(called),
            Time(51),
        ),
        kept(Vec::new(), None, Time(86_419)),
    ]
}

/// What happened at that address: a door opened there twice, and it is looked at next at 171.
pub fn looked() -> Looked {
    Looked {
        brought: 2,
        over: Revision(9),
        next: Time(171),
    }
}
