// SPDX-License-Identifier: Apache-2.0
//! A courier's pass that met the cap of its rounds is not made again while the space's head
//! stands, and is made again once it has moved.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use kernel::shape::ledger::{Bookmark, Id, Name, Revision, Space, Time};
use kernel::shape::parties::Principal;
use store::{By, Ledger, MemoryAnchor};
use store_embedded::{Clock, Memory};

use crate::machine::{Failed, Machine, Pass, Setting};

/// A clock that stands at 0.
struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(0)
    }
}

/// Returns what `future` gives, polled until it is ready, as the embedded store's are at once.
fn ready<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
    }
}

/// A pass marked as having met the cap at the head that stands is not made, and is a fault that
/// names the space and the head; one marked at another head is made, and the mark is cleared.
///
/// Scenario: a space made in memory, nothing due; its pass marked as capped at its head, then at a
/// head nine revisions on, and the courier's pass asked each time.
///
/// Expected behavior:
/// - the first is a fault naming the space `work`, the cap and that it is passed once the head
///   moves; the mark stands;
/// - the second passes, quiet, and leaves no mark.
#[test]
fn a_pass_that_met_the_cap_is_not_made_again_while_the_head_stands() {
    let space = Space(Name("work".to_owned()));
    let place = Memory::new("stalled", Still).unwrap();
    let setting = Setting::new(space.clone(), Principal(Name("owner".to_owned())));
    let machine = Machine::new(place.open().unwrap(), MemoryAnchor::default(), setting);
    ready(machine.make()).unwrap();
    let head = ready(machine.store.read(&space, By::Fact(Id(String::new()))))
        .unwrap()
        .head;

    *machine.stall() = Some(head);
    let stuck = ready(machine.react());
    let still = *machine.stall();
    *machine.stall() = Some(Bookmark {
        revision: Revision(head.revision.0 + 9),
        ..head
    });
    let moved = ready(machine.react());

    let Err(Failed::Fault(words)) = stuck else {
        panic!("the pass came to {stuck:?}");
    };
    assert!(words.contains("the space `work`"), "{words}");
    assert!(words.contains("16 rounds"), "{words}");
    assert!(
        words.contains("passed again once the space's head moves"),
        "{words}"
    );
    assert_eq!(still, Some(head));
    assert_eq!(moved, Ok(Pass::Quiet));
    assert_eq!(*machine.stall(), None);
}
